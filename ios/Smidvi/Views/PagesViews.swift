// Threads, planning, dashboard, usage and computers, matching web/static/settings/pages.js.

import SwiftUI

/// The look of every list in the parts of the menu.
struct PageLook: ViewModifier {
    let title: String
    func body(content: Content) -> some View {
        content
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(title)
    }
}

struct StateBadge: View {
    let text: String
    var good = false
    var body: some View {
        Text(text)
            .font(.caption.weight(.medium))
            .foregroundStyle(good ? SmidviPalette.ok : SmidviPalette.soft)
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .background(good ? SmidviPalette.ok.opacity(0.14) : SmidviPalette.here, in: Capsule())
            .fixedSize()
    }
}

struct Hint: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View { Text(text).font(.footnote).foregroundStyle(SmidviPalette.soft) }
}

/// A name, a line below it, and a short value at the end.
struct PageRow: View {
    let name: String
    var below = ""
    var side = ""
    var body: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text(name).font(.body.weight(.medium)).foregroundStyle(SmidviPalette.ink)
                if !below.isEmpty { Text(below).font(.footnote).foregroundStyle(SmidviPalette.faint) }
            }
            .lineLimit(1)
            Spacer(minLength: 8)
            if !side.isEmpty { Text(side).font(.footnote).monospacedDigit().foregroundStyle(SmidviPalette.soft).lineLimit(1).fixedSize() }
        }
        .contentShape(Rectangle())
    }
}

struct ThreadsView: View {
    @EnvironmentObject private var store: AppStore
    let openChat: (String) -> Void
    @State private var search = ""
    @State private var archive = false
    private var l: L10n { store.l10n }

    var body: some View {
        let list = store.chats.filter { $0.kind == .thread && $0.archived == archive }
            .filter { search.isEmpty || (store.chatTitle($0) + " " + $0.last).localizedCaseInsensitiveContains(search) }
            .sorted { $0.at > $1.at }
        List {
            Picker(l.t("Lijst", "List"), selection: $archive) {
                Text(l.t("Actief", "Active")).tag(false)
                Text(l.t("Archief", "Archive")).tag(true)
            }
            .pickerStyle(.segmented)
            .listRowBackground(Color.clear)
            .listRowSeparator(.hidden)
            if list.isEmpty {
                Hint(archive ? l.t("Het archief is leeg.", "The archive is empty.")
                     : l.t("Nog geen threads. Begin er een vanuit een gesprek.", "No threads yet. Start one from a chat."))
                    .listRowBackground(Color.clear)
            }
            ForEach(list) { chat in
                Button { openChat(chat.id) } label: {
                    PageRow(name: store.chatTitle(chat), below: below(chat),
                            side: store.isWorking(chatId: chat.id) ? l.t("Is bezig", "Is working")
                                : chat.unread > 0 ? "\(chat.unread) " + l.t("nieuw", "new") : SmidviFormat.relativeTime(chat.at, locale: l.locale))
                }
                .listRowBackground(SmidviPalette.raised)
                .swipeActions {
                    Button(archive ? l.t("Terugzetten", "Restore") : l.t("Archiveren", "Archive"), systemImage: archive ? "arrow.uturn.backward" : "archivebox") {
                        var changed = chat
                        changed.archived.toggle()
                        Task { _ = await store.saveChat(changed) }
                    }
                    .tint(archive ? SmidviPalette.ok : SmidviPalette.warn)
                }
            }
        }
        .searchable(text: $search, prompt: l.t("Threads zoeken", "Search threads"))
        .refreshable { await store.refreshStart() }
        .modifier(PageLook(title: l.t("Threads", "Threads")))
    }

    private func below(_ chat: Chat) -> String {
        let from = chat.parent.flatMap { store.chat(for: $0) }.map { l.t("Uit ", "From ") + store.chatTitle($0) }
        return [from, chat.last.isEmpty ? nil : chat.last].compactMap { $0 }.joined(separator: " · ")
    }
}

struct PlanningView: View {
    @EnvironmentObject private var store: AppStore
    let openChat: (String) -> Void
    @State private var editing: Routine?
    @State private var adding = false
    private var l: L10n { store.l10n }

    private struct Day: Identifiable {
        let id: String
        let list: [Routine]
    }

    private var days: [Day] {
        let ahead = store.routines.filter { $0.on && $0.next != nil }.sorted { ($0.next ?? 0) < ($1.next ?? 0) }
        var names: [String] = []
        var by: [String: [Routine]] = [:]
        for r in ahead {
            let name = dayName(r.next ?? 0)
            if by[name] == nil { names.append(name) }
            by[name, default: []].append(r)
        }
        return names.map { Day(id: $0, list: by[$0] ?? []) }
    }

    private func dayName(_ ms: Int64) -> String {
        let date = Date(timeIntervalSince1970: Double(ms) / 1000)
        if Calendar.current.isDateInToday(date) { return l.t("Vandaag", "Today") }
        if Calendar.current.isDateInTomorrow(date) { return l.t("Morgen", "Tomorrow") }
        return date.formatted(.dateTime.weekday(.wide).day().month(.wide).locale(l.locale))
    }

    var body: some View {
        List {
            if store.routines.isEmpty {
                Hint(store.agents.isEmpty ? l.t("Maak eerst een agent.", "Make an agent first.")
                     : l.t("Nog niets gepland. Maak een routine om een agent op vaste tijden iets te laten doen.", "Nothing is planned. Make a routine to let an agent do something at set times."))
                    .listRowBackground(Color.clear)
            }
            ForEach(days) { day in Section(day.id) { ForEach(day.list) { row($0) } } }
            let called = store.routines.filter { $0.on && $0.next == nil }
            if !called.isEmpty { Section(l.t("Op aanroep", "When called")) { ForEach(called) { row($0) } } }
            let off = store.routines.filter { !$0.on }
            if !off.isEmpty { Section(l.t("Uit", "Off")) { ForEach(off) { row($0) } } }
        }
        .refreshable { await store.refreshStart() }
        .modifier(PageLook(title: l.t("Planning", "Schedule")))
        .toolbar {
            if !store.agents.isEmpty {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { adding = true } label: { Image(systemName: "plus") }
                        .accessibilityLabel(l.t("Nieuwe routine", "New routine"))
                }
            }
        }
        .sheet(isPresented: $adding) { RoutineEditorView(existing: nil, onOpenChat: openChat) }
        .sheet(item: $editing) { RoutineEditorView(existing: $0, onOpenChat: openChat) }
    }

    private func row(_ r: Routine) -> some View {
        HStack(spacing: 8) {
            Button { editing = r } label: {
                PageRow(name: r.name, below: [store.agent(for: r.agent)?.name ?? l.t("Verwijderde agent", "Deleted agent"),
                                              SmidviHelpers.whenDescription(r.when, zone: store.serverZone, l: l)].joined(separator: " · "),
                        side: r.on ? r.next.map { SmidviFormat.clock($0, timeZoneId: store.serverZone) } ?? "" : "")
            }
            .buttonStyle(.press)
            Toggle(r.name, isOn: Binding(get: { r.on }, set: { on in
                var changed = r
                changed.on = on
                Task { _ = await store.saveRoutine(changed) }
            }))
            .labelsHidden()
            .tint(SmidviPalette.accentFill)
        }
        .listRowBackground(SmidviPalette.raised)
        .swipeActions(edge: .leading) {
            Button(l.t("Nu starten", "Run now"), systemImage: "play") { Task { if let chat = await store.runRoutine(r.id) { openChat(chat) } } }.tint(SmidviPalette.ok)
        }
        .contextMenu { Button(l.t("Nu starten", "Run now"), systemImage: "play") { Task { if let chat = await store.runRoutine(r.id) { openChat(chat) } } } }
    }
}

private struct Fact: View {
    let value: String
    let name: String
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(value).font(.title2.weight(.semibold)).monospacedDigit().foregroundStyle(SmidviPalette.ink)
            Text(name).font(.footnote).foregroundStyle(SmidviPalette.faint)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(12)
        .accessibilityElement(children: .combine)
    }
}

private struct Facts: View {
    let list: [(String, String)]
    var body: some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 136), spacing: 0, alignment: .topLeading)], spacing: 0) {
            ForEach(list, id: \.1) { Fact(value: $0.0, name: $0.1) }
        }
        .padding(4)
        .background(SmidviPalette.raised, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        .listRowBackground(Color.clear)
        .listRowInsets(EdgeInsets())
        .listRowSeparator(.hidden)
    }
}

struct DashboardView: View {
    @EnvironmentObject private var store: AppStore
    let openChat: (String) -> Void
    let choose: (AppSection) -> Void
    @State private var runs: [WorkflowRun] = []
    private var l: L10n { store.l10n }

    private struct Busy: Identifiable {
        let chat: String
        let agent: String
        var id: String { chat + agent }
    }

    var body: some View {
        let waits = runs.filter { $0.state == .waiting || $0.state == .failed }
        let busy = store.workingByChat.flatMap { chat, agents in agents.map { Busy(chat: chat, agent: $0) } }.sorted { $0.id < $1.id }
        let next = store.routines.filter { $0.on && $0.next != nil }.sorted { ($0.next ?? 0) < ($1.next ?? 0) }.prefix(5)
        let recent = store.chats.filter { !$0.last.isEmpty && !$0.archived }.sorted { $0.at > $1.at }.prefix(5)
        List {
            Facts(list: [("\(store.agents.count)", l.t("Agents", "Agents")), ("\(busy.count)", l.t("nu bezig", "working now")),
                         ("\(store.chats.reduce(0) { $0 + Int($1.unread) })", l.t("ongelezen", "unread")),
                         ("\(store.questions.count + waits.count)", l.t("wacht op jou", "waiting for you"))])
            Section(l.t("Wacht op jou", "Waiting for you")) {
                if store.questions.isEmpty && waits.isEmpty { none(l.t("Niets. Je bent bij.", "Nothing. You are up to date.")) }
                ForEach(store.questions) { q in
                    line(q.title.isEmpty ? l.t("Vraag", "Question") : q.title, store.agent(for: q.agent)?.name ?? "") { openChat(q.chat) }
                }
                ForEach(waits) { r in line(r.name, r.state.title(l)) { choose(.workflows) } }
            }
            Section(l.t("Nu bezig", "Working now")) {
                if busy.isEmpty { none(l.t("Niemand is aan het werk.", "Nobody is working.")) }
                ForEach(busy) { b in
                    line(store.agent(for: b.agent)?.name ?? "", store.chat(for: b.chat).map { store.chatTitle($0) } ?? "") { openChat(b.chat) }
                }
            }
            Section(l.t("Gepland", "Planned")) {
                if next.isEmpty { none(l.t("Nog niets gepland.", "Nothing planned.")) }
                ForEach(next) { r in
                    line(r.name, store.agent(for: r.agent)?.name ?? "", SmidviFormat.ahead(r.next ?? 0, l: l, zone: store.serverZone)) { choose(.planning) }
                }
            }
            Section(l.t("Limieten", "Limits")) {
                let seen = store.accounts.filter { $0.status == .connected && !$0.meters.isEmpty }
                if seen.isEmpty { none(l.t("Nog geen limieten gelezen.", "No limits read yet.")) }
                ForEach(seen.prefix(4)) { a in
                    line(a.name, a.meters.filter(\.isMain).compactMap { m in m.percent.map { "\(m.title(l)) \(Int($0))%" } }.joined(separator: " · ")) { choose(.usage) }
                }
            }
            Section(l.t("Recent", "Recent")) {
                if recent.isEmpty { none(l.t("Nog geen gesprekken.", "No chats yet.")) }
                ForEach(recent) { c in line(store.chatTitle(c), c.last) { openChat(c.id) } }
            }
        }
        .task { await load() }
        .refreshable { await store.refreshStart(); await load() }
        .modifier(PageLook(title: l.t("Dashboard", "Dashboard")))
    }

    private func load() async {
        if case .workflows(let page) = try? await store.askRaw(.word("workflows")) { runs = page.runs }
        await store.loadAccounts()
    }

    private func none(_ text: String) -> some View { Hint(text).listRowBackground(SmidviPalette.raised) }

    private func line(_ name: String, _ below: String, _ side: String = "", _ act: @escaping () -> Void) -> some View {
        Button(action: act) { PageRow(name: name, below: below, side: side) }.listRowBackground(SmidviPalette.raised)
    }
}

/// How much of each limit is used.
struct MetersView: View {
    @EnvironmentObject private var store: AppStore
    let account: Account

    var body: some View {
        let l = store.l10n
        let list = account.meters.filter { $0.percent != nil }
        if list.isEmpty {
            Hint(account.metered == nil ? l.t("Nog niet gelezen.", "Not read yet.") : l.t("Deze dienst meldt geen limieten.", "This service does not report limits."))
        }
        ForEach(list) { m in
            let used = m.percent ?? 0
            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    Text(m.title(l))
                    Spacer()
                    Text("\(Int(used))%").monospacedDigit()
                }
                .font(.footnote)
                .foregroundStyle(used >= 90 ? SmidviPalette.bad : SmidviPalette.ink)
                ProgressView(value: used, total: 100).tint(used >= 90 ? SmidviPalette.bad : SmidviPalette.ok)
                if let resets = m.resets {
                    Text(l.t("Nieuw ", "Resets ") + SmidviFormat.moment(resets, timeZoneId: store.serverZone, locale: l.locale))
                        .font(.caption).foregroundStyle(SmidviPalette.faint)
                }
            }
            .accessibilityElement(children: .combine)
        }
    }
}

/// One account with its state, limits and what you can do with it.
struct AccountLimits<Extra: View>: View {
    @EnvironmentObject private var store: AppStore
    let account: Account
    var title = ""
    @ViewBuilder var extra: () -> Extra
    @State private var busy = false
    private var l: L10n { store.l10n }

    private var state: String {
        if account.status != .connected { return l.t("Niet verbonden", "Not connected") }
        if account.paused { return l.t("Gepauzeerd", "Paused") }
        guard account.isResting() else { return l.t("Beschikbaar", "Available") }
        switch account.rest_why {
        case "limit": return l.t("Limiet bereikt", "Limit reached")
        case "sign_in": return l.t("Opnieuw inloggen nodig", "Needs to sign in again")
        default: return l.t("Werkte net niet", "Did not work just now")
        }
    }

    var body: some View {
        let free = account.status == .connected && !account.paused && !account.isResting()
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text(title.isEmpty ? account.name : title).font(.body.weight(.semibold))
                Spacer()
                StateBadge(text: state, good: free)
            }
            if account.isResting(), let until = account.resting {
                Hint(l.t("De pool slaat dit account over tot ", "The pool skips this account until ") + SmidviFormat.moment(until, timeZoneId: store.serverZone, locale: l.locale) + ".")
            }
            if account.status == .connected {
                MetersView(account: account)
                HStack(spacing: 16) {
                    extra()
                    if account.isResting() {
                        Button(l.t("Nu weer gebruiken", "Use it again now")) { act("wake_account") }
                    }
                    Button(l.t("Limieten lezen", "Read limits")) { act("account_limits") }
                    if busy { ProgressView().controlSize(.small) }
                }
                .buttonStyle(.borderless)
                .font(.subheadline.weight(.medium))
                .disabled(busy)
            } else {
                Hint(account.problem.isEmpty ? l.t("Log opnieuw in bij AI-accounts.", "Sign in again under AI accounts.") : ServerWords.plain(account.problem, l))
            }
        }
        .padding(.vertical, 4)
    }

    private func act(_ name: String) {
        busy = true
        Task {
            _ = await store.runAction(.named(name, Asks.Id(id: account.id)))
            await store.loadAccounts()
            busy = false
        }
    }
}

struct UsageView: View {
    @EnvironmentObject private var store: AppStore
    let choose: (AppSection) -> Void
    @State private var reading = false
    private var l: L10n { store.l10n }

    var body: some View {
        let u = store.settings.stats
        let live = store.accounts.filter { $0.status == .connected }
        let costs = u.costs ?? store.costs
        List {
            Facts(list: [(number(u.tokens_today), l.t("tokens vandaag", "tokens today")), (number(u.tokens_year), l.t("tokens dit jaar", "tokens this year")),
                         (number(u.messages_total), l.t("berichten", "messages")), ("\(u.current_streak)", l.t("dagen op rij", "days in a row"))])
            if u.tokens_estimated {
                Hint(l.t("Een deel van de tokens is een schatting op basis van de tekst.", "Part of the tokens is an estimate from the text.")).listRowBackground(Color.clear)
            }
            Section(l.t("Limieten per account", "Limits by account")) {
                if live.isEmpty { Hint(l.t("Nog geen account gekoppeld.", "No account connected.")).listRowBackground(SmidviPalette.raised) }
                ForEach(live) { a in
                    AccountLimits(account: a, title: a.service.title + " · " + a.name) { EmptyView() }.listRowBackground(SmidviPalette.raised)
                }
                if live.count > 1 {
                    Button(reading ? l.t("Bezig...", "Working...") : l.t("Alle limieten lezen", "Read all limits")) {
                        reading = true
                        Task {
                            // One by one: each of them starts a program for a moment.
                            for a in live { _ = try? await store.askRaw(.named("account_limits", Asks.Id(id: a.id))) }
                            await store.loadAccounts()
                            reading = false
                        }
                    }
                    .disabled(reading)
                    .listRowBackground(SmidviPalette.raised)
                }
                Button(l.t("Accounts beheren", "Manage accounts")) { choose(.accounts) }.listRowBackground(SmidviPalette.raised)
            }
            Section {
                if costs.isEmpty { Hint(l.t("Nog geen kosten gemeld.", "No cost reported yet.")).listRowBackground(SmidviPalette.raised) }
                ForEach(costs) { c in
                    PageRow(name: store.brain(for: c.provider)?.name ?? c.provider,
                            below: l.t("Deze maand. In totaal ", "This month. In total ") + CostSlice.money(c.total, c.currency, locale: l.locale),
                            side: CostSlice.money(c.month, c.currency, locale: l.locale))
                        .listRowBackground(SmidviPalette.raised)
                }
            } header: {
                Text(l.t("Kosten volgens de AI", "Cost as the AI reports it"))
            } footer: {
                Text(l.t("Bij een abonnement is dit vaak de waarde van het gebruik, niet wat je betaalt.", "With a subscription this is often what the usage is worth, not what you pay."))
            }
            share(l.t("Tokens per agent", "Tokens by agent"), u.teammates.map { ($0.name, $0.tokens) }.sorted { $0.1 > $1.1 })
            share(l.t("Tokens per model", "Tokens by model"), u.models.map { ($0.name, $0.value) })
        }
        .task { await refresh() }
        .refreshable { await refresh() }
        .modifier(PageLook(title: l.t("Gebruik", "Usage")))
    }

    private func refresh() async {
        await store.loadSettings()
        await store.loadAccounts()
    }

    private func number(_ n: UInt64) -> String { SmidviFormat.number(n, locale: l.locale) }

    @ViewBuilder
    private func share(_ title: String, _ list: [(String, UInt64)]) -> some View {
        if !list.isEmpty {
            let top = Double(max(1, list.map(\.1).max() ?? 1))
            Section(title) {
                ForEach(Array(list.enumerated()), id: \.offset) { _, x in
                    VStack(alignment: .leading, spacing: 4) {
                        HStack {
                            Text(x.0.isEmpty ? l.t("Onbekend", "Unknown") : x.0).lineLimit(1)
                            Spacer()
                            Text(number(x.1)).monospacedDigit().foregroundStyle(SmidviPalette.soft)
                        }
                        .font(.subheadline)
                        ProgressView(value: Double(x.1), total: top).tint(SmidviPalette.accentFill)
                    }
                    .accessibilityElement(children: .combine)
                    .listRowBackground(SmidviPalette.raised)
                }
            }
        }
    }
}

struct ComputersView: View {
    @EnvironmentObject private var store: AppStore
    @State private var seen: [String: ComputerStatus] = [:]
    @State private var clearing: Agent?
    private var l: L10n { store.l10n }

    var body: some View {
        List {
            if store.serverRights != .shielded {
                Section(l.t("Deze computer", "This computer")) {
                    PageRow(name: l.t("Volledige rechten", "Full rights"))
                    Hint(l.t("De agents werken direct op de computer van de server en delen alles.", "The agents work directly on the computer of the server and share everything."))
                    NavigationLink(l.t("Rechten wijzigen", "Change rights")) { DevicesSecuritySettingsView() }
                }
                .listRowBackground(SmidviPalette.raised)
            } else {
                Hint(l.t("Elke agent heeft een eigen afgeschermde computer. Alleen die agent kan erbij.", "Every agent has its own shielded computer. Only that agent can reach it."))
                    .listRowBackground(Color.clear)
                ForEach(store.agents.filter { $0.parent == nil }) { agent in card(agent).listRowBackground(SmidviPalette.raised) }
            }
            Section {
                NavigationLink("SSH") { SshView() }
                NavigationLink(l.t("Scherm delen", "Share screen")) { ExternalDesktopView() }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .task { await load() }
        .refreshable { await load() }
        .modifier(PageLook(title: l.t("Computers", "Computers")))
        .confirmationDialog(l.t("Computer leegmaken? Alle bestanden van deze agent gaan verloren.", "Empty this computer? All files of this agent will be lost."),
                            isPresented: Binding(get: { clearing != nil }, set: { if !$0 { clearing = nil } }), titleVisibility: .visible) {
            if let agent = clearing {
                Button(l.t("Leegmaken", "Empty"), role: .destructive) { Task { seen[agent.id] = await store.clearBox(agentId: agent.id) ?? seen[agent.id] } }
            }
        }
    }

    private func load() async {
        guard store.serverRights == .shielded else { return }
        for a in store.agents where a.parent == nil { seen[a.id] = await store.loadComputer(agentId: a.id) }
    }

    private func card(_ agent: Agent) -> some View {
        let c = seen[agent.id]
        let there = c?.exists == true
        return VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 10) {
                AgentFaceView(agent: agent, size: 32)
                Text(agent.name).font(.body.weight(.semibold))
                Spacer()
                StateBadge(text: c == nil ? l.t("Onbekend", "Unknown") : c?.running == true ? l.t("Aan", "On") : there ? l.t("Slaapt", "Asleep") : l.t("Nog niet gemaakt", "Not made yet"), good: c?.running == true)
            }
            if let c, !c.problem.isEmpty { Text(SmidviHelpers.routingNotice(c.problem, l: l)).font(.footnote).foregroundStyle(SmidviPalette.bad) }
            if let c, there {
                if c.limit_bytes > 0 {
                    ProgressView(value: min(1, Double(c.used_bytes) / Double(c.limit_bytes))) {
                        Text(SmidviFormat.bytes(c.used_bytes) + l.t(" van ", " of ") + SmidviFormat.bytes(c.limit_bytes)).font(.footnote)
                    }
                }
                HStack(spacing: 16) {
                    Button(l.t("Herstarten", "Restart")) { Task { seen[agent.id] = await store.restartBox(agentId: agent.id) ?? seen[agent.id] } }
                    Button(l.t("Leegmaken", "Empty"), role: .destructive) { clearing = agent }
                }
                .buttonStyle(.borderless)
                .font(.subheadline.weight(.medium))
            }
        }
        .padding(.vertical, 4)
    }
}
