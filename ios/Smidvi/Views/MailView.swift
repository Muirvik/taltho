// Email: read, search, answer, and hand a message to an agent. Matches web/static/settings/mail.js.
// Nothing of the mail is stored on the device.

import SwiftUI

private enum MailHost: String, CaseIterable, Identifiable {
    case icloud, gmail, fastmail, other
    var id: String { rawValue }
    func title(_ l: L10n) -> String {
        switch self {
        case .icloud: return "iCloud"
        case .gmail: return "Gmail"
        case .fastmail: return "Fastmail"
        case .other: return l.t("Andere", "Other")
        }
    }
    func help(_ l: L10n) -> String {
        switch self {
        case .icloud: return l.t("Maak bij Apple een appspecifiek wachtwoord. Je gewone wachtwoord werkt niet.", "Make an app-specific password at Apple. Your normal password does not work.")
        case .gmail: return l.t("Maak bij Google een app-wachtwoord. Daarvoor moet verificatie in twee stappen aan staan.", "Make an app password at Google. Two-step verification has to be on for that.")
        case .fastmail: return l.t("Maak bij Fastmail een app-wachtwoord.", "Make an app password at Fastmail.")
        case .other: return l.t("De gegevens staan bij de hulp van je mailaanbieder. Outlook en Microsoft 365 laten geen wachtwoord meer toe en werken hier niet.", "The details are in the help of your mail provider. Outlook and Microsoft 365 no longer accept a password and do not work here.")
        }
    }
    func fill(_ a: inout MailAccount) {
        switch self {
        case .icloud: (a.imap_host, a.imap_port, a.smtp_host, a.smtp_port) = ("imap.mail.me.com", 993, "smtp.mail.me.com", 587)
        case .gmail: (a.imap_host, a.imap_port, a.smtp_host, a.smtp_port) = ("imap.gmail.com", 993, "smtp.gmail.com", 465)
        case .fastmail: (a.imap_host, a.imap_port, a.smtp_host, a.smtp_port) = ("imap.fastmail.com", 993, "smtp.fastmail.com", 465)
        case .other: break
        }
    }
}

private struct Writing: Identifiable {
    let id = UUID()
    var draft: MailDraft
}

struct MailView: View {
    @EnvironmentObject private var store: AppStore
    let openChat: (String) -> Void
    @State private var boxes: [MailAccount]?
    @State private var chosen = ""
    @State private var heads: [MailHead] = []
    @State private var page = MailPage()
    @State private var search = ""
    @State private var asked = ""
    @State private var loading = false
    @State private var problem = ""
    @State private var editing: MailAccount?
    @State private var removing: MailAccount?
    @State private var writing: Writing?
    private var l: L10n { store.l10n }
    private var box: MailAccount? { boxes?.first { $0.id == chosen } ?? boxes?.first }

    var body: some View {
        List {
            if let boxes, boxes.isEmpty {
                VStack(alignment: .leading, spacing: 12) {
                    Hint(l.t("Koppel een postvak om mail te lezen, te beantwoorden en aan een agent te geven. Agents lezen nooit vanzelf mee.", "Connect a mailbox to read and answer mail and hand it to an agent. Agents never read along by themselves."))
                    Button(l.t("Postvak koppelen", "Connect mailbox")) { editing = MailAccount() }.buttonStyle(.borderedProminent).tint(SmidviPalette.accentFill)
                }
                .listRowBackground(Color.clear)
            }
            if !problem.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    Text(problem).font(.footnote).foregroundStyle(SmidviPalette.bad)
                    Button(l.t("Opnieuw proberen", "Try again")) { Task { await start() } }
                }
                .listRowBackground(SmidviPalette.raised)
            }
            if let box {
                Section {
                    if heads.isEmpty && !loading && problem.isEmpty { Hint(asked.isEmpty ? l.t("Het postvak is leeg.", "The mailbox is empty.") : l.t("Niets gevonden.", "Nothing found.")).listRowBackground(Color.clear) }
                    ForEach(heads) { h in
                        NavigationLink { LetterView(box: box, head: h, openChat: openChat, seen: { mark(h.uid, seen: $0) }, answered: { await load() }, gone: { heads.removeAll { $0.uid == h.uid } }) } label: { line(h) }
                            .listRowBackground(SmidviPalette.raised)
                    }
                    if page.more && !heads.isEmpty { Button(l.t("Oudere berichten", "Older messages")) { Task { await load(older: true) } }.disabled(loading).listRowBackground(SmidviPalette.raised) }
                } header: {
                    Text(loading && heads.isEmpty ? l.t("Postvak laden...", "Loading mailbox...") : "\(page.unread) " + l.t("ongelezen", "unread") + " · \(page.total) " + l.t("berichten", "messages"))
                }
            }
        }
        .modifier(MailSearch(text: $search, on: box != nil) { asked = search.trimmingCharacters(in: .whitespaces); Task { await load() } })
        .onChange(of: search) { _, now in if now.isEmpty && !asked.isEmpty { asked = ""; Task { await load() } } }
        .refreshable { await load() }
        .task { if boxes == nil { await start() } }
        .modifier(PageLook(title: l.t("E-mail", "Email")))
        .toolbar {
            if let box {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    Button { writing = Writing(draft: MailDraft(account: box.id)) } label: { Image(systemName: "square.and.pencil") }.accessibilityLabel(l.t("Nieuw bericht", "New message"))
                    Menu {
                        ForEach(boxes ?? []) { b in
                            Button { chosen = b.id; Task { await load() } } label: { Label(b.address, systemImage: b.id == box.id ? "checkmark" : "tray") }
                        }
                        Divider()
                        Button(l.t("Postvak toevoegen", "Add mailbox"), systemImage: "plus") { editing = MailAccount() }
                        Button(l.t("Dit postvak wijzigen", "Change this mailbox"), systemImage: "slider.horizontal.3") { editing = box }
                        Button(l.t("Dit postvak ontkoppelen", "Disconnect this mailbox"), systemImage: "trash", role: .destructive) { removing = box }
                    } label: { Image(systemName: "ellipsis") }.accessibilityLabel(l.t("Postvakken", "Mailboxes"))
                }
            }
        }
        .sheet(item: $editing) { a in
            MailAccountEditor(account: a) { list in
                boxes = list
                chosen = a.id.isEmpty ? list.last?.id ?? "" : a.id
                Task { await load() }
            }
        }
        .sheet(item: $writing) { w in MailComposer(box: box, draft: w.draft) { await load() } }
        .confirmationDialog(l.t("Postvak ontkoppelen? Je mail zelf blijft bij je aanbieder staan.", "Disconnect this mailbox? Your mail itself stays at your provider."),
                            isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }), titleVisibility: .visible, presenting: removing) { b in
            Button(l.t("Ontkoppelen", "Disconnect"), role: .destructive) {
                Task {
                    if await store.runAction(.named("delete_mail_account", Asks.Confirmed(id: b.id, confirm: true))) != nil { chosen = ""; await start() }
                }
            }
        }
    }

    private func line(_ h: MailHead) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Circle().fill(h.seen ? .clear : SmidviPalette.accent).frame(width: 8, height: 8).accessibilityHidden(h.seen).accessibilityLabel(l.t("Ongelezen", "Unread"))
            VStack(alignment: .leading, spacing: 2) {
                HStack {
                    Text(h.from).font(.body.weight(h.seen ? .regular : .semibold)).lineLimit(1)
                    Spacer()
                    Text(SmidviFormat.relativeTime(h.at, locale: l.locale)).font(.caption).foregroundStyle(SmidviPalette.faint)
                }
                HStack(spacing: 4) {
                    if h.answered { Image(systemName: "arrowshape.turn.up.left").font(.caption2).accessibilityLabel(l.t("Beantwoord", "Answered")) }
                    Text(h.subject.isEmpty ? l.t("Geen onderwerp", "No subject") : h.subject).lineLimit(1)
                }
                .font(.subheadline)
                .foregroundStyle(SmidviPalette.soft)
            }
        }
    }

    private func mark(_ uid: UInt32, seen: Bool) {
        guard let i = heads.firstIndex(where: { $0.uid == uid }), heads[i].seen != seen else { return }
        heads[i].seen = seen
        page.unread = seen ? page.unread - min(1, page.unread) : page.unread + 1
    }

    private func start() async {
        do {
            if case .mailAccounts(let list) = try await store.askRaw(.word("mail_accounts")) { boxes = list; await load() }
        } catch { problem = words(error) }
    }

    private func load(older: Bool = false) async {
        guard let box else { heads = []; return }
        let query = asked
        loading = true
        defer { loading = false }
        do {
            guard case .mail(let p) = try await store.askRaw(.named("mail", Asks.Inbox(account: box.id, query: query, before: older ? heads.last?.uid : nil))) else { return }
            // Another mailbox or search may have been chosen in the meantime.
            guard self.box?.id == box.id, asked == query else { return }
            page = p
            heads = older ? heads + p.heads : p.heads
            problem = ""
        } catch { if self.box?.id == box.id { if !older { heads = [] }; problem = words(error) } }
    }

    private func words(_ error: Error) -> String { (error as? SmidviError)?.localized(l) ?? l.t("Het postvak reageert niet.", "The mailbox does not answer.") }
}

/// The search field only where there is mail to search.
private struct MailSearch: ViewModifier {
    @EnvironmentObject private var store: AppStore
    @Binding var text: String
    let on: Bool
    let find: () -> Void
    func body(content: Content) -> some View {
        if on { content.searchable(text: $text, prompt: store.l10n.t("Mail zoeken", "Search mail")).onSubmit(of: .search, find) } else { content }
    }
}

struct LetterView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    let box: MailAccount
    let head: MailHead
    let openChat: (String) -> Void
    let seen: (Bool) -> Void
    let answered: () async -> Void
    let gone: () -> Void
    @State private var letter: MailLetter?
    @State private var problem = ""
    @State private var writing: Writing?
    @State private var agent = ""
    @State private var task = ""
    @State private var trashing = false
    @State private var busy = false
    private var l: L10n { store.l10n }

    var body: some View {
        List {
            if let m = letter {
                Section {
                    Text(m.subject.isEmpty ? l.t("Geen onderwerp", "No subject") : m.subject).font(.title3.weight(.semibold))
                    VStack(alignment: .leading, spacing: 2) {
                        Hint(l.t("Van ", "From ") + m.from)
                        Hint(l.t("Aan ", "To ") + m.to)
                        if !m.cc.isEmpty { Hint("Cc " + m.cc) }
                        Hint(SmidviFormat.moment(m.at, timeZoneId: store.serverZone, locale: l.locale))
                    }
                    Text(m.text.isEmpty ? l.t("Dit bericht heeft geen leesbare tekst.", "This message has no readable text.") : m.text).textSelection(.enabled)
                    if m.cut { Hint(l.t("Het bericht is ingekort.", "The message was shortened.")) }
                    if !m.files.isEmpty { Hint(l.t("Bijlagen (alleen de namen): ", "Attachments (names only): ") + m.files.map(\.name).joined(separator: ", ")) }
                }
                .listRowBackground(SmidviPalette.raised)
                if !store.agents.isEmpty {
                    Section {
                        Picker(l.t("Agent", "Agent"), selection: $agent) { ForEach(store.agents) { Text($0.name).tag($0.id) } }
                        TextField(l.t("Wat moet de agent doen?", "What should the agent do?"), text: $task, axis: .vertical).lineLimit(1...5)
                        Button(l.t("Geven", "Give")) { give(m) }.disabled(busy || task.trimmingCharacters(in: .whitespaces).isEmpty)
                    } header: {
                        Text(l.t("Aan een agent geven", "Give to an agent"))
                    } footer: {
                        Text(l.t("De agent krijgt de tekst van dit bericht. Hij kan zelf niets versturen vanuit je postvak.", "The agent gets the text of this message. It cannot send anything from your mailbox."))
                    }
                    .listRowBackground(SmidviPalette.raised)
                }
            } else if problem.isEmpty {
                ProgressView().frame(maxWidth: .infinity).listRowBackground(Color.clear)
            } else {
                Text(problem).foregroundStyle(SmidviPalette.bad).listRowBackground(SmidviPalette.raised)
            }
        }
        .modifier(PageLook(title: head.from))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if let m = letter {
                ToolbarItemGroup(placement: .bottomBar) {
                    Button { trashing = true } label: { Image(systemName: "trash") }.accessibilityLabel(l.t("Naar prullenbak", "Move to trash"))
                    Spacer()
                    Button { Task { if await mark("unread") { seen(false); dismiss() } } } label: { Image(systemName: "envelope.badge") }.accessibilityLabel(l.t("Ongelezen maken", "Mark unread"))
                    Spacer()
                    Button { writing = Writing(draft: reply(m)) } label: { Image(systemName: "arrowshape.turn.up.left") }.accessibilityLabel(l.t("Antwoorden", "Reply"))
                }
            }
        }
        .task { await load() }
        .sheet(item: $writing) { w in MailComposer(box: box, draft: w.draft) { await answered() } }
        .confirmationDialog(l.t("Naar de prullenbak verplaatsen?", "Move to trash?"), isPresented: $trashing, titleVisibility: .visible) {
            Button(l.t("Naar prullenbak", "Move to trash"), role: .destructive) { Task { if await mark("trash") { gone(); dismiss() } } }
        }
    }

    private func load() async {
        guard letter == nil else { return }
        agent = store.agents.first?.id ?? ""
        task = l.t("Vat dit samen en stel een antwoord voor.", "Summarise this and propose an answer.")
        do {
            guard case .mailMessage(let m) = try await store.askRaw(.named("mail_message", Asks.OneMail(account: box.id, uid: head.uid))) else { return }
            letter = m
            if !head.seen, (try? await store.askRaw(.named("mark_mail", Asks.MarkMail(account: box.id, uid: head.uid, action: "read")))) != nil { seen(true) }
        } catch { problem = (error as? SmidviError)?.localized(l) ?? error.localizedDescription }
    }

    private func mark(_ action: String) async -> Bool {
        await store.runAction(.named("mark_mail", Asks.MarkMail(account: box.id, uid: head.uid, action: action))) != nil
    }

    private func reply(_ m: MailLetter) -> MailDraft {
        let when = SmidviFormat.moment(m.at, timeZoneId: store.serverZone, locale: l.locale)
        let intro = l.t("Op {0} schreef {1}:", "On {0} {1} wrote:", "\(when)", "\(m.from)")
        let quoted = m.text.components(separatedBy: "\n").map { "> " + $0 }.joined(separator: "\n")
        return MailDraft(account: box.id, to: m.reply_to.isEmpty ? m.from : m.reply_to, subject: m.subject.lowercased().hasPrefix("re:") ? m.subject : "Re: " + m.subject,
                         text: "\n\n" + intro + "\n" + quoted, answers: m.uid)
    }

    private func give(_ m: MailLetter) {
        busy = true
        Task {
            if case .chat(let chat) = await store.runAction(.named("mail_to_agent", Asks.MailToAgent(account: box.id, uid: m.uid, agent: agent, task: task))) {
                await store.refreshStart()
                openChat(chat.id)
            }
            busy = false
        }
    }
}

private struct MailComposer: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    let box: MailAccount?
    @State var draft: MailDraft
    let sent: () async -> Void
    @State private var asking = false
    @State private var busy = false
    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            Form {
                LabeledContent(l.t("Van", "From"), value: box?.address ?? "").listRowBackground(SmidviPalette.raised)
                Group {
                    TextField(l.t("Aan", "To"), text: $draft.to).keyboardType(.emailAddress)
                    TextField("Cc", text: $draft.cc).keyboardType(.emailAddress)
                }
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .listRowBackground(SmidviPalette.raised)
                TextField(l.t("Onderwerp", "Subject"), text: $draft.subject).listRowBackground(SmidviPalette.raised)
                TextField(l.t("Bericht", "Message"), text: $draft.text, axis: .vertical).lineLimit(10...).listRowBackground(SmidviPalette.raised)
            }
            .modifier(PageLook(title: draft.answers == nil ? l.t("Nieuw bericht", "New message") : l.t("Antwoorden", "Reply")))
            .navigationBarTitleDisplayMode(.inline)
            .interactiveDismissDisabled(busy || !draft.text.isEmpty)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(l.t("Annuleer", "Cancel")) { dismiss() }.disabled(busy) }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Versturen", "Send")) { asking = true }
                        .disabled(busy || draft.to.trimmingCharacters(in: .whitespaces).isEmpty || draft.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
            .confirmationDialog(l.t("Naar ", "To ") + [draft.to, draft.cc].filter { !$0.isEmpty }.joined(separator: ", ") + l.t(". Dit kun je niet terughalen.", ". You cannot take this back."), isPresented: $asking, titleVisibility: .visible) {
                Button(l.t("Versturen", "Send")) {
                    busy = true
                    Task {
                        if await store.runAction(.named("send_mail", draft), successToast: l.t("Verstuurd.", "Sent.")) != nil {
                            dismiss()
                            await sent()
                        }
                        busy = false
                    }
                }
            }
        }
    }
}

private struct MailAccountEditor: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    @State var account: MailAccount
    let done: ([MailAccount]) -> Void
    @State private var host = MailHost.icloud
    @State private var password = ""
    @State private var busy = false
    @State private var problem = ""
    private var l: L10n { store.l10n }

    init(account: MailAccount, done: @escaping ([MailAccount]) -> Void) {
        var a = account
        if a.id.isEmpty { MailHost.icloud.fill(&a) }
        _account = State(initialValue: a)
        _host = State(initialValue: a.id.isEmpty ? .icloud : .other)
        self.done = done
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Picker(l.t("Aanbieder", "Provider"), selection: $host) { ForEach(MailHost.allCases) { Text($0.title(l)).tag($0) } }
                        .onChange(of: host) { _, h in h.fill(&account) }
                    TextField(l.t("E-mailadres", "Email address"), text: $account.address).keyboardType(.emailAddress).textContentType(.emailAddress)
                        .textInputAutocapitalization(.never).autocorrectionDisabled()
                    TextField(l.t("Jouw naam", "Your name"), text: $account.name)
                    SecureField(account.id.isEmpty ? l.t("App-wachtwoord", "App password") : l.t("App-wachtwoord (leeg: ongewijzigd)", "App password (blank: unchanged)"), text: $password)
                } footer: {
                    Text(host.help(l) + " " + l.t("Het wachtwoord wordt versleuteld bewaard in de Kluis.", "The password is kept encrypted in the Vault."))
                }
                .listRowBackground(SmidviPalette.raised)
                if host == .other {
                    Section(l.t("Servers", "Servers")) {
                        TextField(l.t("Gebruikersnaam (leeg: het e-mailadres)", "User name (blank: the email address)"), text: $account.user)
                        TextField("IMAP", text: $account.imap_host)
                        LabeledContent(l.t("IMAP-poort", "IMAP port")) { TextField("993", value: $account.imap_port, format: .number.grouping(.never)).keyboardType(.numberPad).multilineTextAlignment(.trailing) }
                        TextField("SMTP", text: $account.smtp_host)
                        LabeledContent(l.t("SMTP-poort", "SMTP port")) { TextField("587", value: $account.smtp_port, format: .number.grouping(.never)).keyboardType(.numberPad).multilineTextAlignment(.trailing) }
                    }
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .listRowBackground(SmidviPalette.raised)
                }
                if !problem.isEmpty { Text(problem).foregroundStyle(SmidviPalette.bad).listRowBackground(SmidviPalette.raised) }
            }
            .modifier(PageLook(title: account.id.isEmpty ? l.t("Postvak koppelen", "Connect mailbox") : account.address))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(l.t("Annuleer", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    if busy { ProgressView() } else {
                        Button(l.t("Koppelen", "Connect")) { save() }
                            .disabled(account.address.isEmpty || account.imap_host.isEmpty || account.smtp_host.isEmpty || (account.id.isEmpty && password.isEmpty))
                    }
                }
            }
        }
    }

    private func save() {
        var a = account
        a.address = a.address.trimmingCharacters(in: .whitespaces)
        a.user = a.user.trimmingCharacters(in: .whitespaces).isEmpty ? a.address : a.user.trimmingCharacters(in: .whitespaces)
        busy = true
        problem = ""
        Task {
            do {
                if case .mailAccounts(let list) = try await store.askRaw(.named("save_mail_account", Asks.SaveMail(account: a, password: password))) {
                    password = ""
                    done(list)
                    dismiss()
                }
            } catch { problem = (error as? SmidviError)?.localized(l) ?? error.localizedDescription }
            busy = false
        }
    }
}
