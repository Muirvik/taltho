// Dynamic brain settings picker (model, thought_level/effort, mode, toggles) calling Ask::Brain.

import SwiftUI

struct BrainOptionsSection: View {
    @EnvironmentObject private var store: AppStore

    let brainId: String
    var accountId: String? = nil
    @Binding var options: BrainOptions
    var isNewAgent: Bool = false

    @State private var settings: [BrainSetting] = []
    @State private var loading: Bool = false
    @State private var problem: String = ""
    @State private var probeTask: Task<Void, Never>?

    private var l: L10n { store.l10n }

    var body: some View {
        Group {
            if brainId.isEmpty {
                Text(l.t("Kies eerst een AI hierboven.", "Choose an AI above first."))
                    .font(.footnote)
                    .foregroundStyle(SmidviPalette.faint)
            } else {
                ForEach(settings) { setting in
                    settingControl(for: setting)
                }
                if loading {
                    HStack(spacing: 8) {
                        ProgressView().controlSize(.small)
                        Text(l.t("Keuzes ophalen...", "Getting the choices..."))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.faint)
                    }
                }
                if !loading && !problem.isEmpty {
                    Text(ServerWords.plain(problem, l))
                        .font(.caption)
                        .foregroundStyle(SmidviPalette.bad)
                }
            }
        }
        .onAppear {
            seedFromCachedBrain()
            triggerProbe()
        }
        .onChange(of: brainId) { _, _ in
            seedFromCachedBrain()
            triggerProbe()
        }
        .onChange(of: accountId) { _, _ in
            triggerProbe()
        }
        .onChange(of: options) { _, _ in
            triggerProbe()
        }
    }

    private func seedFromCachedBrain() {
        if let cached = store.brain(for: brainId) {
            settings = cached.settings
            problem = cached.problem
        } else {
            settings = []
            problem = ""
        }
    }

    private func triggerProbe() {
        probeTask?.cancel()
        guard !brainId.isEmpty else { return }
        let currentBrain = brainId
        let currentAccount = accountId
        let currentOptions = options
        probeTask = Task {
            loading = true
            defer { loading = false }
            if let probed = await store.probeBrain(id: currentBrain, options: currentOptions, account: currentAccount) {
                guard !Task.isCancelled else { return }
                settings = probed.settings
                problem = probed.problem
                if isNewAgent {
                    applyServerDefaultsIfUnset(probed.settings)
                }
            }
        }
    }

    private func applyServerDefaultsIfUnset(_ list: [BrainSetting]) {
        let p = store.settings.providers
        guard p.default_provider.isEmpty || p.default_provider == brainId else { return }
        var updated = options
        var changed = false
        for (cat, val) in [("model", p.default_model), ("thought_level", p.default_effort)] {
            if !val.isEmpty,
               let s = list.first(where: { $0.category == cat }),
               updated[s.id] == nil,
               s.choices.contains(where: { $0.value == val }) {
                updated[s.id] = .string(val)
                changed = true
            }
        }
        if changed {
            options = updated
        }
    }

    private func localizedName(for setting: BrainSetting) -> String {
        switch setting.category {
        case "model": return "Model"
        case "thought_level": return l.t("Denkniveau", "Effort")
        case "mode": return l.t("Modus", "Mode")
        default:
            if setting.name.lowercased() == "workflow mode" {
                return l.t("Werkwijze", "Workflow mode")
            }
            return setting.name
        }
    }

    @ViewBuilder
    private func settingControl(for setting: BrainSetting) -> some View {
        let currentValue = options[setting.id] ?? setting.value
        let label = localizedName(for: setting)

        if setting.choices.isEmpty {
            Toggle(isOn: Binding(
                get: { currentValue.boolValue ?? false },
                set: { newVal in options[setting.id] = .bool(newVal) }
            )) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(label)
                    if !setting.description.isEmpty {
                        Text(setting.description)
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.faint)
                    }
                }
            }
            .tint(SmidviPalette.accentFill)
        } else {
            let currentStr = currentValue.stringValue ?? ""
            let known = setting.choices.contains { $0.value == currentStr }
            Picker(label, selection: Binding(
                get: { currentStr },
                set: { newVal in options[setting.id] = .string(newVal) }
            )) {
                if !known && !currentStr.isEmpty {
                    Text(currentStr).tag(currentStr)
                }
                ForEach(setting.choices) { choice in
                    Text(choice.group.isEmpty ? choice.name : "\(choice.name) (\(choice.group))")
                        .tag(choice.value)
                }
            }
        }
    }
}

struct ChatModelSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    let chat: Chat
    let agent: Agent

    @State private var options: BrainOptions = [:]
    @State private var saving: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            Form {
                Section(l.t("Voor dit gesprek", "For this conversation")) {
                    if agent.brain.isEmpty {
                        Text(l.t("Deze agent heeft nog geen AI gekozen. Open Agent aanpassen om een AI te kiezen.",
                                 "This agent has no AI chosen yet. Open Edit agent to choose an AI."))
                            .foregroundStyle(SmidviPalette.bad)
                    } else {
                        BrainOptionsSection(brainId: agent.brain, accountId: agent.account, options: $options)
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                if !chat.options.isEmpty {
                    Section {
                        Button(l.t("Zelfde als de agent", "Same as the agent")) {
                            Task {
                                var updated = chat
                                updated.options = [:]
                                _ = await store.saveChat(updated)
                                dismiss()
                            }
                        }
                        .foregroundStyle(SmidviPalette.accent)
                    }
                    .listRowBackground(SmidviPalette.raised)
                }
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(l.t("Model en inspanning", "Model and effort"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Sluiten", "Close")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        saving = true
                        Task {
                            defer { saving = false }
                            var updated = chat
                            updated.options = options
                            if await store.saveChat(updated) != nil {
                                dismiss()
                            }
                        }
                    }
                    .disabled(saving || agent.brain.isEmpty)
                }
            }
            .onAppear {
                var merged = agent.options
                for (k, v) in chat.options { merged[k] = v }
                options = merged
            }
        }
    }
}
