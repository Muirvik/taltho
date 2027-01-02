// One AI provider: everything the owner can choose for it, and its pool of accounts. Matches web/static/settings/provider.js.

import SwiftUI

struct ProviderView: View {
    @EnvironmentObject private var store: AppStore
    let id: String
    @State private var env = ""
    @State private var fetching = false
    @State private var confirmPool = false
    /// What was chosen here. The server may not have answered yet, and a next choice must not undo this one.
    @State private var chosen: ProviderOptions?
    @State private var saving: Task<Void, Never>?

    private var l: L10n { store.l10n }
    private var info: ProviderInfo? { store.settings.providers.providers.first { $0.id == id } }
    private var isClaude: Bool { AIService.ofBrain(id) == .claude }

    var body: some View {
        Group {
            if let info, let o = chosen ?? info.options, let can = info.can {
                content(info, o, can)
            } else {
                List { Hint(l.t("Deze aanbieder bestaat niet meer, of de server is ouder dan 0.5.0.", "This provider no longer exists, or the server is older than 0.5.0.")).listRowBackground(Color.clear) }
            }
        }
        .modifier(PageLook(title: info?.name ?? ""))
        .navigationBarTitleDisplayMode(.inline)
        .task {
            await store.loadSettings()
            await store.loadAccounts()
            env = (info?.options?.env ?? []).map { $0.name + "=" + $0.value }.joined(separator: "\n")
        }
        .refreshable { await store.loadSettings(); await store.loadAccounts() }
    }

    private func save(_ change: (inout ProviderOptions) -> Void) {
        guard var o = chosen ?? info?.options else { return }
        change(&o)
        chosen = o
        let before = saving
        saving = Task {
            await before?.value
            let fine = await store.runAction(.named("save_provider_options", o)) != nil
            // Only the last one decides what is shown. After an error that is what the server has.
            guard chosen == o else { return }
            if !fine { await store.loadSettings() }
            await store.loadAccounts()
            if chosen == o { chosen = nil }
        }
    }

    private func flag(_ title: String, _ help: String, _ key: WritableKeyPath<ProviderOptions, Bool>, _ o: ProviderOptions, off: Bool = false) -> some View {
        Toggle(isOn: Binding(get: { o[keyPath: key] != off }, set: { v in save { $0[keyPath: key] = v != off } })) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                if !help.isEmpty { Text(help).font(.footnote).foregroundStyle(SmidviPalette.faint) }
            }
        }
        .tint(SmidviPalette.accentFill)
    }

    private func content(_ x: ProviderInfo, _ o: ProviderOptions, _ can: ProviderCan) -> some View {
        let mine = store.accounts.filter { AIService.ofBrain(id) == $0.service }
        let live = o.sorted(mine.filter { $0.status == .connected })
        return List {
            Section {
                HStack(spacing: 12) {
                    Text(x.name.prefix(1)).font(.title2.weight(.semibold)).frame(width: 48, height: 48)
                        .background(SmidviPalette.surface2, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                        .accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(x.name).font(.title3.weight(.semibold))
                        Hint(x.agents == 1 ? l.t("1 agent gebruikt deze", "1 agent uses this") : "\(x.agents ?? 0) " + l.t("agents gebruiken deze", "agents use this"))
                    }
                    Spacer()
                    StateBadge(text: o.off ? l.t("Uit", "Off") : !live.isEmpty ? l.t("Verbonden", "Connected") : can.pool ? l.t("Geen account", "No account") : x.connected ? l.t("Aanwezig", "Installed") : l.t("Niet verbonden", "Not connected"), good: !live.isEmpty && !o.off)
                }
            }
            .listRowBackground(Color.clear)

            Section {
                flag(x.name + l.t(" gebruiken", " enabled"), l.t("Uit: niet te kiezen en agents kunnen er niet mee antwoorden.", "Off: it cannot be chosen and agents cannot answer with it."), \.off, o, off: true)
                models(x, o)
                Toggle(l.t("Standaard voor nieuwe agents", "Default for new agents"), isOn: Binding(get: { store.settings.providers.default_provider == id }, set: { on in
                    let p = store.settings.providers
                    Task {
                        _ = await store.runAction(.saveProviderSettings(default_provider: on ? id : "", default_model: "", default_effort: "",
                                                                        auto_discover_local: p.auto_discover_local, scan_hosts: p.scan_hosts))
                    }
                }))
                .tint(SmidviPalette.accentFill)
            }
            .listRowBackground(SmidviPalette.raised)

            if can.pool {
                pool(x, o, live)
            } else {
                Section(l.t("Pool van accounts", "Pool of accounts")) {
                    Hint(l.t("Dit programma regelt zijn eigen aanmelding, dus Smidvi kan er geen accounts in wisselen. Wil je toch overstappen bij een limiet? Voeg het programma nog een keer toe met een andere sleutel en kies dat bij een agent als reservemodel.", "This program does its own sign-in, so Smidvi cannot switch accounts in it. To move on at a limit, add the program again with another key and choose that as a backup model of an agent."))
                }
                .listRowBackground(SmidviPalette.raised)
            }

            Section(l.t("Aanmelden", "Sign-in")) {
                if !can.pool {
                    LabeledContent(l.t("API-sleutel of account", "API key or account"), value: l.t("In het programma zelf", "In the program itself"))
                } else if mine.isEmpty {
                    LabeledContent(l.t("API-sleutel of account", "API key or account"), value: l.t("Niet opgeslagen", "Not saved"))
                }
                ForEach(mine) { a in
                    LabeledContent(a.name + " · " + (a.kind == .key ? l.t("API-sleutel", "API key") : l.t("Abonnement", "Subscription")), value: a.status == .connected ? l.t("Opgeslagen", "Saved") : l.t("Niet verbonden", "Not connected"))
                }
                if can.pool { NavigationLink(l.t("Accounts en sleutels beheren", "Manage accounts and keys")) { AccountsView(onOpenNewAgent: {}) } }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Gesprekken", "Conversations")) { conversation(o, can) }
                .listRowBackground(SmidviPalette.raised)

            Section {
                TextEditor(text: $env)
                    .font(.system(.footnote, design: .monospaced))
                    .frame(minHeight: 76)
                    .autocorrectionDisabled()
                    .textInputAutocapitalization(.never)
                    .accessibilityLabel(l.t("Variabelen", "Variables"))
                Button(l.t("Bewaar", "Save")) {
                    guard let list = ProviderOptions.variables(env) else {
                        store.showToast(l.t("Schrijf elke regel als NAAM=waarde.", "Write each line as NAME=value."), isError: true)
                        return
                    }
                    save { $0.env = list }
                }
            } header: {
                Text(l.t("Omgevingsvariabelen", "Environment variables"))
            } footer: {
                Text(l.t("Eén per regel. Zet hier geen sleutels of wachtwoorden in, die horen in de Kluis.", "One per line. Do not put keys or passwords here, they belong in the Vault."))
            }
            .listRowBackground(SmidviPalette.raised)

            Section {
                LabeledContent(l.t("Versie", "Version"), value: (x.version ?? "").isEmpty ? l.t("Nog niet gelezen", "Not read yet") : x.version ?? "")
                Button(l.t("Opnieuw controleren", "Check again")) {
                    Task {
                        _ = await store.runAction(.checkProviderUpdates(id: id))
                        await store.loadSettings()
                    }
                }
                NavigationLink(l.t("Zoek naar updates", "Search for updates")) { UpdatesSettingsView() }
            } header: {
                Text(l.t("Runtime", "Runtime"))
            } footer: {
                Text(l.t("Dit programma hoort bij de server en wordt samen met Smidvi bijgewerkt.", "This program belongs to the server and is updated together with Smidvi."))
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .confirmationDialog(l.t("Alle agents met {0} gebruiken daarna elk vrij account in plaats van hun vaste account.", "All agents with {0} will then use any free account instead of their fixed one.", "\(x.name)"),
                            isPresented: $confirmPool, titleVisibility: .visible) {
            Button(l.t("Alle agents op de pool", "All agents on the pool")) {
                Task {
                    if await store.runAction(.named("pool_agents", Asks.Provider(provider: id)), successToast: l.t("Alle agents gebruiken de pool.", "All agents use the pool.")) != nil { await store.refreshStart() }
                }
            }
        }
    }

    @ViewBuilder
    private func models(_ x: ProviderInfo, _ o: ProviderOptions) -> some View {
        let all = x.choices ?? []
        if !all.isEmpty {
            let on = o.models.isEmpty ? all.count : all.filter { o.models.contains($0.value) }.count
            NavigationLink { ModelChoiceView(all: all, chosen: o.models) { list in save { $0.models = list } } } label: {
                LabeledContent(l.t("Modellen", "Models"), value: "\(on) " + l.t("van", "of") + " \(all.count)")
            }
        }
        Button {
            fetching = true
            Task {
                let b = await store.probeBrain(id: id, options: [:])
                await store.loadSettings()
                if let b, !b.problem.isEmpty { store.showToast(l.t("De AI kon niet starten. Controleer het account.", "The AI could not start. Check the account."), isError: true) }
                fetching = false
            }
        } label: {
            HStack {
                Text(all.isEmpty ? l.t("Modellenlijst ophalen", "Get the list of models") : l.t("Modellenlijst vernieuwen", "Refresh the list of models"))
                Spacer()
                if fetching { ProgressView() }
            }
        }
        .disabled(fetching)
    }

    @ViewBuilder
    private func pool(_ x: ProviderInfo, _ o: ProviderOptions, _ live: [Account]) -> some View {
        Section {
            Picker(l.t("Verdeling", "Order"), selection: Binding(get: { o.pool.order }, set: { v in save { $0.pool.order = v } })) {
                Text(l.t("Gelijk verdelen", "Spread evenly")).tag(PoolOrder.spread)
                Text(l.t("Op volgorde", "In order")).tag(PoolOrder.in_order)
            }
            if live.count < 2 { Hint(l.t("Koppel minstens twee accounts om te kunnen wisselen.", "Connect at least two accounts to be able to switch.")) }
            ForEach(Array(live.enumerated()), id: \.element.id) { i, a in
                let paused = o.pool.paused.contains(a.id)
                AccountLimits(account: a) {
                    Button(paused ? l.t("Weer meedoen", "Include again") : l.t("Pauzeren", "Pause")) {
                        save { if paused { $0.pool.paused.removeAll { $0 == a.id } } else { $0.pool.paused.append(a.id) } }
                    }
                    if o.pool.order == .in_order && i > 0 {
                        Button { shift(live, i) } label: { Image(systemName: "arrow.up") }.accessibilityLabel(l.t("Omhoog", "Up"))
                    }
                }
            }
            if !live.isEmpty { Button(l.t("Alle agents op de pool zetten", "Put all agents on the pool")) { confirmPool = true } }
        } header: {
            Text(l.t("Pool van accounts", "Pool of accounts"))
        } footer: {
            Text(l.t("Een agent op de pool gebruikt steeds een vrij account. Is een limiet bereikt of werkt een account niet, dan gaat het gesprek verder op het volgende.", "An agent on the pool always uses a free account. When a limit is reached or an account fails, the chat goes on with the next one."))
        }
        .listRowBackground(SmidviPalette.raised)
    }

    private func shift(_ live: [Account], _ i: Int) {
        var ids = live.map(\.id)
        ids.swapAt(i, i - 1)
        save { $0.pool.accounts = ids }
    }

    @ViewBuilder
    private func conversation(_ o: ProviderOptions, _ can: ProviderCan) -> some View {
        if can.cache {
            Picker(selection: Binding(get: { o.cache }, set: { v in save { $0.cache = v } })) {
                Text(l.t("Standaard van de aanbieder", "Provider default")).tag(PromptCache.default)
                Text(l.t("5 minuten", "5 minutes")).tag(PromptCache.short)
                Text(l.t("1 uur", "1 hour")).tag(PromptCache.long)
            } label: { label(l.t("Promptcache", "Prompt cache"), l.t("Hoelang het begin van een gesprek klaarstaat. Een uur kost bij het opslaan meer, maar scheelt na een pauze.", "How long the start of a chat stays ready. One hour costs more to store, but saves after a pause.")) }
        }
        if can.compact {
            flag(l.t("Comprimeren voordat de cache verloopt", "Compact before the cache expires"), l.t("Vat een groot rustig gesprek (meer dan 100.000 tokens) samen voordat de cache van een uur afloopt.", "Summarises a large idle chat (over 100,000 tokens) before its one hour cache ends."), \.compact_before_expiry, o)
            flag(l.t("Comprimeren op de achtergrond", "Compact in the background"), l.t("Vat een bijna vol gesprek direct na een antwoord samen, zodat jij er niet op wacht.", "Summarises a nearly full chat right after an answer, so you do not wait for it."), \.compact_background, o)
        }
        flag(l.t("Volgend bericht voorstellen", "Suggest the next message"), isClaude ? l.t("Zet na een antwoord een voorstel boven het schrijfveld.", "Puts a suggestion above the message box after an answer.") : l.t("Zet na een antwoord een voorstel boven het schrijfveld. Kost per antwoord één extra kort verzoek.", "Puts a suggestion above the message box after an answer. Costs one extra short request per answer."), \.suggest, o)
        if can.compact_at {
            Picker(selection: Binding(get: { o.compact_at }, set: { v in save { $0.compact_at = v } })) {
                Text(isClaude ? l.t("Standaard van Claude", "Claude default") : l.t("Modellimiet", "Model limit")).tag(UInt64(0))
                ForEach(sizes(o.compact_at), id: \.self) { n in Text(n >= 1_000_000 ? "1M" : n % 1000 == 0 ? "\(n / 1000)K" : "\(n)").tag(n) }
            } label: { label(l.t("Chats comprimeren bij", "Compact chats at"), l.t("Bij dit aantal tokens vat de AI het begin samen. Lager kost minder per bericht, maar laat details weg.", "At this many tokens the AI summarises the start. Lower costs less per message, but drops details.")) }
        }
    }

    private func sizes(_ now: UInt64) -> [UInt64] {
        let list: [UInt64] = [32, 64, 100, 150, 200, 300, 400, 600, 800, 1000].map { $0 * 1000 }.filter { !isClaude || $0 >= 100_000 }
        return now == 0 || list.contains(now) ? list : (list + [now]).sorted()
    }

    private func label(_ title: String, _ help: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title)
            Text(help).font(.footnote).foregroundStyle(SmidviPalette.faint)
        }
    }
}

private struct ModelChoiceView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    let all: [BrainSettingChoice]
    let save: ([String]) -> Void
    @State private var on: Set<String>
    @State private var search = ""
    private var l: L10n { store.l10n }

    init(all: [BrainSettingChoice], chosen: [String], save: @escaping ([String]) -> Void) {
        self.all = all
        self.save = save
        _on = State(initialValue: Set(chosen.isEmpty ? all.map(\.value) : chosen.filter { id in all.contains { $0.value == id } }))
    }

    var body: some View {
        List {
            Section {
                ForEach(all.filter { search.isEmpty || ($0.name + $0.value).localizedCaseInsensitiveContains(search) }) { m in
                    Toggle(m.name.isEmpty ? m.value : m.name, isOn: Binding(get: { on.contains(m.value) }, set: { if $0 { on.insert(m.value) } else { on.remove(m.value) } }))
                        .tint(SmidviPalette.accentFill)
                }
            } footer: { Text(l.t("Alleen aangezette modellen staan in de keuzelijsten.", "Only models that are on appear in the lists.")) }
                .listRowBackground(SmidviPalette.raised)
        }
        .searchable(text: $search, prompt: l.t("Model zoeken", "Search models"))
        .modifier(PageLook(title: "\(on.count) " + l.t("van", "of") + " \(all.count)"))
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button(l.t("Bewaar", "Save")) {
                    save(on.count == all.count ? [] : all.map(\.value).filter(on.contains))
                    dismiss()
                }
                .disabled(on.isEmpty)
            }
            ToolbarItem(placement: .bottomBar) { Button(l.t("Alles kiezen", "Choose all")) { on = Set(all.map(\.value)) } }
        }
    }
}
