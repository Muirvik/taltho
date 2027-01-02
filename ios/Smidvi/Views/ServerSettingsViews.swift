// All 17 Server / Admin Settings screens matching web/static/settings/{admin,actions,connect}.js.

import AVFoundation
import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

// MARK: - 1. Server General & Connection Status

struct ServerGeneralView: View {
    @EnvironmentObject private var store: AppStore

    @State private var general: ServerGeneral = ServerGeneral()
    @State private var logoData: Data?
    @State private var logoItem: PhotosPickerItem?
    @State private var connStatus: ConnectionsView?
    @State private var busy: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        Form {
            Section(l.t("Identiteit", "Identity")) {
                TextField(l.t("Servernaam", "Server name"), text: $general.server_name)
                HStack(spacing: 12) {
                    if let logoData, let img = UIImage(data: logoData) {
                        Image(uiImage: img).resizable().scaledToFit().frame(width: 40, height: 40)
                            .clipShape(RoundedRectangle(cornerRadius: 8))
                    }
                    PhotosPicker(selection: $logoItem, matching: .images) {
                        Text(l.t("Serverlogo kiezen", "Choose server logo"))
                            .foregroundStyle(SmidviPalette.accent)
                    }
                    Spacer()
                    if !general.server_logo.isEmpty {
                        Button(l.t("Wissen", "Clear"), role: .destructive) {
                            general.server_logo = ""
                            logoData = nil
                        }
                        .font(.caption)
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Koppelingen (live status)", "Connections (live status)")) {
                Button(l.t("Status ophalen", "Get status")) {
                    Task {
                        if case .connections(let view) = await store.runAction(.connectionStatus) {
                            connStatus = view
                        }
                    }
                }
                .foregroundStyle(SmidviPalette.accent)
                if let c = connStatus {
                    LabeledContent(l.t("AI-accounts", "AI accounts"), value: "\(c.accounts_connected) / \(c.accounts_total)")
                    LabeledContent("SSH", value: "\(c.ssh_servers)")
                    LabeledContent(l.t("Browserprofielen", "Browser profiles"), value: "\(c.browser_profiles)")
                    LabeledContent("Sites", value: "\(c.sites)")
                    LabeledContent(l.t("MCP-regels", "MCP rules"), value: "\(c.mcp_rules)")
                    if !c.note.isEmpty { Text(c.note).font(.caption).foregroundStyle(SmidviPalette.faint) }
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Verbinding en privacy", "Connection and privacy")) {
                Picker(l.t("Signaalserver", "Signal server"), selection: $general.signal_server) {
                    Text(l.t("Automatisch", "Automatic")).tag("auto")
                    Text(l.t("Aangepast", "Custom")).tag("custom")
                    Text(l.t("Uit", "Off")).tag("off")
                }
                Toggle(l.t("Externe inhoud in chats", "External content in chats"), isOn: $general.external_content)
                    .tint(SmidviPalette.accentFill)
                Toggle(l.t("E-mailconcepten via mailadres", "Email drafts from mail links"), isOn: $general.email_enabled)
                    .tint(SmidviPalette.accentFill)

                Button(l.t("Bewaar", "Save")) {
                    busy = true
                    Task {
                        defer { busy = false }
                        _ = await store.runAction(.saveServerGeneral(general), successToast: l.t("Bewaard", "Saved"))
                    }
                }
                .fontWeight(.semibold)
                .foregroundStyle(SmidviPalette.accent)
                .disabled(busy || general.server_name.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Algemeen", "General"))
        .task {
            await store.loadSettings()
            general = store.settings.server
            if !general.server_logo.isEmpty {
                logoData = await store.downloadImageById(general.server_logo)
            }
        }
        .onChange(of: logoItem) { _, item in
            guard let item else { return }
            Task {
                defer { logoItem = nil }
                if let data = try? await item.loadTransferable(type: Data.self),
                   let uploaded = try? await store.uploadAttachment(fileName: "logo.png", data: data) {
                    general.server_logo = uploaded.id
                    logoData = data
                }
            }
        }
    }
}

// MARK: - 2. Providers & Local ACP Registry

struct ProvidersSettingsView: View {
    @EnvironmentObject private var store: AppStore

    @State private var defaultProvider: String = ""
    @State private var defaultModel: String = ""
    @State private var defaultEffort: String = ""
    @State private var autoDiscover: Bool = false
    @State private var scanHostsText: String = ""
    @State private var checkResults: [String: ProviderCheck] = [:]
    @State private var editingAcp: AcpAgent?
    @State private var creatingAcp: Bool = false
    @State private var confirmDeleteAcp: AcpAgent?
    @State private var busy: Bool = false

    private var l: L10n { store.l10n }
    private var p: ProviderSettings { store.settings.providers }

    var body: some View {
        Form {
            Section(l.t("Standaardmodel", "Default model")) {
                Picker(l.t("Aanbieder", "Provider"), selection: $defaultProvider) {
                    Text(l.t("Automatisch", "Automatic")).tag("")
                    ForEach(p.providers) { pr in Text(pr.name).tag(pr.id) }
                }
                TextField(l.t("Model-ID (leeg = automatisch)", "Model ID (blank = auto)"), text: $defaultModel)
                    .textInputAutocapitalization(.never)
                TextField(l.t("Inspanning (leeg = automatisch)", "Effort (blank = auto)"), text: $defaultEffort)
                    .textInputAutocapitalization(.never)
                Toggle(l.t("Bij openen lokale modellen zoeken", "Discover local models on open"), isOn: $autoDiscover)
                    .tint(SmidviPalette.accentFill)
                VStack(alignment: .leading, spacing: 4) {
                    Text(l.t("Lokale adressen (één host:poort per regel)", "Local addresses (one host:port per line)"))
                        .font(.caption).foregroundStyle(SmidviPalette.faint)
                    TextEditor(text: $scanHostsText)
                        .font(.system(.caption, design: .monospaced))
                        .frame(minHeight: 68)
                }
                Button(l.t("Bewaar", "Save")) {
                    busy = true
                    let hosts = scanHostsText.components(separatedBy: .newlines).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
                    Task {
                        defer { busy = false }
                        _ = await store.runAction(.saveProviderSettings(
                            default_provider: defaultProvider,
                            default_model: defaultModel.trimmingCharacters(in: .whitespaces),
                            default_effort: defaultEffort.trimmingCharacters(in: .whitespaces),
                            auto_discover_local: autoDiscover,
                            scan_hosts: hosts
                        ), successToast: l.t("Bewaard", "Saved"))
                    }
                }
                .fontWeight(.semibold)
                .foregroundStyle(SmidviPalette.accent)
                .disabled(busy)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Beschikbaar op deze server", "Available on this server")) {
                ForEach(p.providers) { pr in
                    VStack(alignment: .leading, spacing: 8) {
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(pr.name).font(.body.weight(.semibold))
                                Text("\(pr.kind) · \(pr.connected ? l.t("Ingesteld", "Configured") : l.t("Niet ingesteld", "Not configured")) · \(pr.accounts) accounts")
                                    .font(.caption)
                                    .foregroundStyle(SmidviPalette.soft)
                            }
                            Spacer()
                            Button(l.t("Controleer", "Check")) {
                                Task {
                                    if case .providerCheck(let res) = await store.runAction(.checkProviderUpdates(id: pr.id)) {
                                        checkResults[pr.id] = res
                                    }
                                }
                            }
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(SmidviPalette.accent)
                            .buttonStyle(.borderless)
                        }
                        if pr.options != nil {
                            NavigationLink(l.t("Instellingen en pool", "Settings and pool")) { ProviderView(id: pr.id) }
                                .font(.subheadline)
                        }
                        if !pr.models.isEmpty {
                            DisclosureGroup("\(l.t("Modellen", "Models")) (\(pr.models.count))") {
                                ForEach(pr.models, id: \.self) { m in
                                    Text(m).font(.system(.caption2, design: .monospaced)).foregroundStyle(SmidviPalette.faint)
                                }
                            }
                            .font(.caption)
                        }
                        if let res = checkResults[pr.id] {
                            Text([res.version, res.status, res.detail].filter { !$0.isEmpty }.joined(separator: " · "))
                                .font(.caption2)
                                .foregroundStyle(SmidviPalette.soft)
                        }
                    }
                    .padding(.vertical, 2)
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Lokale modellen", "Local models")) {
                Button(l.t("Opnieuw scannen", "Rescan")) {
                    Task { _ = await store.runAction(.refreshProviders, successToast: l.t("Bijgewerkt", "Refreshed")) }
                }
                .foregroundStyle(SmidviPalette.accent)
                .disabled(p.scan_hosts.isEmpty)

                if p.local_models.isEmpty {
                    Text(p.scan_hosts.isEmpty ? l.t("Vul eerst een lokaal adres in en sla op.", "Save a local address first.") : l.t("Geen lokale modellen gevonden.", "No local models found."))
                        .font(.caption).foregroundStyle(SmidviPalette.faint)
                } else {
                    ForEach(p.local_models) { m in
                        LabeledContent(m.name, value: "\(m.provider) · \(m.endpoint)")
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Lokaal ACP-register", "Local ACP registry")) {
                Button {
                    creatingAcp = true
                } label: {
                    Label(l.t("Eigen ACP-agent toevoegen", "Add custom ACP agent"), systemImage: "plus.circle")
                        .foregroundStyle(SmidviPalette.accent)
                }
                ForEach(p.acp_agents) { a in
                    HStack {
                        Button {
                            editingAcp = a
                        } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(a.name).foregroundStyle(SmidviPalette.ink).font(.body.weight(.medium))
                                Text(a.command).font(.system(.caption, design: .monospaced)).foregroundStyle(SmidviPalette.soft)
                            }
                        }
                        .buttonStyle(.press)
                        Spacer()
                        Button(role: .destructive) {
                            confirmDeleteAcp = a
                        } label: {
                            Image(systemName: "trash").font(.caption)
                        }
                        .buttonStyle(.press)
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Aanbieders", "Providers"))
        .task {
            await store.loadSettings()
            defaultProvider = p.default_provider
            defaultModel = p.default_model
            defaultEffort = p.default_effort
            autoDiscover = p.auto_discover_local
            scanHostsText = p.scan_hosts.joined(separator: "\n")
        }
        .sheet(isPresented: $creatingAcp) { AcpAgentEditorSheet(existing: nil) }
        .sheet(item: $editingAcp) { a in AcpAgentEditorSheet(existing: a) }
        .confirmationDialog(
            l.t("ACP-agent verwijderen?", "Delete this ACP agent?"),
            isPresented: Binding(get: { confirmDeleteAcp != nil }, set: { if !$0 { confirmDeleteAcp = nil } }),
            titleVisibility: .visible
        ) {
            if let a = confirmDeleteAcp {
                Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                    Task {
                        if await store.runAction(.deleteAcpAgent(id: a.id, confirm: true), successToast: l.t("Verwijderd", "Deleted")) != nil {
                            await store.refreshStart()
                        }
                    }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }
}

private struct AcpAgentEditorSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    let existing: AcpAgent?
    @State private var name: String = ""
    @State private var description: String = ""
    @State private var command: String = ""
    @State private var argsText: String = ""
    @State private var saving: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(l.t("Naam", "Name"), text: $name)
                    TextField(l.t("Beschrijving", "Description"), text: $description)
                    TextField(l.t("Programma (command)", "Program (command)"), text: $command)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    VStack(alignment: .leading, spacing: 4) {
                        Text(l.t("Argumenten (één per regel)", "Arguments (one per line)")).font(.caption).foregroundStyle(SmidviPalette.faint)
                        TextEditor(text: $argsText).font(.system(.caption, design: .monospaced)).frame(minHeight: 80)
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(existing == nil ? l.t("ACP-agent toevoegen", "Add ACP agent") : l.t("ACP-agent bewerken", "Edit ACP agent"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(l.t("Annuleer", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        saving = true
                        var a = existing ?? AcpAgent()
                        a.name = name.trimmingCharacters(in: .whitespacesAndNewlines)
                        a.description = description
                        a.command = command.trimmingCharacters(in: .whitespacesAndNewlines)
                        a.args = argsText.components(separatedBy: .newlines).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
                        Task {
                            defer { saving = false }
                            if await store.runAction(.saveAcpAgent(a), successToast: l.t("Bewaard", "Saved")) != nil {
                                await store.refreshStart()
                                dismiss()
                            }
                        }
                    }
                    .disabled(saving || name.trimmingCharacters(in: .whitespaces).isEmpty || command.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
            .onAppear {
                if let existing {
                    name = existing.name
                    description = existing.description
                    command = existing.command
                    argsText = existing.args.joined(separator: "\n")
                }
            }
        }
    }
}

// MARK: - 3. Personality

struct PersonalitySettingsView: View {
    @EnvironmentObject private var store: AppStore
    @State private var p: PersonalitySettings = PersonalitySettings()
    @State private var saving: Bool = false
    private var l: L10n { store.l10n }

    var body: some View {
        Form {
            Section(l.t("Basisstijl voor alle agents", "Baseline style for all agents")) {
                Picker(l.t("Antwoordstijl", "Reply style"), selection: $p.answer_style) {
                    Text(l.t("Natuurlijk", "Natural")).tag(AnswerStyle.natural)
                    Text(l.t("Klassiek", "Classic")).tag(AnswerStyle.classic)
                }
                Toggle(l.t("Eigen gedrag delen met alle agents", "Share custom behaviour with all agents"), isOn: $p.own_behavior)
                    .tint(SmidviPalette.accentFill)
                VStack(alignment: .leading, spacing: 4) {
                    Text(l.t("Over mij", "About me")).font(.caption).foregroundStyle(SmidviPalette.faint)
                    TextEditor(text: $p.about_me).frame(minHeight: 88)
                }
                VStack(alignment: .leading, spacing: 4) {
                    Text(l.t("Regels voor elke agent", "Rules for every agent")).font(.caption).foregroundStyle(SmidviPalette.faint)
                    TextEditor(text: $p.rules).frame(minHeight: 140)
                }
                Button(l.t("Bewaar", "Save")) {
                    saving = true
                    Task {
                        defer { saving = false }
                        _ = await store.runAction(.savePersonality(p), successToast: l.t("Bewaard", "Saved"))
                    }
                }
                .fontWeight(.semibold)
                .foregroundStyle(SmidviPalette.accent)
                .disabled(saving)
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Persoonlijkheid", "Personality"))
        .task {
            await store.loadSettings()
            p = store.settings.personality
        }
    }
}

// MARK: - 4. Agent Defaults & Voices

struct AgentDefaultsView: View {
    @EnvironmentObject private var store: AppStore

    @State private var d: AgentDefaults = AgentDefaults()
    @State private var geminiKey: String = ""
    @State private var speechStatusText: String = ""
    @State private var confirmClearGemini: Bool = false
    @State private var saving: Bool = false
    @StateObject private var voice = VoiceController()

    private var l: L10n { store.l10n }
    private var localVoices: [AVSpeechSynthesisVoice] { VoiceController.localVoices() }

    var body: some View {
        Form {
            Section(l.t("Threads en tijdzone", "Threads and time zone")) {
                Picker(l.t("Tijdzone", "Time zone"), selection: $d.timezone) {
                    Text("\(l.t("Automatisch", "Automatic")) (\(store.serverZone))").tag("")
                    ForEach(TimeZone.knownTimeZoneIdentifiers.sorted(), id: \.self) { tz in
                        Text(tz).tag(tz)
                    }
                }
                Stepper(l.t("Threads tegelijk (0=auto): {0}", "Concurrent threads (0=auto): {0}", "\(d.threads_total)"),
                        value: $d.threads_total, in: 0...256)
                Stepper(l.t("Parallel per agent: {0}", "Parallel per agent: {0}", "\(d.parallel_per_agent)"),
                        value: $d.parallel_per_agent, in: 1...64)
                Stepper(l.t("Max. agents: {0}", "Max agents: {0}", "\(d.max_agents)"),
                        value: $d.max_agents, in: 1...10000, step: 5)
                Toggle(l.t("Credits toestaan", "Allow credits"), isOn: $d.credits_enabled).tint(SmidviPalette.accentFill)
                Stepper(l.t("Eerst vragen boven: {0}", "Ask first above: {0}", "\(d.ask_above_credits)"),
                        value: $d.ask_above_credits, in: 0...1000000, step: 10)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Gedrag", "Behaviour")) {
                Toggle(l.t("Lokale scripts", "Local scripts"), isOn: $d.local_scripts).tint(SmidviPalette.accentFill)
                Toggle(l.t("Nieuwe chats starten", "Start new chats"), isOn: $d.start_new_chats).tint(SmidviPalette.accentFill)
                Toggle(l.t("Plan tonen voor lange taken", "Show a plan for long tasks"), isOn: $d.plan_before_long_tasks).tint(SmidviPalette.accentFill)
                Picker(l.t("Tijdens het werk", "While working"), selection: $d.steer_while_working) {
                    Text(l.t("Bijsturen", "Steer")).tag("steer")
                    Text(l.t("Wachtrij", "Queue")).tag("queue")
                    Text(l.t("Uit", "Off")).tag("off")
                }
                Toggle(l.t("Smidvi vermelden in commits", "Credit Smidvi in commits"), isOn: $d.include_in_commits).tint(SmidviPalette.accentFill)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Spraak naar tekst", "Speech to text")) {
                Text(l.t("TinyASR herkent spraak op dit apparaat in de taal van de app.", "TinyASR recognises speech on this device in the app language."))
                Button(l.t("Spraakstatus controleren", "Check voice status")) {
                    speechStatusText = "\(localVoices.count) \(l.t("lokale iOS-stemmen", "local iOS voices"))"
                }
                .foregroundStyle(SmidviPalette.accent)
                if !speechStatusText.isEmpty {
                    Text(speechStatusText).font(.caption).foregroundStyle(SmidviPalette.soft)
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section("Gemini Live") {
                LabeledContent(l.t("Status", "Status"), value: d.gemini_key_set ? l.t("Opgeslagen", "Saved") : l.t("Niet ingesteld", "Not set"))
                SecureField(l.t("Gemini API-sleutel", "Gemini API key"), text: $geminiKey)
                HStack {
                    Button(d.gemini_key_set ? l.t("Sleutel vervangen", "Replace key") : l.t("Bewaar sleutel", "Save key")) {
                        Task {
                            if await store.runAction(.setGeminiLiveKey(key: geminiKey), successToast: l.t("Sleutel bewaard", "Key saved")) != nil {
                                geminiKey = ""
                                d = store.settings.defaults
                            }
                        }
                    }
                    .foregroundStyle(SmidviPalette.accent)
                    .disabled(geminiKey.isEmpty)
                    Spacer()
                    if d.gemini_key_set {
                        Button(l.t("Verwijder", "Remove"), role: .destructive) {
                            confirmClearGemini = true
                        }
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)

            if !store.agents.isEmpty {
                Section(l.t("Agentstemmen op dit apparaat", "Per-agent voices on this device")) {
                    if !localVoices.isEmpty {
                        Button(l.t("Stemmen willekeurig verdelen", "Randomise voices")) {
                            let shuffled = localVoices.shuffled()
                            d.voices = store.agents.enumerated().map { idx, a in
                                let name = shuffled[idx % shuffled.count].name
                                return AgentVoice(agent: a.id, speech: name, answer: name)
                            }
                        }
                        .foregroundStyle(SmidviPalette.accent)
                    }

                    ForEach(store.agents) { agent in
                        let currentVoice = d.voices.first(where: { $0.agent == agent.id })?.answer ?? ""
                        HStack {
                            Picker(agent.name, selection: Binding(
                                get: { currentVoice },
                                set: { picked in
                                    d.voices.removeAll { $0.agent == agent.id }
                                    d.voices.append(AgentVoice(agent: agent.id, speech: picked, answer: picked))
                                }
                            )) {
                                Text(l.t("Standaard", "Default")).tag("")
                                ForEach(localVoices, id: \.identifier) { v in
                                    Text("\(v.name) · \(v.language)").tag(v.name)
                                }
                            }
                            if !localVoices.isEmpty {
                                Button {
                                    voice.speak(l.t("Welkom bij Smidvi.", "Welcome to Smidvi."), voiceName: currentVoice, language: store.language)
                                } label: {
                                    Image(systemName: "play.circle.fill")
                                        .foregroundStyle(SmidviPalette.accent)
                                }
                                .buttonStyle(.press)
                            }
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }

            Section {
                Button(l.t("Standaarden bewaren", "Save defaults")) {
                    saving = true
                    Task {
                        defer { saving = false }
                        if await store.runAction(.saveAgentDefaults(d), successToast: l.t("Bewaard", "Saved")) != nil {
                            await store.refreshStart()
                        }
                    }
                }
                .fontWeight(.semibold)
                .foregroundStyle(SmidviPalette.accent)
                .disabled(saving)
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Standaarden voor agents", "Agent defaults"))
        .task {
            await store.loadSettings()
            d = store.settings.defaults
        }
        .onDisappear { voice.stopSpeaking() }
        .confirmationDialog(
            l.t("Gemini-sleutel verwijderen?", "Remove Gemini key?"),
            isPresented: $confirmClearGemini,
            titleVisibility: .visible
        ) {
            Button(l.t("Verwijderen", "Remove"), role: .destructive) {
                Task {
                    if await store.runAction(.clearGeminiLiveKey, successToast: l.t("Verwijderd", "Removed")) != nil {
                        d = store.settings.defaults
                    }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }
}

// MARK: - 5. Memory Settings

struct MemorySettingsView: View {
    @EnvironmentObject private var store: AppStore
    @State private var m: MemorySettings = MemorySettings()
    @State private var saving: Bool = false
    private var l: L10n { store.l10n }

    var body: some View {
        Form {
            Section(l.t("Herinneringen en leren", "Memories and learning")) {
                Stepper(l.t("Herinneringen per agent: {0}", "Memories per agent: {0}", "\(m.memories_per_agent)"),
                        value: $m.memories_per_agent, in: 1...100000, step: 32)
                Stepper(l.t("Controle na beurten (0=uit): {0}", "Turns between reviews (0=off): {0}", "\(m.review_every_turns)"),
                        value: $m.review_every_turns, in: 0...1000)
                Stepper(l.t("Max. skills per agent: {0}", "Max skills per agent: {0}", "\(m.skills_per_agent)"),
                        value: $m.skills_per_agent, in: 1...10000, step: 16)
                Picker(l.t("Skills leren", "Learn skills"), selection: $m.skill_learning) {
                    Text(l.t("Eerst vragen", "Ask first")).tag(SkillLearning.ask)
                    Text(l.t("Automatisch", "Automatic")).tag(SkillLearning.auto)
                    Text(l.t("Uit", "Off")).tag(SkillLearning.off)
                }
                Toggle(l.t("Leren van browsen", "Learn from browsing"), isOn: $m.learn_from_browser)
                    .tint(SmidviPalette.accentFill)
                Button(l.t("Bewaar", "Save")) {
                    saving = true
                    Task {
                        defer { saving = false }
                        _ = await store.runAction(.saveMemorySettings(m), successToast: l.t("Bewaard", "Saved"))
                    }
                }
                .fontWeight(.semibold)
                .foregroundStyle(SmidviPalette.accent)
                .disabled(saving)
            }
            .listRowBackground(SmidviPalette.raised)

            Section {
                NavigationLink(l.t("Herinneringen beheren", "Manage memories")) { MemoryView() }
                NavigationLink(l.t("Skills", "Skills")) { SkillsView() }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Geheugen-instellingen", "Memory settings"))
        .task {
            await store.loadSettings()
            m = store.settings.memory
        }
    }
}

// MARK: - 6. Browser Profiles

struct BrowserProfilesView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.openURL) private var openURL
    @State private var editing: BrowserProfile?
    @State private var creating: Bool = false
    @State private var confirmDelete: BrowserProfile?

    private var l: L10n { store.l10n }

    var body: some View {
        List {
            Section(l.t("Browserprofielen", "Browser profiles")) {
                if store.settings.browser_profiles.isEmpty {
                    Text(l.t("Nog geen browserprofielen.", "No browser profiles yet.")).foregroundStyle(SmidviPalette.faint)
                } else {
                    ForEach(store.settings.browser_profiles) { profile in
                        VStack(alignment: .leading, spacing: 4) {
                            HStack {
                                Text(profile.name).font(.body.weight(.semibold))
                                Spacer()
                                Text(profile.enabled ? l.t("Actief", "Enabled") : l.t("Uit", "Disabled"))
                                    .font(.caption2)
                                    .foregroundStyle(profile.enabled ? SmidviPalette.ok : SmidviPalette.faint)
                            }
                            Text(store.agent(for: profile.agent)?.name ?? profile.agent)
                                .font(.caption).foregroundStyle(SmidviPalette.soft)
                            if !profile.proxy.isEmpty {
                                Text("Proxy: \(profile.proxy)").font(.caption2).foregroundStyle(SmidviPalette.faint)
                            }
                            let matchingSites = store.settings.sites.filter { $0.agents.isEmpty || $0.agents.contains(profile.agent) }
                            if profile.enabled && !matchingSites.isEmpty {
                                ScrollView(.horizontal, showsIndicators: false) {
                                    HStack(spacing: 8) {
                                        ForEach(matchingSites) { s in
                                            if let url = SmidviHelpers.isSafeHTTPS(s.url) {
                                                Button(s.name) { openURL(url) }
                                                    .font(.caption2)
                                                    .buttonStyle(.bordered)
                                            }
                                        }
                                    }
                                }
                            }
                            HStack {
                                Button(l.t("Bewerken", "Edit")) { editing = profile }
                                    .font(.caption.weight(.semibold)).foregroundStyle(SmidviPalette.accent)
                                Spacer()
                                Button(role: .destructive) { confirmDelete = profile } label: {
                                    Image(systemName: "trash").font(.caption)
                                }
                            }
                            .buttonStyle(.press)
                        }
                        .padding(.vertical, 4)
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Browserprofielen", "Browser profiles"))
        .toolbar {
            if !store.agents.isEmpty {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { creating = true } label: { Image(systemName: "plus").foregroundStyle(SmidviPalette.accent) }
                }
            }
        }
        .task { await store.loadSettings() }
        .sheet(isPresented: $creating) { BrowserProfileEditorSheet(existing: nil) }
        .sheet(item: $editing) { p in BrowserProfileEditorSheet(existing: p) }
        .confirmationDialog(
            l.t("Browserprofiel verwijderen?", "Delete browser profile?"),
            isPresented: Binding(get: { confirmDelete != nil }, set: { if !$0 { confirmDelete = nil } }),
            titleVisibility: .visible
        ) {
            if let p = confirmDelete {
                Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                    Task { _ = await store.runAction(.deleteBrowserProfile(id: p.id, confirm: true), successToast: l.t("Verwijderd", "Deleted")) }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }
}

private struct BrowserProfileEditorSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    let existing: BrowserProfile?
    @State private var p: BrowserProfile = BrowserProfile()
    @State private var saving: Bool = false
    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(l.t("Naam", "Name"), text: $p.name)
                    Picker(l.t("Agent", "Agent"), selection: $p.agent) {
                        Text(l.t("Kies een agent", "Choose an agent")).tag("")
                        ForEach(store.agents) { a in Text(a.name).tag(a.id) }
                    }
                    TextField(l.t("Proxy (zonder wachtwoord)", "Proxy (without password)"), text: $p.proxy)
                        .textInputAutocapitalization(.never)
                    TextField(l.t("User-agent", "User agent"), text: $p.user_agent)
                        .textInputAutocapitalization(.never)
                    Toggle(l.t("Actief", "Enabled"), isOn: $p.enabled).tint(SmidviPalette.accentFill)
                }
                .listRowBackground(SmidviPalette.raised)
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(existing == nil ? l.t("Nieuw profiel", "New profile") : l.t("Profiel bewerken", "Edit profile"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(l.t("Annuleer", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        saving = true
                        Task {
                            defer { saving = false }
                            if await store.runAction(.saveBrowserProfile(p), successToast: l.t("Bewaard", "Saved")) != nil {
                                dismiss()
                            }
                        }
                    }
                    .disabled(saving || p.name.trimmingCharacters(in: .whitespaces).isEmpty || p.agent.isEmpty)
                }
            }
            .onAppear {
                p = existing ?? BrowserProfile(agent: store.agents.first?.id ?? "", enabled: true)
            }
        }
    }
}

// MARK: - 7. Sites

struct SitesSettingsView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.openURL) private var openURL
    @State private var editing: Site?
    @State private var creating: Bool = false
    @State private var confirmDelete: Site?
    @State private var matchedLoginsBySite: [String: [VaultItem]] = [:]

    private var l: L10n { store.l10n }

    var body: some View {
        List {
            Section {
                Text(l.t("Websites die agents als vaste verwijzing in hun instructies krijgen.",
                         "Websites that agents receive as standing references in their instructions."))
                    .font(.caption).foregroundStyle(SmidviPalette.soft)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Sites", "Sites")) {
                if store.settings.sites.isEmpty {
                    Text(l.t("Nog geen sites.", "No sites yet.")).foregroundStyle(SmidviPalette.faint)
                } else {
                    ForEach(store.settings.sites) { site in
                        VStack(alignment: .leading, spacing: 8) {
                            Text(site.name).font(.body.weight(.semibold))
                            Text(site.url).font(.caption).foregroundStyle(SmidviPalette.accent)
                            if !site.note.isEmpty {
                                Text(site.note).font(.caption).foregroundStyle(SmidviPalette.soft)
                            }
                            if let matches = matchedLoginsBySite[site.id] {
                                Text(matches.isEmpty
                                     ? l.t("Geen bijpassende logins in kluis.", "No matching vault logins.")
                                     : matches.map { "\($0.name) (\($0.username))" }.joined(separator: ", "))
                                    .font(.caption2).foregroundStyle(SmidviPalette.faint)
                            }
                            HStack(spacing: 12) {
                                if let url = SmidviHelpers.isSafeHTTPS(site.url) {
                                    Button(l.t("Openen", "Open")) { openURL(url) }
                                        .foregroundStyle(SmidviPalette.accent)
                                }
                                Button(l.t("Logins", "Logins")) { findLogins(for: site) }
                                Button(l.t("Bewerken", "Edit")) { editing = site }
                                Spacer()
                                Button(role: .destructive) { confirmDelete = site } label: {
                                    Image(systemName: "trash")
                                }
                            }
                            .font(.caption.weight(.semibold))
                            .buttonStyle(.press)
                        }
                        .padding(.vertical, 4)
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Sites", "Sites"))
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button { creating = true } label: { Image(systemName: "plus").foregroundStyle(SmidviPalette.accent) }
            }
        }
        .task { await store.loadSettings() }
        .sheet(isPresented: $creating) { SiteEditorSheet(existing: nil) }
        .sheet(item: $editing) { s in SiteEditorSheet(existing: s) }
        .confirmationDialog(
            l.t("Site verwijderen?", "Delete this site?"),
            isPresented: Binding(get: { confirmDelete != nil }, set: { if !$0 { confirmDelete = nil } }),
            titleVisibility: .visible
        ) {
            if let s = confirmDelete {
                Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                    Task { _ = await store.runAction(.deleteSite(id: s.id, confirm: true), successToast: l.t("Verwijderd", "Deleted")) }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }

    private func findLogins(for site: Site) {
        guard let host = URL(string: site.url)?.host?.lowercased() else { return }
        Task {
            if case .vaultItems(let items) = try? await store.askRaw(.vaultItems) {
                matchedLoginsBySite[site.id] = items.filter {
                    $0.kind == .login && URL(string: $0.url)?.host?.lowercased() == host
                }
            }
        }
    }
}

private struct SiteEditorSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    let existing: Site?
    @State private var s: Site = Site()
    @State private var saving: Bool = false
    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(l.t("Naam", "Name"), text: $s.name)
                    TextField("URL (https://...)", text: $s.url)
                        .keyboardType(.URL)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    VStack(alignment: .leading, spacing: 4) {
                        Text(l.t("Notitie", "Note")).font(.caption).foregroundStyle(SmidviPalette.faint)
                        TextEditor(text: $s.note).frame(minHeight: 72)
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Tonen aan (leeg = alle agents)", "Show to (empty = all agents)")) {
                    ForEach(store.agents) { a in
                        Toggle(a.name, isOn: Binding(
                            get: { s.agents.contains(a.id) },
                            set: { on in
                                if on { if !s.agents.contains(a.id) { s.agents.append(a.id) } }
                                else { s.agents.removeAll { $0 == a.id } }
                            }
                        ))
                        .tint(SmidviPalette.accentFill)
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(existing == nil ? l.t("Site toevoegen", "Add site") : l.t("Site bewerken", "Edit site"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(l.t("Annuleer", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        saving = true
                        Task {
                            defer { saving = false }
                            if await store.runAction(.saveSite(s), successToast: l.t("Bewaard", "Saved")) != nil { dismiss() }
                        }
                    }
                    .disabled(saving || s.name.trimmingCharacters(in: .whitespaces).isEmpty || s.url.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
            .onAppear { s = existing ?? Site() }
        }
    }
}

// MARK: - 8. Members

struct MembersSettingsView: View {
    @EnvironmentObject private var store: AppStore
    @State private var editing: Member?
    @State private var confirmDelete: Member?
    private var l: L10n { store.l10n }

    var body: some View {
        List {
            Section(l.t("Leden", "Members")) {
                ForEach(store.settings.members) { member in
                    HStack {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(member.name).font(.body.weight(.semibold))
                            if member.owner {
                                Text(l.t("Eigenaar", "Owner")).font(.caption).foregroundStyle(SmidviPalette.accent)
                            } else {
                                let roleLabel = member.active
                                    ? (member.role == "member" ? l.t("Chatten", "Chat") : l.t("Alleen lezen", "Read only"))
                                    : l.t("Inactief", "Inactive")
                                Text("\(roleLabel) · \(member.allowed_agents.count) agents")
                                    .font(.caption).foregroundStyle(SmidviPalette.soft)
                            }
                        }
                        Spacer()
                        if !member.owner {
                            Button(l.t("Bewerk", "Edit")) { editing = member }
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(SmidviPalette.accent)
                                .buttonStyle(.press)
                            Button(role: .destructive) { confirmDelete = member } label: {
                                Image(systemName: "trash").font(.caption)
                            }
                            .buttonStyle(.press)
                            .padding(.leading, 8)
                        }
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Leden", "Members"))
        .task { await store.loadSettings() }
        .refreshable { await store.loadSettings() }
        .sheet(item: $editing) { m in MemberEditorSheet(member: m) }
        .confirmationDialog(
            l.t("Lid verwijderen? Het account, sessies en eigen chats verdwijnen.", "Delete member? Their account, sessions and personal chats will be lost."),
            isPresented: Binding(get: { confirmDelete != nil }, set: { if !$0 { confirmDelete = nil } }),
            titleVisibility: .visible
        ) {
            if let m = confirmDelete {
                Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                    Task {
                        if await store.runAction(.deleteMember(id: m.id, confirm: true), successToast: l.t("Lid verwijderd", "Member deleted")) != nil {
                            await store.loadSettings()
                        }
                    }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }
}

private struct MemberEditorSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    let member: Member
    @State private var name: String = ""
    @State private var role: String = "viewer"
    @State private var active: Bool = true
    @State private var allowedAgents: Set<String> = []
    @State private var fullAgents: Set<String> = []
    @State private var saving: Bool = false
    @State private var confirmSave: Bool = false
    private var l: L10n { store.l10n }

    private var allowedForMembers: [Agent] {
        store.agents.filter { agent in
            store.settings.roles.contains { role in
                role.agents.contains { $0.agent == agent.id && ($0.access == .manage || $0.access == .chat) }
            }
        }
    }

    private func commitSave() {
        saving = true
        let allowedIDs = Set(allowedForMembers.map(\.id))
        let keptAllowed = allowedAgents.intersection(allowedIDs)
        let keptFull = fullAgents.intersection(keptAllowed)
        let edit = MemberEdit(
            id: member.id,
            name: name.trimmingCharacters(in: .whitespaces),
            role: role,
            active: active,
            allowed_agents: Array(keptAllowed),
            full_agents: Array(keptFull),
            limits: store.serverWorkspaceLimits ? limits.filter { keptAllowed.contains($0.key) } : nil
        )
        Task {
            defer { saving = false }
            if await store.runAction(.saveMember(edit), successToast: l.t("Toegang gewijzigd", "Access updated")) != nil {
                await store.loadSettings()
                dismiss()
            }
        }
    }

    @State private var limits: [String: MemberLimits] = [:]
    private func permission(_ id: String, _ key: WritableKeyPath<MemberLimits, Bool>, blocked: Bool, inverse: Bool = true) -> Binding<Bool> {
        Binding(get: { !blocked && ((limits[id] ?? MemberLimits())[keyPath: key] != inverse) },
                set: { on in
                    var value = limits[id] ?? MemberLimits()
                    value[keyPath: key] = on != inverse
                    if value.offline { value.lan = false }
                    limits[id] = value
                })
    }
    @ViewBuilder private func options(_ a: Agent) -> some View {
        let filesOff = a.limits?.no_files == true
        let netOff = a.limits?.offline == true
        let lanOff = !a.network || netOff || limits[a.id]?.offline == true
        let off = l.t("Uitgeschakeld bij de agent.", "Disabled for the agent.")
                Toggle(isOn: permission(a.id, \.no_files, blocked: filesOff)) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(l.t("Bijlagen", "Attachments"))
                        Text(filesOff ? off : l.t("Foto’s, video’s, GIF’s en bestanden delen in de chat. Eerdere bestanden blijven bewaard.", "Share photos, videos, GIFs and files in chat. Existing files are kept.")).font(.caption).foregroundStyle(SmidviPalette.faint)
                    }
                }.disabled(filesOff).tint(SmidviPalette.accentFill)
        if store.serverRights == .shielded || (store.serverPerAgent && !a.full) {
                Toggle(isOn: permission(a.id, \.offline, blocked: netOff)) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(l.t("Internet", "Internet"))
                        Text(netOff ? off : l.t("Geeft de werkruimte internet. Zonder internet werken sommige AI-diensten niet.", "Connect the workspace to the internet. Some AI services need this to work.")).font(.caption).foregroundStyle(SmidviPalette.faint)
                    }
                }.disabled(netOff).tint(SmidviPalette.accentFill)
                Toggle(isOn: permission(a.id, \.lan, blocked: lanOff, inverse: false)) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(l.t("Thuisnetwerk", "Local network"))
                        Text(!a.network ? off : l.t("Geeft ook toegang tot apparaten op je netwerk. Laat dit normaal uit.", "Also allow access to devices on your network. Usually best left off.")).font(.caption).foregroundStyle(SmidviPalette.faint)
                    }
                }.disabled(lanOff).tint(SmidviPalette.accentFill)
        }
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(l.t("Naam", "Name"), text: $name)
                    Picker(l.t("Rol", "Role"), selection: $role) {
                        Text(l.t("Alleen lezen", "Read only")).tag("viewer")
                        Text(l.t("Chatten", "Chat")).tag("member")
                    }
                    Toggle(l.t("Actief", "Active"), isOn: $active).tint(SmidviPalette.accentFill)
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Toegang tot agents", "Agent access")) {
                    if allowedForMembers.isEmpty {
                        Text(l.t("Geen agents beschikbaar voor leden. Controleer Agentrechten.", "No agents available for members. Check Agent permissions."))
                            .font(.caption).foregroundStyle(SmidviPalette.faint)
                    } else {
                        ForEach(allowedForMembers) { a in
                            Toggle(a.name, isOn: Binding(
                                get: { allowedAgents.contains(a.id) },
                                set: { on in if on { allowedAgents.insert(a.id) } else { allowedAgents.remove(a.id); fullAgents.remove(a.id); limits[a.id]?.lan = false } }
                            ))
                            .tint(SmidviPalette.accentFill)
                            if store.serverWorkspaceLimits && allowedAgents.contains(a.id) {
                                options(a).padding(.leading, 14)
                            }
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                if store.serverPerAgent && allowedForMembers.contains(where: { $0.full && allowedAgents.contains($0.id) }) {
                    Section {
                        ForEach(allowedForMembers.filter { $0.full && allowedAgents.contains($0.id) }) { a in
                            Toggle(a.name, isOn: Binding(
                                get: { fullAgents.contains(a.id) },
                                set: { on in if on { fullAgents.insert(a.id) } else { fullAgents.remove(a.id) } }
                            ))
                            .tint(SmidviPalette.accentFill)
                        }
                    } header: {
                        Text(l.t("Ook met volledige rechten", "Also with full rights"))
                    } footer: {
                        Text(l.t("Elk lid werkt met een agent in een eigen, afgeschermde computer. Vink je een agent met volledige rechten aan, dan kan dat lid alles op de server lezen en veranderen. De AI-aanmelding van een agent kan een lid die ermee praat mogelijk lezen.",
                                 "Each member works with an agent in a separate computer of its own. If you tick an agent with full rights, that member can read and change everything on the server. A member who talks with an agent may be able to read its AI sign-in."))
                    }
                    .listRowBackground(SmidviPalette.raised)
                }
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(member.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(l.t("Annuleer", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        if active && role == "member" && !allowedAgents.isEmpty {
                            confirmSave = true
                        } else {
                            commitSave()
                        }
                    }
                    .disabled(saving || name.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
            .confirmationDialog(l.t("Toegang wijzigen", "Change access"), isPresented: $confirmSave, titleVisibility: .visible) {
                Button(l.t("Bewaar", "Save")) { commitSave() }
                Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
            } message: {
                Text(store.serverPerAgent
                     ? l.t("Elk lid werkt met een agent in een eigen, afgeschermde computer. Vink je een agent met volledige rechten aan, dan kan dat lid alles op de server lezen en veranderen. De AI-aanmelding van een agent kan een lid die ermee praat mogelijk lezen.",
                           "Each member works with an agent in a separate computer of its own. If you tick an agent with full rights, that member can read and change everything on the server. A member who talks with an agent may be able to read its AI sign-in.")
                     : l.t("Kies voor leden een afgeschermde agent. Bij volledige rechten staat de server alleen een expliciet veilig verklaard AI-programma toe, zonder lokale aanmelding of beheerdersrechten. Gebruik daar nooit een programma dat zelf bestanden kan lezen of opdrachten kan uitvoeren.",
                           "Choose an isolated agent. With full rights, the server only accepts a provider explicitly marked safe for members, without local sign-in or elevated privileges. Never mark a program safe if it can access files or run commands."))
            }
            .onAppear {
                name = member.name
                role = member.role
                active = member.active
                allowedAgents = Set(member.allowed_agents)
                fullAgents = Set(member.full_agents ?? [])
                limits = member.limits ?? [:]
            }
        }
    }
}

// MARK: - 9. Roles & Permissions

struct RolesSettingsView: View {
    @EnvironmentObject private var store: AppStore
    @State private var editing: Role?
    @State private var creating: Bool = false
    @State private var confirmDelete: Role?
    private var l: L10n { store.l10n }

    var body: some View {
        List {
            Section {
                Text(l.t("Per agent geldt het hoogste recht uit alle rollen.", "The highest permission across roles wins per agent."))
                    .font(.caption).foregroundStyle(SmidviPalette.soft)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Rollen", "Roles")) {
                ForEach(store.settings.roles) { role in
                    HStack {
                        Button { editing = role } label: {
                            VStack(alignment: .leading, spacing: 4) {
                                Text(role.builtin && role.name == "Everyone" ? l.t("Iedereen", "Everyone") : role.name).font(.body.weight(.semibold)).foregroundStyle(SmidviPalette.ink)
                                if !role.description.isEmpty {
                                    Text(role.description).font(.caption).foregroundStyle(SmidviPalette.soft)
                                }
                            }
                        }
                        .buttonStyle(.press)
                        Spacer()
                        if !role.builtin {
                            Button(role: .destructive) { confirmDelete = role } label: {
                                Image(systemName: "trash").font(.caption)
                            }
                            .buttonStyle(.press)
                        }
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Machtigingen", "Permissions"))
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button { creating = true } label: { Image(systemName: "plus").foregroundStyle(SmidviPalette.accent) }
            }
        }
        .task { await store.loadSettings() }
        .sheet(isPresented: $creating) { RoleEditorSheet(existing: nil) }
        .sheet(item: $editing) { r in RoleEditorSheet(existing: r) }
        .confirmationDialog(
            l.t("Rol verwijderen?", "Delete this role?"),
            isPresented: Binding(get: { confirmDelete != nil }, set: { if !$0 { confirmDelete = nil } }),
            titleVisibility: .visible
        ) {
            if let r = confirmDelete {
                Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                    Task {
                        if await store.runAction(.deleteRole(id: r.id, confirm: true), successToast: l.t("Verwijderd", "Deleted")) != nil {
                            await store.loadSettings()
                        }
                    }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }
}

private struct RoleEditorSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    let existing: Role?
    @State private var role: Role = Role()
    @State private var accessByAgent: [String: RoleAccess] = [:]
    @State private var saving: Bool = false
    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(l.t("Naam", "Name"), text: $role.name)
                    TextField(l.t("Beschrijving", "Description"), text: $role.description)
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Rechten per agent", "Permissions per agent")) {
                    ForEach(store.agents) { a in
                        Picker(a.name, selection: Binding(
                            get: { accessByAgent[a.id] ?? RoleAccess.none },
                            set: { accessByAgent[a.id] = $0 }
                        )) {
                            Text(l.t("Geen toegang", "No access")).tag(RoleAccess.none)
                            Text(l.t("Kan chatten", "Can chat")).tag(RoleAccess.chat)
                            Text(l.t("Kan beheren", "Can manage")).tag(RoleAccess.manage)
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(existing == nil ? l.t("Rol maken", "Create role") : role.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(l.t("Annuleer", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        saving = true
                        var toSave = role
                        toSave.agents = store.agents.map { AgentAccess(agent: $0.id, access: accessByAgent[$0.id] ?? .none) }
                        Task {
                            defer { saving = false }
                            if await store.runAction(.saveRole(toSave), successToast: l.t("Rol bewaard", "Role saved")) != nil {
                                await store.loadSettings()
                                dismiss()
                            }
                        }
                    }
                    .disabled(saving || role.name.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
            .onAppear {
                role = existing ?? Role()
                for entry in role.agents { accessByAgent[entry.agent] = entry.access }
            }
        }
    }
}

// MARK: - 10. MCP Access

struct McpAccessView: View {
    @EnvironmentObject private var store: AppStore
    @State private var enabled: Bool = false
    @State private var loaded: Bool = false
    @State private var rules: [McpRule] = []
    @State private var editing: McpRule?
    @State private var creating: Bool = false
    private var l: L10n { store.l10n }

    var body: some View {
        List {
            Section {
                Toggle(l.t("MCP-toegang inschakelen", "Enable MCP access"), isOn: $enabled)
                    .tint(SmidviPalette.accentFill)
                    .onChange(of: enabled) { _, val in
                        guard loaded, val != store.settings.mcp_access.enabled else { return }
                        saveMcp(enabled: val, rules: rules)
                    }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("MCP-regels", "MCP rules")) {
                if rules.isEmpty {
                    Text(l.t("Nog geen MCP-regels.", "No MCP rules yet.")).foregroundStyle(SmidviPalette.faint)
                } else {
                    ForEach(rules) { rule in
                        HStack {
                            Button { editing = rule } label: {
                                VStack(alignment: .leading, spacing: 4) {
                                    Text(rule.name).font(.body.weight(.semibold)).foregroundStyle(SmidviPalette.ink)
                                    Text("\(rule.server) · \(rule.access.rawValue)").font(.caption).foregroundStyle(SmidviPalette.soft)
                                }
                            }
                            .buttonStyle(.press)
                            Spacer()
                            Button(role: .destructive) {
                                let updated = rules.filter { $0.id != rule.id }
                                rules = updated
                                saveMcp(enabled: enabled, rules: updated)
                            } label: {
                                Image(systemName: "trash").font(.caption)
                            }
                            .buttonStyle(.press)
                        }
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("MCP-toegang", "MCP access"))
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button { creating = true } label: { Image(systemName: "plus").foregroundStyle(SmidviPalette.accent) }
            }
        }
        .task {
            await store.loadSettings()
            enabled = store.settings.mcp_access.enabled
            rules = store.settings.mcp_access.rules
            loaded = true
        }
        .sheet(isPresented: $creating) {
            McpRuleEditorSheet(existing: nil) { saved in
                var updated = rules
                updated.append(saved)
                rules = updated
                saveMcp(enabled: enabled, rules: updated)
            }
        }
        .sheet(item: $editing) { rule in
            McpRuleEditorSheet(existing: rule) { saved in
                var updated = rules.filter { $0.id != saved.id }
                updated.append(saved)
                rules = updated
                saveMcp(enabled: enabled, rules: updated)
            }
        }
    }

    private func saveMcp(enabled: Bool, rules: [McpRule]) {
        Task {
            let s = McpAccessSettings(enabled: enabled, rules: rules, updated: store.settings.mcp_access.updated)
            _ = await store.runAction(.saveMcpAccess(s), successToast: l.t("MCP bewaard", "MCP saved"))
        }
    }
}

private struct McpRuleEditorSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    let existing: McpRule?
    let onSave: (McpRule) -> Void
    @State private var rule: McpRule = McpRule()
    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(l.t("Naam", "Name"), text: $rule.name)
                    TextField(l.t("Server", "Server"), text: $rule.server).textInputAutocapitalization(.never)
                    Picker(l.t("Toegang", "Access"), selection: $rule.access) {
                        Text(l.t("Geen toegang", "No access")).tag(RoleAccess.none)
                        Text(l.t("Kan chatten", "Can chat")).tag(RoleAccess.chat)
                        Text(l.t("Kan beheren", "Can manage")).tag(RoleAccess.manage)
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Agents met toegang", "Allowed agents")) {
                    ForEach(store.agents) { a in
                        Toggle(a.name, isOn: Binding(
                            get: { rule.agents.contains(a.id) },
                            set: { on in
                                if on { if !rule.agents.contains(a.id) { rule.agents.append(a.id) } }
                                else { rule.agents.removeAll { $0 == a.id } }
                            }
                        ))
                        .tint(SmidviPalette.accentFill)
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(existing == nil ? l.t("MCP-regel toevoegen", "Add MCP rule") : rule.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(l.t("Annuleer", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        var out = rule
                        if out.id.isEmpty { out.id = UUID().uuidString }
                        onSave(out)
                        dismiss()
                    }
                    .disabled(rule.name.trimmingCharacters(in: .whitespaces).isEmpty || rule.server.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
            .onAppear { rule = existing ?? McpRule() }
        }
    }
}

// MARK: - 11. Audit Log

struct AuditLogView: View {
    @EnvironmentObject private var store: AppStore
    @State private var query: String = ""
    @State private var actionFilter: String = ""
    @State private var entries: [AuditEntry] = []
    @State private var knownActions: [String] = []
    @State private var hasMore: Bool = false
    @State private var loading: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        List {
            if !knownActions.isEmpty {
                Section {
                    Picker(l.t("Actie", "Action"), selection: $actionFilter) {
                        Text(l.t("Alle wijzigingen", "All changes")).tag("")
                        ForEach(knownActions, id: \.self) { act in Text(act).tag(act) }
                    }
                    .onChange(of: actionFilter) { _, _ in Task { await load(append: false) } }
                }
                .listRowBackground(SmidviPalette.raised)
            }

            Section {
                if entries.isEmpty && !loading {
                    Text(l.t("Geen auditregels gevonden.", "No audit entries found.")).foregroundStyle(SmidviPalette.faint)
                } else {
                    ForEach(entries) { entry in
                        VStack(alignment: .leading, spacing: 4) {
                            HStack {
                                Text("\(entry.action) · \(entry.target)")
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundStyle(SmidviPalette.ink)
                                Spacer()
                                Text(SmidviFormat.moment(entry.at, locale: l.locale))
                                    .font(.caption2)
                                    .foregroundStyle(SmidviPalette.faint)
                            }
                            Text("\(entry.actor) · \(entry.before) -> \(entry.after)")
                                .font(.caption)
                                .foregroundStyle(SmidviPalette.soft)
                        }
                        .padding(.vertical, 2)
                    }
                }
                if hasMore {
                    Button(l.t("Meer laden", "Load more")) {
                        Task { await load(append: true) }
                    }
                    .foregroundStyle(SmidviPalette.accent)
                    .disabled(loading)
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Auditlog", "Audit log"))
        .searchable(text: $query, prompt: l.t("Zoeken in auditlog", "Search audit log"))
        .onSubmit(of: .search) { Task { await load(append: false) } }
        .task { await load(append: false) }
        .refreshable { await load(append: false) }
    }

    private func load(append: Bool) async {
        loading = true
        defer { loading = false }
        let cursor = append ? entries.last?.at : nil
        if case .audit(let page) = try? await store.askRaw(.audit(query: query, action: actionFilter, before: cursor, limit: 50)) {
            if append { entries.append(contentsOf: page.entries) }
            else { entries = page.entries }
            hasMore = page.more
            for e in page.entries where !knownActions.contains(e.action) {
                knownActions.append(e.action)
            }
            knownActions.sort()
        }
    }
}

// MARK: - 12. Storage & Cleanup

struct StorageSettingsView: View {
    @EnvironmentObject private var store: AppStore

    @State private var s: StorageSettings = StorageSettings()
    @State private var preview: StorageCleanupPreview?
    @State private var confirmApply: Bool = false
    @State private var busy: Bool = false

    private var l: L10n { store.l10n }
    private var view: StorageView { store.settings.storage }

    /// The same names as storage() in web/static/settings/admin.js.
    private static func storageTitle(_ id: String, _ l: L10n) -> String? {
        switch id {
        case "trash": return l.t("Prullenbak", "Deleted agents")
        case "chat_history": return l.t("Chatgeschiedenis", "Chat history")
        case "chat_files": return l.t("Chatbestanden", "Chat files")
        case "agent_workspaces": return l.t("Agentwerkruimten", "Agent workspaces")
        case "runtimes": return l.t("Aanbieders", "Provider runtimes")
        case "app_data": return l.t("Appgegevens", "App data")
        default: return nil
        }
    }

    var body: some View {
        Form {
            Section(store.serverDisplayName) {
                HStack {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(SmidviFormat.bytes(view.total_bytes)).font(.title3.weight(.bold))
                        let freeText = view.disk_free_bytes > 0
                            ? "\(SmidviFormat.bytes(view.disk_free_bytes)) \(l.t("vrij", "free"))"
                            : l.t("Vrije ruimte onbekend", "Free space unknown")
                        Text(freeText).font(.caption).foregroundStyle(SmidviPalette.soft)
                    }
                    Spacer()
                    Button(l.t("Opnieuw meten", "Measure again")) {
                        Task { _ = await store.runAction(.remeasureStorage, successToast: l.t("Gemeten", "Measured")) }
                    }
                    .foregroundStyle(SmidviPalette.accent)
                }

                ForEach(view.categories) { cat in
                    VStack(alignment: .leading, spacing: 4) {
                        HStack {
                            Text(Self.storageTitle(cat.id, l) ?? cat.name)
                            Spacer()
                            Text(SmidviFormat.bytes(cat.bytes)).font(.caption).foregroundStyle(SmidviPalette.soft)
                        }
                        ProgressView(value: Double(cat.bytes), total: Double(max(view.total_bytes, cat.bytes, 1)))
                            .tint(SmidviPalette.accentFill)
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Opruimbeleid", "Retention policy")) {
                Stepper(l.t("Ouder dan {0} uur", "Older than {0} hours", "\(s.cleanup_after_hours)"),
                        value: $s.cleanup_after_hours, in: 1...8760)
                Toggle(l.t("Automatisch opruimen", "Automatic cleanup"), isOn: $s.auto_cleanup).tint(SmidviPalette.accentFill)
                Button(l.t("Beleid bewaren", "Save policy")) {
                    Task { _ = await store.runAction(.saveStorageSettings(s), successToast: l.t("Bewaard", "Saved")) }
                }
                .foregroundStyle(SmidviPalette.accent)

                Button(l.t("Opruimvoorstel bekijken", "Preview cleanup")) {
                    busy = true
                    Task {
                        defer { busy = false }
                        if case .storagePreview(let p) = await store.runAction(.previewStorageCleanup) {
                            preview = p
                        }
                    }
                }
                .foregroundStyle(SmidviPalette.accent)
                .disabled(busy)

                if let p = preview {
                    VStack(alignment: .leading, spacing: 8) {
                        Text("\(l.t("Mogelijk vrij:", "Potential savings:")) \(SmidviFormat.bytes(p.planned_bytes))")
                            .font(.subheadline.weight(.semibold))
                        if !p.note.isEmpty { Text(p.note).font(.caption).foregroundStyle(SmidviPalette.soft) }
                        if p.candidates.isEmpty {
                            Text(l.t("Geen kandidaten om op te ruimen.", "Nothing eligible for cleanup.")).font(.caption).foregroundStyle(SmidviPalette.faint)
                        } else {
                            ForEach(p.candidates.prefix(20)) { c in
                                LabeledContent(c.name, value: SmidviFormat.bytes(c.bytes))
                                    .font(.caption)
                            }
                            Button(role: .destructive) {
                                confirmApply = true
                            } label: {
                                Text(l.t("Selectie definitief wissen ({0} items)", "Delete listed items ({0})", "\(p.candidates.count)"))
                                    .fontWeight(.semibold)
                            }
                        }
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)

            if !view.agents.isEmpty {
                Section(l.t("Agents", "Agents")) {
                    ForEach(view.agents) { a in
                        LabeledContent(a.name, value: "\(SmidviFormat.bytes(a.bytes)) · \(a.files) \(l.t("bestanden", "files")) · \(a.chats)\(l.t(" chats", " chats"))")
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Opslag", "Storage"))
        .task {
            await store.loadSettings()
            s = store.settings.storage.settings
        }
        .confirmationDialog(
            l.t("Definitief wissen? Ook vermelde agentmappen in de prullenbak gaan verloren.", "Delete permanently? Listed agent folders in trash will also be lost."),
            isPresented: $confirmApply,
            titleVisibility: .visible
        ) {
            if let p = preview {
                Button(l.t("Definitief wissen", "Delete permanently"), role: .destructive) {
                    Task {
                        if case .storageCleanup(let res) = await store.runAction(.applyStorageCleanup(preview_id: p.id, confirm: true)) {
                            preview = nil
                            await store.loadSettings()
                            store.showToast("\(SmidviFormat.bytes(res.freed_bytes)) \(l.t("vrijgemaakt", "freed")) · \(res.removed) \(l.t("gewist", "deleted"))")
                        }
                    }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }
}

// MARK: - 13. Google Apps

struct GoogleAppsView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.openURL) private var openURL
    @State private var enabled: Bool = false
    @State private var loaded: Bool = false
    private var l: L10n { store.l10n }

    var body: some View {
        Form {
            Section("Google") {
                Text(l.t("Opent je eigen Google-sessie in Safari. Agents krijgen geen toegang.",
                         "Opens your own Google session in Safari. Agents receive no access."))
                    .font(.caption).foregroundStyle(SmidviPalette.faint)
                Toggle(l.t("Google-apps tonen", "Show Google apps"), isOn: $enabled)
                    .tint(SmidviPalette.accentFill)
                    .onChange(of: enabled) { _, val in
                        guard loaded, val != store.settings.google_apps.enabled else { return }
                        Task {
                            _ = await store.runAction(.saveGoogleApps(GoogleAppsSettings(enabled: val, updated: store.settings.google_apps.updated)), successToast: l.t("Bewaard", "Saved"))
                        }
                    }
            }
            .listRowBackground(SmidviPalette.raised)

            if enabled {
                Section(l.t("Openen in browser", "Open in browser")) {
                    Button("Gmail") { if let u = URL(string: "https://mail.google.com/") { openURL(u) } }.foregroundStyle(SmidviPalette.accent)
                    Button("Google Calendar") { if let u = URL(string: "https://calendar.google.com/") { openURL(u) } }.foregroundStyle(SmidviPalette.accent)
                    Button("Google Drive") { if let u = URL(string: "https://drive.google.com/") { openURL(u) } }.foregroundStyle(SmidviPalette.accent)
                }
                .listRowBackground(SmidviPalette.raised)
            }
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Google-apps", "Google apps"))
        .task {
            await store.loadSettings()
            enabled = store.settings.google_apps.enabled
            loaded = true
        }
    }
}

// MARK: - 14. Updates

struct UpdatesSettingsView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.openURL) private var openURL
    @State private var checkOnStart: Bool = false
    @State private var loaded: Bool = false
    @State private var checking: Bool = false
    private var l: L10n { store.l10n }
    private var u: UpdateView { store.settings.updates }
    private var appVersion: String {
        (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String) ?? ""
    }

    /// The server gives English text; the same facts in the language of the app.
    private func updateNote(_ u: UpdateView) -> String {
        if !u.check_error.isEmpty {
            return l.t("Laatste controle mislukt: {0}. Er is niets gedownload of geïnstalleerd.", "Last check failed: {0}. Nothing was downloaded or installed.", "\(u.check_error)")
        }
        if !u.latest_version.isEmpty && u.update_available {
            return l.t("Versie {0} is beschikbaar. Werk de server bij op de host met \"smidvi update\".", "Version {0} is available. Update the server on its host with \"smidvi update\".", "\(u.latest_version)")
        }
        if !u.latest_version.isEmpty {
            return l.t("Smidvi {0} is de nieuwste bekende versie. Er is niets gedownload of geïnstalleerd.", "Smidvi {0} is the latest known version. Nothing was downloaded or installed.", "\(u.latest_version)")
        }
        return l.t("Werk de server bij op de host met \"smidvi update\".",
                   "Update the server on its host with \"smidvi update\".")
    }

    var body: some View {
        Form {
            Section(store.serverDisplayName) {
                let current = u.current_version.isEmpty ? store.serverVersion : u.current_version
                if u.check_error.isEmpty && u.update_available && !u.latest_version.isEmpty {
                    VStack(alignment: .leading, spacing: 8) {
                        Text(l.t("Serverversie", "Server version")).font(.subheadline)
                        ViewThatFits(in: .horizontal) {
                            HStack(spacing: 12) {
                                Text(current).fixedSize()
                                Image(systemName: "arrow.right").font(.body).accessibilityHidden(true)
                                Text(u.latest_version).bold().fixedSize()
                            }
                            VStack(alignment: .leading, spacing: 4) {
                                Text(current)
                                Text("→ " + u.latest_version).bold()
                            }
                        }
                        .font(.title2.monospacedDigit())
                        .textSelection(.enabled)
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel(current + ", " + l.t("Nieuwe versie", "New version") + " " + u.latest_version)
                        Text(verbatim: "smidvi update").font(.body.monospaced()).textSelection(.enabled)
                    }
                } else {
                    LabeledContent(l.t("Serverversie", "Server version"), value: current)
                    if u.check_error.isEmpty && !u.latest_version.isEmpty {
                        LabeledContent(l.t("Laatste versie", "Latest version"), value: u.latest_version)
                    }
                }
                if !appVersion.isEmpty {
                    LabeledContent(l.t("App-versie", "App version"), value: appVersion)
                }
                if let checked = u.checked_at {
                    LabeledContent(l.t("Laatst gecontroleerd", "Last checked"), value: SmidviFormat.moment(checked, locale: l.locale))
                }
                if !u.check_error.isEmpty {
                    Text(u.check_error).font(.caption).foregroundStyle(SmidviPalette.bad)
                }
                if !u.detail.isEmpty && u.check_error.isEmpty {
                    Text(updateNote(u)).font(.caption).foregroundStyle(SmidviPalette.faint)
                }
                Button {
                    checking = true
                    Task {
                        defer { checking = false }
                        _ = await store.runAction(.checkUpdates, successToast: l.t("Versie gecontroleerd", "Version checked"))
                    }
                } label: {
                    HStack {
                        Text(l.t("Versie controleren", "Check version")).foregroundStyle(SmidviPalette.accent)
                        Spacer()
                        if checking { ProgressView().controlSize(.small) }
                    }
                }
                .disabled(checking)

                if u.check_error.isEmpty, let url = SmidviHelpers.isSafeHTTPS(u.release_url) {
                    Button(l.t("Release-informatie openen", "Open release notes")) { openURL(url) }
                        .foregroundStyle(SmidviPalette.accent)
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Voorkeur", "Preference")) {
                Toggle(l.t("Bij opstarten controleren", "Check at startup"), isOn: $checkOnStart)
                    .tint(SmidviPalette.accentFill)
                    .onChange(of: checkOnStart) { _, val in
                        guard loaded, val != store.settings.updates.settings.check_on_start else { return }
                        Task {
                            _ = await store.runAction(.saveUpdateSettings(UpdateSettings(check_on_start: val, updated: u.settings.updated)), successToast: l.t("Bewaard", "Saved"))
                        }
                    }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Updates", "Updates"))
        .task {
            await store.loadSettings()
            checkOnStart = store.settings.updates.settings.check_on_start
            loaded = true
        }
    }
}

// MARK: - 15. External Desktop

struct ExternalDesktopView: View {
    @EnvironmentObject private var store: AppStore
    @State private var access: ExternalDesktop = .nobody
    @State private var loaded: Bool = false
    private var l: L10n { store.l10n }

    var body: some View {
        Form {
            Section(l.t("Scherm delen", "Share screen")) {
                Text(l.t("Bepaalt of de eigenaar in de web- of desktopapp een venster mag delen in chats. Geen bediening op afstand.",
                         "Controls whether the owner may share a window in chats from the web or desktop app. No remote control."))
                    .font(.caption).foregroundStyle(SmidviPalette.soft)
                Picker(l.t("Toegang", "Access"), selection: $access) {
                    Text(l.t("Uit", "Off")).tag(ExternalDesktop.nobody)
                    Text(l.t("Alleen eigenaar (met toestemming)", "Owner only (with consent)")).tag(ExternalDesktop.admins)
                    if access == .all {
                        Text(l.t("Alle leden (oud)", "All members (legacy)")).tag(ExternalDesktop.all)
                    }
                }
                .onChange(of: access) { _, val in
                    guard loaded, val != store.settings.external_desktop.access else { return }
                    Task {
                        _ = await store.runAction(.saveExternalDesktop(ExternalDesktopSettings(access: val, updated: store.settings.external_desktop.updated)), successToast: l.t("Bewaard", "Saved"))
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Extern bureaublad", "Remote desktop"))
        .task {
            await store.loadSettings()
            access = store.settings.external_desktop.access
            loaded = true
        }
    }
}

// MARK: - 16. Import & Transfer

struct ImportTransferView: View {
    @EnvironmentObject private var store: AppStore
    @State private var showJsonImporter: Bool = false
    @State private var exportURL: URL?
    @State private var pendingImport: PersonalSettings?

    private var l: L10n { store.l10n }

    private struct PrefsBundle: Codable {
        let format: String
        let values: PersonalSettings
    }

    var body: some View {
        Form {
            Section(l.t("Voorkeuren overdragen", "Transfer preferences")) {
                Text(l.t("Exporteert weergave en chatbediening zonder bestanden, accounts, gesprekken of kluis.",
                         "Exports appearance and chat controls without files, accounts, chats or vault."))
                    .font(.caption).foregroundStyle(SmidviPalette.soft)
                if let exportURL {
                    ShareLink(item: exportURL) {
                        Label(l.t("Voorkeuren exporteren (JSON)", "Export preferences (JSON)"), systemImage: "square.and.arrow.up")
                            .foregroundStyle(SmidviPalette.accent)
                    }
                }
                Button {
                    showJsonImporter = true
                } label: {
                    Label(l.t("Voorkeuren importeren (JSON)", "Import preferences (JSON)"), systemImage: "square.and.arrow.down")
                        .foregroundStyle(SmidviPalette.accent)
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Kluis CSV-import", "Vault CSV import")) {
                NavigationLink(l.t("Open Kluis om CSV te importeren", "Open Vault to import CSV")) {
                    VaultView()
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Importeren & overdracht", "Import & transfer"))
        .task {
            await store.loadSettings()
            prepareExportFile()
        }
        .fileImporter(isPresented: $showJsonImporter, allowedContentTypes: [.json]) { result in
            guard case .success(let url) = result else { return }
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            guard let data = try? Data(contentsOf: url), data.count <= 16384,
                  let decoded = try? JSONDecoder().decode(PrefsBundle.self, from: data),
                  decoded.format == "smidvi.preferences.1" else {
                store.showToast(l.t("Ongeldig voorkeurenbestand.", "Invalid preferences file."), isError: true)
                return
            }
            pendingImport = decoded.values
        }
        .confirmationDialog(
            l.t("Voorkeuren vervangen door het gekozen bestand?", "Replace preferences with the selected file?"),
            isPresented: Binding(get: { pendingImport != nil }, set: { if !$0 { pendingImport = nil } }),
            titleVisibility: .visible
        ) {
            if let imported = pendingImport {
                Button(l.t("Vervangen", "Replace")) {
                    Task {
                        _ = await store.runAction(.savePreferences(imported), successToast: l.t("Voorkeuren geïmporteerd", "Preferences imported"))
                    }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }

    private func prepareExportFile() {
        let bundle = PrefsBundle(format: "smidvi.preferences.1", values: store.settings.preferences)
        let enc = JSONEncoder()
        enc.outputFormatting = [.prettyPrinted, .sortedKeys]
        if let data = try? enc.encode(bundle) {
            let url = FileManager.default.temporaryDirectory.appendingPathComponent("smidvi-preferences.json")
            try? data.write(to: url)
            exportURL = url
        }
    }
}

// MARK: - 17. Experimental Features

struct ExperimentalSettingsView: View {
    @EnvironmentObject private var store: AppStore
    @State private var flags: [FeatureFlag] = []
    @State private var saving: Bool = false
    private var l: L10n { store.l10n }

    var body: some View {
        Form {
            Section(l.t("Experimentele functies", "Experimental features")) {
                Text(l.t("Beschikbaarheid hangt af van de server.", "Availability depends on the server."))
                    .font(.caption).foregroundStyle(SmidviPalette.faint)
                if flags.isEmpty {
                    Text(l.t("Geen experimentele opties op deze server.", "No experimental flags on this server."))
                        .foregroundStyle(SmidviPalette.faint)
                } else {
                    ForEach($flags) { $flag in
                        Toggle(isOn: $flag.enabled) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(title(for: flag))
                                if !flag.description.isEmpty {
                                    Text(flag.description).font(.caption).foregroundStyle(SmidviPalette.faint)
                                }
                            }
                        }
                        .tint(SmidviPalette.accentFill)
                    }
                    Button(l.t("Bewaar", "Save")) {
                        saving = true
                        Task {
                            defer { saving = false }
                            let exp = ExperimentalSettings(flags: flags, updated: store.settings.experimental.updated)
                            _ = await store.runAction(.saveExperimental(exp), successToast: l.t("Bewaard", "Saved"))
                        }
                    }
                    .fontWeight(.semibold)
                    .foregroundStyle(SmidviPalette.accent)
                    .disabled(saving)
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Experimenteel", "Experimental"))
        .task {
            await store.loadSettings()
            flags = store.settings.experimental.flags
        }
    }

    private func title(for flag: FeatureFlag) -> String {
        switch flag.id {
        case "live_speech": return l.t("Live spraak", "Live speech")
        case "browser_automation": return l.t("Browserbediening", "Browser automation")
        case "proactive_sources": return l.t("Proactieve bronnen", "Proactive sources")
        default: return flag.description.isEmpty ? flag.id : flag.description
        }
    }
}
