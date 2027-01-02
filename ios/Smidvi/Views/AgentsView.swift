// Full Agents list and complete Agent Editor (create, edit, colors, AI+Account, Brain options, sudo/trust/network,
// Shielded Own Computer controls, assigned skills and delete).

import SwiftUI

struct AgentsView: View {
    @EnvironmentObject private var store: AppStore
    let onOpenChat: (Chat) -> Void

    @State private var showCreate: Bool = false
    @State private var editingAgent: Agent?

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            ZStack {
                SmidviPalette.bg.ignoresSafeArea()
                if store.agents.isEmpty {
                    VStack(spacing: 16) {
                        Image(systemName: "sparkles")
                            .font(.system(size: 38))
                            .foregroundStyle(SmidviPalette.faint)
                        Text(l.t("Nog geen agents", "No agents yet"))
                            .font(.headline)
                            .foregroundStyle(SmidviPalette.ink)
                        Text(l.t("Maak een agent aan met een naam, rol en gekoppelde AI.",
                                 "Create an agent with a name, role and connected AI."))
                            .font(.subheadline)
                            .foregroundStyle(SmidviPalette.soft)
                            .multilineTextAlignment(.center)
                        Button {
                            showCreate = true
                        } label: {
                            Text(l.t("Nieuwe agent", "New agent"))
                                .font(.subheadline.weight(.semibold))
                                .padding(.horizontal, 16)
                                .padding(.vertical, 12)
                                .background(SmidviPalette.main)
                                .foregroundStyle(SmidviPalette.onMain)
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }
                    }
                    .padding(24)
                } else {
                    List {
                        ForEach(store.agents) { agent in
                            HStack(spacing: 12) {
                                Button {
                                    if let direct = store.delegationChat(for: agent) {
                                        onOpenChat(direct)
                                    } else {
                                        editingAgent = agent
                                    }
                                } label: {
                                    HStack(spacing: 12) {
                                        AgentFaceView(agent: agent, size: 40, busy: store.isAgentWorking(agent.id))
                                        VStack(alignment: .leading, spacing: 4) {
                                            Text(agent.name)
                                                .font(.body.weight(.semibold))
                                                .foregroundStyle(SmidviPalette.ink)
                                            if let parent = agent.parent {
                                                Label(l.t("Subagent van ", "Subagent of ") + (store.agent(for: parent)?.name ?? parent),
                                                      systemImage: "arrow.turn.down.right")
                                                    .font(.caption)
                                                    .foregroundStyle(SmidviPalette.accent)
                                            }
                                            if !agent.fallbacks.isEmpty {
                                                Text(l.t("Reservemodellen", "Backup models") + " · \(agent.fallbacks.count)")
                                                    .font(.caption)
                                                    .foregroundStyle(SmidviPalette.soft)
                                            }
                                            if !agent.role.isEmpty {
                                                Text(agent.role)
                                                    .font(.caption)
                                                    .foregroundStyle(SmidviPalette.soft)
                                                    .lineLimit(2)
                                            }
                                            HStack(spacing: 8) {
                                                if !agent.brain.isEmpty {
                                                    Text(store.brain(for: agent.brain)?.name ?? agent.brain)
                                                        .font(.caption2.weight(.medium))
                                                        .padding(.horizontal, 8)
                                                        .padding(.vertical, 2)
                                                        .background(SmidviPalette.surface2)
                                                        .foregroundStyle(SmidviPalette.faint)
                                                        .clipShape(Capsule())
                                                }
                                                if agent.trust == .allow {
                                                    Text(l.t("Zonder vragen", "Auto-allow"))
                                                        .font(.caption2)
                                                        .foregroundStyle(SmidviPalette.warn)
                                                }
                                            }
                                        }
                                        Spacer()
                                    }
                                }
                                .buttonStyle(.press)

                                Button {
                                    editingAgent = agent
                                } label: {
                                    Image(systemName: "slider.horizontal.3")
                                        .foregroundStyle(SmidviPalette.accent)
                                        .padding(8)
                                }
                                .buttonStyle(.press)
                                .accessibilityLabel(l.t("Agent aanpassen", "Edit agent"))
                            }
                            .padding(.vertical, 4)
                            .listRowBackground(SmidviPalette.raised)
                        }
                    }
                    .scrollContentBackground(.hidden)
                    .refreshable {
                        await store.refreshStart()
                        await store.loadAccounts()
                    }
                }
            }
            .navigationTitle(l.t("Agents", "Agents"))
            .modifier(SheetClose())
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        showCreate = true
                    } label: {
                        Image(systemName: "plus")
                            .foregroundStyle(SmidviPalette.accent)
                    }
                    .accessibilityLabel(l.t("Nieuwe agent", "New agent"))
                }
            }
            .sheet(isPresented: $showCreate) {
                NavigationStack {
                    AgentEditorView(existing: nil) { agent in
                        showCreate = false
                        if let direct = store.delegationChat(for: agent) {
                            onOpenChat(direct)
                        }
                    }
                }
            }
            .sheet(item: $editingAgent) { agent in
                NavigationStack {
                    AgentEditorView(existing: agent, onSaved: { _ in
                        editingAgent = nil
                    }, onDeleted: {
                        editingAgent = nil
                    })
                }
            }
            .onChange(of: store.preferredAccountForNewAgent) { _, val in
                if !val.isEmpty { showCreate = true }
            }
        }
    }
}

struct AgentEditorView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    let existing: Agent?
    let onSaved: (Agent) -> Void
    var onDeleted: (() -> Void)? = nil

    @State private var agent: Agent = Agent()
    @State private var selectedAIChoice: String = ""
    @State private var saving: Bool = false
    @State private var initialized = false
    @State private var saveProblem: String?
    @State private var confirmDelete: Bool = false
    @State private var computer: ComputerStatus?
    @State private var boxBusy: Bool = false
    @State private var confirmClearBox: Bool = false

    private var l: L10n { store.l10n }
    private var isNew: Bool { existing == nil }

    private var aiChoices: [AIChoice] {
        SmidviHelpers.aiChoices(
            brains: store.brains,
            accounts: store.accounts,
            fullRights: store.serverRights == .full,
            current: selectedAIChoice,
            l: l
        )
    }

    private var isUnlinked: Bool {
        aiChoices.first(where: { $0.value == selectedAIChoice })?.unlinked ?? false
    }

    private func sample(_ figure: Figure, _ worn: Worn) -> Agent {
        var copy = agent
        copy.figure = figure
        copy.worn = worn
        copy.glow = false
        return copy
    }

    /// One line of faces to choose from.
    private func choices<Choice: Hashable>(
        _ title: String, _ all: [Choice], current: Choice,
        name: @escaping (Choice) -> (String, String), face: @escaping (Choice) -> Agent, choose: @escaping (Choice) -> Void
    ) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 8) {
                Text(title)
                Text(l.t(name(current).0, name(current).1))
                    .font(.subheadline)
                    .foregroundStyle(SmidviPalette.faint)
            }
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 56), spacing: 8)], spacing: 8) {
                ForEach(all, id: \.self) { choice in
                    let active = current == choice
                    Button {
                        withAnimation(.spring(duration: 0.35, bounce: 0.4)) { choose(choice) }
                    } label: {
                        AgentFaceView(agent: face(choice), size: 38, still: true)
                            .frame(maxWidth: .infinity, minHeight: 60)
                            .background(active ? SmidviPalette.accent.opacity(0.14) : SmidviPalette.bg)
                            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: 10, style: .continuous)
                                    .strokeBorder(active ? SmidviPalette.accent : .clear, lineWidth: 2)
                            )
                    }
                    .buttonStyle(.press)
                    .accessibilityLabel(l.t(name(choice).0, name(choice).1))
                    .accessibilityAddTraits(active ? .isSelected : [])
                }
            }
        }
        .padding(.vertical, 8)
    }

    private var agentSkills: [SkillInfo] {
        guard let existing else { return [] }
        return store.skills.filter { $0.on && ($0.all_agents || $0.agents.contains(existing.id)) }
    }

    var body: some View {
        Form {
            Section(l.t("Uiterlijk", "Appearance")) {
                AgentFaceView(agent: agent, size: 120)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 32)

                choices(l.t("Figuur", "Figure"), Figure.allCases, current: agent.figure,
                        name: { $0.names }, face: { sample($0, agent.worn) }, choose: { agent.figure = $0 })

                VStack(alignment: .leading, spacing: 8) {
                    Text(l.t("Kleur", "Colour"))
                    LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 5), spacing: 8) {
                        ForEach(SmidviPalette.agentColors) { choice in
                            let active = (agent.color.isEmpty ? SmidviPalette.defaultAgentHex(for: agent.id) : agent.color) == choice.hex
                            Button {
                                agent.color = choice.hex
                            } label: {
                                Circle()
                                    .fill(FaceTint(hex: choice.hex).fill)
                                    .frame(width: 36, height: 36)
                                    .overlay(
                                        Circle()
                                            .stroke(SmidviPalette.accent, lineWidth: active ? 2 : 0)
                                            .padding(-4)
                                    )
                                    .frame(maxWidth: .infinity, minHeight: 44)
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(.press)
                            .accessibilityLabel(l.t(choice.nl, choice.en))
                            .accessibilityAddTraits(active ? .isSelected : [])
                        }
                    }
                }
                .padding(.vertical, 4)

                choices(l.t("Accessoire", "Accessory"), Worn.allCases, current: agent.worn,
                        name: { $0.names }, face: { sample(agent.figure, $0) }, choose: { agent.worn = $0 })

                Toggle(isOn: $agent.glow) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(l.t("Gloed", "Glow"))
                        Text(l.t("Een zacht licht in de eigen kleur. Feller als de agent werkt.",
                                 "A soft light in its own colour. Brighter while the agent works."))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.faint)
                    }
                }
                .tint(SmidviPalette.accentFill)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Identiteit", "Identity")) {
                TextField(l.t("Naam", "Name"), text: $agent.name)
                TextField(l.t("Waarvoor (bijv. helpt met boekhouding)", "What for (e.g. helps with the books)"), text: $agent.role)
                VStack(alignment: .leading, spacing: 8) {
                    Text(l.t("Instructies", "Instructions"))
                        .font(.caption)
                        .foregroundStyle(SmidviPalette.faint)
                    TextEditor(text: $agent.instructions)
                        .frame(minHeight: 110)
                }
            }
            .listRowBackground(SmidviPalette.raised)

            CharacterSection(persona: $agent.persona)

            ParentAgentSection(agent: $agent)

            Section(l.t("AI", "AI")) {
                Picker(l.t("AI", "AI"), selection: $selectedAIChoice) {
                    if agent.brain.isEmpty {
                        Text(l.t("Kies een AI", "Choose an AI")).tag("")
                    }
                    ForEach(aiChoices) { choice in
                        Text(choice.label).tag(choice.value)
                    }
                }
                .onChange(of: selectedAIChoice) { _, newValue in
                    let decoded = AIChoice.decode(newValue)
                    if agent.brain != decoded.brain {
                        agent.options = [:]
                    }
                    agent.brain = decoded.brain
                    agent.account = decoded.account
                    agent.local_login = decoded.localLogin
                }

                if isUnlinked {
                    Text(l.t("Deze AI moet je eerst koppelen onder Menu > AI-accounts.",
                             "Connect this AI first under Menu > AI accounts."))
                        .font(.caption)
                        .foregroundStyle(SmidviPalette.warn)
                }

                BrainOptionsSection(brainId: agent.brain, accountId: agent.account, options: $agent.options, isNewAgent: isNew)
            }
            .listRowBackground(SmidviPalette.raised)

            BackupModelsSection(agent: $agent)

            Section(l.t("Rechten en gedrag", "Permissions and behaviour")) {
                if store.serverRights == .full && store.serverPerAgent {
                    Toggle(isOn: $agent.full) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(l.t("Volledige rechten", "Full rights"))
                            Text(l.t("Uit geeft de agent een eigen werkruimte. Aan geeft toegang tot bestanden en programma’s op de server.",
                                     "Off gives the agent a separate workspace. On grants access to files and programs on the server."))
                                .font(.caption)
                                .foregroundStyle(SmidviPalette.faint)
                        }
                    }
                    .tint(SmidviPalette.accentFill)
                }

                if store.serverRights == .full && (!store.serverPerAgent || agent.full) {
                    Picker(l.t("Sudo op deze computer", "Sudo on this computer"), selection: $agent.sudo_mode) {
                        Text(l.t("Nooit", "Never")).tag(SudoMode.never)
                        Text(l.t("Elke keer vragen", "Ask every time")).tag(SudoMode.ask)
                        Text(l.t("Altijd toestaan", "Always allow")).tag(SudoMode.always)
                    }
                    Text(l.t("De agent ziet je wachtwoord nooit. Bij vragen toont Smidvi de precieze opdracht.",
                             "The agent never sees your password. When asking, Smidvi shows the exact command."))
                        .font(.caption)
                        .foregroundStyle(SmidviPalette.faint)
                }

                Toggle(isOn: Binding(
                    get: { agent.trust == .allow },
                    set: { agent.trust = $0 ? .allow : .ask }
                )) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(l.t("Mag alles zonder te vragen", "May do everything without asking"))
                        Text(l.t("Uit: je krijgt een vraag voordat de agent iets uitvoert dat toestemming nodig heeft.",
                                 "Off: you get a question before the agent does something that needs permission."))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.faint)
                    }
                }
                .tint(SmidviPalette.accentFill)

                if store.serverWorkspaceLimits {
                    Toggle(isOn: Binding(get: { !(agent.limits?.no_files ?? false) }, set: { on in var v = agent.limits ?? AgentLimits(); v.no_files = !on; agent.limits = v })) {
                        VStack(alignment: .leading, spacing: 3) {
                            Text(l.t("Bijlagen", "Attachments"))
                            Text(l.t("Foto’s, video’s, GIF’s en bestanden delen in de chat. Eerdere bestanden blijven bewaard.", "Share photos, videos, GIFs and files in chat. Existing files are kept.")).font(.caption).foregroundStyle(SmidviPalette.faint)
                        }
                    }.tint(SmidviPalette.accentFill)
                }
                if store.serverRights == .shielded || (store.serverPerAgent && !agent.full) {
                    if store.serverWorkspaceLimits {
                        Toggle(isOn: Binding(get: { !(agent.limits?.offline ?? false) }, set: { on in var v = agent.limits ?? AgentLimits(); v.offline = !on; agent.limits = v; if !on { agent.network = false } })) {
                            VStack(alignment: .leading, spacing: 3) {
                                Text(l.t("Internet", "Internet"))
                                Text(l.t("Geeft de werkruimte internet. Zonder internet werken sommige AI-diensten niet.", "Connect the workspace to the internet. Some AI services need this to work.")).font(.caption).foregroundStyle(SmidviPalette.faint)
                            }
                        }.tint(SmidviPalette.accentFill)
                    }
                    Toggle(isOn: $agent.network) {
                        VStack(alignment: .leading, spacing: 3) {
                            Text(l.t("Thuisnetwerk", "Local network"))
                            Text(l.t("Geeft ook toegang tot apparaten op je netwerk. Laat dit normaal uit.", "Also allow access to devices on your network. Usually best left off.")).font(.caption).foregroundStyle(SmidviPalette.faint)
                        }
                    }.disabled(agent.limits?.offline == true).tint(SmidviPalette.accentFill)
                }
            }
            .listRowBackground(SmidviPalette.raised)

            if store.serverRights == .shielded && !isNew {
                Section(l.t("Eigen computer (afgeschermd)", "Own computer (shielded)")) {
                    if let c = computer {
                        if !c.problem.isEmpty {
                            Text(ServerWords.plain(c.problem, l))
                                .font(.footnote)
                                .foregroundStyle(SmidviPalette.bad)
                        } else {
                            LabeledContent(l.t("Status", "Status"), value: !c.exists
                                           ? l.t("Nog niet aangemaakt", "Not created yet")
                                           : (c.running ? l.t("Staat aan", "Running") : l.t("Staat uit", "Stopped")))
                            let usedText = c.limit_bytes > 0
                                ? "\(SmidviFormat.bytes(c.used_bytes)) / \(SmidviFormat.bytes(c.limit_bytes))"
                                : SmidviFormat.bytes(c.used_bytes)
                            LabeledContent(l.t("Ruimte", "Space"), value: usedText)
                        }
                    } else {
                        Text(l.t("Status ophalen...", "Getting status..."))
                            .font(.footnote)
                            .foregroundStyle(SmidviPalette.faint)
                    }

                    HStack {
                        Button(l.t("Opnieuw starten", "Restart")) {
                            Task {
                                boxBusy = true
                                computer = await store.restartBox(agentId: agent.id)
                                boxBusy = false
                            }
                        }
                        .disabled(boxBusy)

                        Spacer()

                        Button(l.t("Ververs", "Refresh")) {
                            Task {
                                boxBusy = true
                                computer = await store.loadComputer(agentId: agent.id)
                                boxBusy = false
                            }
                        }
                        .disabled(boxBusy)
                    }

                    Button(role: .destructive) {
                        confirmClearBox = true
                    } label: {
                        Text(l.t("Computer leegmaken", "Empty computer"))
                    }
                    .disabled(boxBusy)
                    .confirmationDialog(
                        l.t("Alle bestanden van deze computer gaan weg. Zeker?", "All files of this computer are gone. Sure?"),
                        isPresented: $confirmClearBox,
                        titleVisibility: .visible
                    ) {
                        Button(l.t("Leegmaken", "Empty"), role: .destructive) {
                            Task {
                                boxBusy = true
                                computer = await store.clearBox(agentId: agent.id)
                                boxBusy = false
                            }
                        }
                        Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }

            if !isNew {
                Section(l.t("Skills", "Skills")) {
                    if agentSkills.isEmpty {
                        Text(l.t("Nog geen skills voor deze agent.", "No skills for this agent yet."))
                            .font(.footnote)
                            .foregroundStyle(SmidviPalette.faint)
                    } else {
                        ForEach(agentSkills) { s in
                            VStack(alignment: .leading, spacing: 2) {
                                Text(s.name).font(.subheadline.weight(.medium))
                                Text(s.description).font(.caption).foregroundStyle(SmidviPalette.faint)
                            }
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                Section {
                    Button(role: .destructive) {
                        confirmDelete = true
                    } label: {
                        HStack {
                            Spacer()
                            Text(l.t("Verwijder agent", "Delete agent"))
                            Spacer()
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)
                .confirmationDialog(
                    l.t("Ook alle berichten. Zeker?", "All messages too. Sure?"),
                    isPresented: $confirmDelete,
                    titleVisibility: .visible
                ) {
                    Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                        Task {
                            if await store.deleteAgent(agent.id) {
                                onDeleted?()
                                dismiss()
                            }
                        }
                    }
                    Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .disabled(!initialized || saving)
        .navigationTitle(isNew ? l.t("Nieuwe agent", "New agent") : l.t("Agent aanpassen", "Edit agent"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) {
                Button(l.t("Annuleer", "Cancel")) { dismiss() }
            }
            ToolbarItem(placement: .confirmationAction) {
                Button(isNew ? l.t("Maak agent", "Make agent") : l.t("Bewaar", "Save")) {
                    saving = true
                    Task {
                        defer { saving = false }
                        var toSave = agent.forSaving(existing: existing)
                        toSave.name = toSave.name.trimmingCharacters(in: .whitespacesAndNewlines)
                        toSave.role = toSave.role.trimmingCharacters(in: .whitespacesAndNewlines)
                        if toSave.color.isEmpty {
                            toSave.color = SmidviPalette.defaultAgentHex(for: toSave.id.isEmpty ? UUID().uuidString : toSave.id)
                        }
                        if let saved = await store.saveAgent(toSave) {
                            onSaved(saved)
                        } else {
                            saveProblem = store.toastMessage ?? l.t("Bewaren mislukt.", "Could not save.")
                        }
                    }
                }
                .disabled(!initialized || saving || !agent.validRouting(in: store.agents) || agent.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || agent.brain.isEmpty || agent.persona.voice.utf8.count > Persona.voiceMost)
            }
        }
        .alert(l.t("Agent", "Agent"), isPresented: Binding(
            get: { saveProblem != nil }, set: { if !$0 { saveProblem = nil } }
        )) {
            Button("OK") { saveProblem = nil }
        } message: { Text(saveProblem ?? "") }
        .task {
            guard !initialized else { return }
            await store.loadAccounts()
            guard !Task.isCancelled else { return }
            initialized = true
            if let existing {
                agent = existing
                selectedAIChoice = AIChoice.of(existing)
                if store.serverRights == .shielded {
                    computer = await store.loadComputer(agentId: existing.id)
                }
            } else {
                var initial = Agent(color: SmidviPalette.agentColors.first?.hex ?? "#e08a3c")
                let wanted = store.preferredAccountForNewAgent
                store.preferredAccountForNewAgent = ""
                if !wanted.isEmpty,
                   let acc = store.accounts.first(where: { $0.id == wanted && $0.status == .connected }),
                   let b = store.brains.first(where: { AIService.ofBrain($0.id) == acc.service }) {
                    initial.brain = b.id
                    initial.account = acc.id
                } else if let acc = store.accounts.first(where: { $0.status == .connected }),
                          let b = store.brains.first(where: { AIService.ofBrain($0.id) == acc.service }) {
                    initial.brain = b.id
                    initial.account = acc.id
                } else if let firstBrain = store.brains.first {
                    initial.brain = firstBrain.id
                }
                agent = initial
                selectedAIChoice = AIChoice.of(initial)
            }
        }
    }
}

extension Agent {
    func forSaving(existing: Agent?) -> Agent {
        var copy = self
        // Only the server assigns IDs. A nonempty ID requests an update.
        copy.id = existing?.id ?? ""
        return copy
    }

    var primaryModel: AgentModel {
        AgentModel(brain: brain, options: options, account: account, local_login: local_login)
    }

    func parentChoices(in agents: [Agent]) -> [Agent] {
        if !id.isEmpty && agents.contains(where: { $0.parent == id }) { return [] }
        return agents.filter { !$0.id.isEmpty && $0.id != id && $0.parent == nil }
    }

    func validRouting(in agents: [Agent]) -> Bool {
        if let parent, !parentChoices(in: agents).contains(where: { $0.id == parent }) { return false }
        return fallbacks.count <= 8 && fallbacks.enumerated().allSatisfy { i, model in
            !model.brain.isEmpty && model != primaryModel && !fallbacks.prefix(i).contains(model)
        }
    }
}

/// Who the agent is: a character to start from, its own voice, and how it deals with you.
private struct CharacterSection: View {
    @EnvironmentObject private var store: AppStore
    @Binding var persona: Persona
    /// Text of your own is never lost by looking at another character.
    @State private var before: Persona?
    private var l: L10n { store.l10n }

    private func pick(_ next: Persona) {
        if persona.isOwn { before = persona }
        persona = next
    }

    private func card(_ name: String, _ says: String, on: Bool, _ next: Persona) -> some View {
        Button { pick(next) } label: {
            VStack(alignment: .leading, spacing: 4) {
                Text(name).font(.subheadline.weight(.semibold)).foregroundStyle(SmidviPalette.ink)
                Text(says).font(.caption).foregroundStyle(SmidviPalette.faint).multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .padding(12)
            .frame(width: 190, alignment: .topLeading)
            .frame(maxHeight: .infinity)
            .background(on ? SmidviPalette.accent.opacity(0.14) : .clear, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(on ? SmidviPalette.accent : SmidviPalette.edge, lineWidth: on ? 2 : 1))
            .contentShape(Rectangle())
        }
        .buttonStyle(.press)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    var body: some View {
        Section {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: 8) {
                    card(l.t("Neutraal", "Neutral"), l.t("Geen eigen karakter, zoals het altijd was.", "No character of its own, as it always was."),
                         on: persona == Persona(), Persona())
                    ForEach(PersonaStarter.all) { s in
                        card(l.t(s.nl, s.en), l.t(s.saysNl, s.saysEn), on: persona.starter?.id == s.id, s.persona(l.lang))
                    }
                }
                .padding(2)
            }
            .padding(.vertical, 8)
            if let own = before {
                Button(l.t("Mijn eigen tekst terugzetten", "Bring back my own text")) {
                    before = nil
                    persona = own
                }
                .foregroundStyle(SmidviPalette.accent)
            }
            VStack(alignment: .leading, spacing: 8) {
                Text(l.t("Stem en karakter", "Voice and character"))
                    .font(.caption)
                    .foregroundStyle(SmidviPalette.faint)
                TextEditor(text: $persona.voice)
                    .frame(minHeight: 120)
                    .scrollContentBackground(.hidden)
                if persona.voice.utf8.count > Persona.voiceMost {
                    Text(l.t("Deze tekst is te lang.", "This text is too long.")).font(.caption).foregroundStyle(SmidviPalette.bad)
                }
            }
            Picker(l.t("Humor", "Humour"), selection: $persona.humor) {
                Text(l.t("Geen", "None")).tag(Humor.none)
                Text(l.t("Af en toe", "Now and then")).tag(Humor.some)
                Text(l.t("Vaak", "Often")).tag(Humor.lots)
            }
            toggle(l.t("Spreekt tegen", "Speaks up"),
                   l.t("Zegt het als die het oneens is, met een reden en een ander voorstel. Jij beslist.",
                       "Says so when it disagrees, with a reason and another proposal. You decide."), $persona.candid)
            toggle(l.t("Groeit met je mee", "Grows with you"),
                   l.t("Onthoudt zelf besluiten, correcties en blijvende voorkeuren. Je ziet en wist ze onder Geheugen.",
                       "Remembers decisions, corrections and lasting preferences by itself. See and erase them under Memory."), $persona.grow)
        } header: {
            Text(l.t("Karakter", "Character"))
        } footer: {
            Text(l.t("Rechten en veiligheid veranderen er niet door. Bij verlies van gegevens, storingen of zorgen blijven grappen weg.",
                     "It does not change permissions or safety. Jokes stay out when data is lost, something is down or you are worried."))
        }
        .listRowBackground(SmidviPalette.raised)
    }

    private func toggle(_ name: String, _ text: String, _ on: Binding<Bool>) -> some View {
        Toggle(isOn: on) {
            VStack(alignment: .leading, spacing: 2) {
                Text(name)
                Text(text).font(.caption).foregroundStyle(SmidviPalette.faint)
            }
        }
        .tint(SmidviPalette.accentFill)
    }
}

private struct ParentAgentSection: View {
    @EnvironmentObject private var store: AppStore
    @Binding var agent: Agent
    private var l: L10n { store.l10n }

    var body: some View {
        let choices = agent.parentChoices(in: store.agents)
        let children = store.agents.filter { $0.parent == agent.id }
        Section(l.t("Delegatie", "Delegation")) {
            if !children.isEmpty {
                ForEach(children) { child in
                    Label(child.name, systemImage: "arrow.turn.down.right")
                }
                Text(l.t("Koppel deze subagents eerst los om van deze agent een subagent te maken.",
                         "Unlink these subagents before making this agent a subagent."))
                    .font(.footnote).foregroundStyle(SmidviPalette.soft)
            } else {
                Picker(l.t("Hoofdagent", "Parent agent"), selection: $agent.parent) {
                    Text(l.t("Geen, zelfstandig", "None, independent")).tag(String?.none)
                    if let id = agent.parent, !choices.contains(where: { $0.id == id }) {
                        Text(l.t("Niet beschikbaar", "Unavailable")).tag(Optional(id))
                    }
                    ForEach(choices) { a in Text(a.name).tag(Optional(a.id)) }
                }
                Text(l.t("Kies wie deze subagent taken mag geven. Kies hieronder een eigen model en controleer de rechten.",
                         "Select who can give this subagent tasks. Choose its own model below and check its permissions."))
                    .font(.footnote).foregroundStyle(SmidviPalette.soft)
            }
        }
        .listRowBackground(SmidviPalette.raised)
    }
}

private struct BackupDraft: Identifiable {
    let id = UUID()
    let index: Int?
    let model: AgentModel
}

private struct BackupModelsSection: View {
    @EnvironmentObject private var store: AppStore
    @Binding var agent: Agent
    @State private var draft: BackupDraft?
    private var l: L10n { store.l10n }

    private func title(_ model: AgentModel) -> String {
        let brain = store.brain(for: model.brain)
        let key = brain?.settings.first { $0.category == "model" }?.id ?? "model"
        let name = model.options[key]?.stringValue ?? l.t("Standaardmodel", "Default model")
        return (brain?.name ?? model.brain) + " · " + name
    }

    var body: some View {
        Section {
            ForEach(Array(agent.fallbacks.enumerated()), id: \.offset) { i, model in
                HStack {
                    Button {
                        draft = BackupDraft(index: i, model: model)
                    } label: {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("\(i + 1). " + title(model))
                            if let id = model.account {
                                Text(id == AIChoice.poolToken ? l.t("Pool van accounts", "Pool of accounts") : store.accounts.first { $0.id == id }?.name ?? l.t("Onbekend account", "Unknown account"))
                                    .font(.caption).foregroundStyle(SmidviPalette.soft)
                            } else if model.local_login {
                                Text(l.t("Lokale login", "Local login")).font(.caption)
                            }
                        }
                    }
                    .buttonStyle(.borderless)
                    Spacer()
                    Menu {
                        Button(l.t("Omhoog", "Move up"), systemImage: "arrow.up") {
                            agent.fallbacks.swapAt(i, i - 1)
                        }.disabled(i == 0)
                        Button(l.t("Omlaag", "Move down"), systemImage: "arrow.down") {
                            agent.fallbacks.swapAt(i, i + 1)
                        }.disabled(i + 1 >= agent.fallbacks.count)
                        Button(l.t("Verwijderen", "Remove"), systemImage: "trash", role: .destructive) {
                            agent.fallbacks.remove(at: i)
                        }
                    } label: {
                        Image(systemName: "ellipsis.circle").padding(8)
                    }
                    .accessibilityLabel(l.t("Volgorde of verwijderen", "Reorder or remove"))
                }
            }
            if agent.fallbacks.count < 8 {
                Button {
                    draft = BackupDraft(index: nil, model: AgentModel(brain: ""))
                } label: {
                    Label(l.t("Reservemodel toevoegen", "Add backup model"), systemImage: "plus.circle")
                }
            }
            if !agent.validRouting(in: store.agents) {
                Text(l.t("Controleer de hoofdagent en verwijder dubbele modelkeuzes.",
                         "Check the parent agent and remove duplicate model choices."))
                    .foregroundStyle(SmidviPalette.bad).font(.footnote)
            }
        } header: {
            Text(l.t("Reservemodellen", "Backup models"))
        } footer: {
            Text(l.t("Bij uitval probeert Smidvi de lijst van boven naar beneden. Een andere aanbieder kan de gespreksinhoud ontvangen en eigen tarieven rekenen.",
                     "On failure, Smidvi tries the list from top to bottom. Other providers may receive conversation data and charge their own rates."))
        }
        .listRowBackground(SmidviPalette.raised)
        .sheet(item: $draft) { item in
            BackupModelEditor(model: item.model, excluded: [agent.primaryModel] + agent.fallbacks.enumerated().compactMap {
                $0.offset == item.index ? nil : $0.element
            }) { edited in
                if let i = item.index { agent.fallbacks[i] = edited }
                else { agent.fallbacks.append(edited) }
                draft = nil
            }
        }
    }
}

private struct BackupModelEditor: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    @State var model: AgentModel
    let excluded: [AgentModel]
    let apply: (AgentModel) -> Void
    private var l: L10n { store.l10n }

    private var selection: String {
        if model.brain.isEmpty { return "" }
        return AIChoice.encode(brain: model.brain, account: model.account ?? (model.local_login ? AIChoice.localToken : ""))
    }

    var body: some View {
        let choices = SmidviHelpers.aiChoices(brains: store.brains, accounts: store.accounts,
            fullRights: store.serverRights == .full, current: selection, l: l)
        let available = choices.contains { $0.value == selection && !$0.unlinked }
        NavigationStack {
            Form {
                Picker(l.t("AI", "AI"), selection: Binding(get: { selection }, set: { value in
                    let next = AIChoice.decode(value)
                    if model.brain != next.brain { model.options = [:] }
                    model.brain = next.brain
                    model.account = next.account
                    model.local_login = next.localLogin
                })) {
                    Text(l.t("Kies een AI", "Choose an AI")).tag("")
                    ForEach(choices) { choice in
                        Text(choice.label).tag(choice.value).disabled(choice.unlinked)
                    }
                }
                if available {
                    BrainOptionsSection(brainId: model.brain, accountId: model.account, options: $model.options)
                } else {
                    Text(l.t("Koppel zo nodig een account via Menu > AI-accounts.",
                             "Connect an account under Menu > AI accounts if needed."))
                        .font(.footnote)
                }
                if excluded.contains(model) && available {
                    Text(l.t("Deze keuze staat al in de lijst of is het hoofdmodel.",
                             "This choice is already listed or is the primary model."))
                        .foregroundStyle(SmidviPalette.warn).font(.footnote)
                }
            }
            .navigationTitle(l.t("Reservemodel", "Backup model"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Annuleer", "Cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Gereed", "Done")) { apply(model) }
                        .disabled(!available || excluded.contains(model))
                }
            }
        }
    }
}
