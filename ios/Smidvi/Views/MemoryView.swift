// Memory management: view, search, filter by agent, create, edit, delete and schedule agent memory review.

import SwiftUI

struct MemoryView: View {
    @EnvironmentObject private var store: AppStore

    @State private var memories: [MemoryItem] = []
    @State private var loading: Bool = true
    @State private var search: String = ""
    @State private var agentFilter: String = ""
    @State private var editingMemory: MemoryItem?
    @State private var creatingNew: Bool = false
    @State private var confirmDelete: MemoryItem?
    @State private var reviewStatusByAgent: [String: String] = [:]

    private var l: L10n { store.l10n }

    private var filtered: [MemoryItem] {
        let q = search.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return memories.filter { m in
            if !agentFilter.isEmpty {
                if agentFilter == "__all__" && m.agent != nil { return false }
                if agentFilter != "__all__" && m.agent != agentFilter { return false }
            }
            if !q.isEmpty {
                let agentName = m.agent.flatMap { store.agent(for: $0)?.name.lowercased() } ?? ""
                return m.text.lowercased().contains(q) || agentName.contains(q)
            }
            return true
        }
    }

    var body: some View {
        List {
            Section {
                Text(l.t("Wat je agents onthouden tussen gesprekken. Ze schrijven er zelf in, en jij kunt alles aanpassen.",
                         "What your agents remember between conversations. They write in it themselves, and you can change everything."))
                    .font(.footnote)
                    .foregroundStyle(SmidviPalette.soft)

                Picker(l.t("Filter op agent", "Filter by agent"), selection: $agentFilter) {
                    Text(l.t("Alles", "Everything")).tag("")
                    Text(l.t("Gedeeld (alle agents)", "Shared (all agents)")).tag("__all__")
                    ForEach(store.agents) { a in
                        Text(a.name).tag(a.id)
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)

            if loading {
                ProgressView().listRowBackground(SmidviPalette.raised)
            } else if filtered.isEmpty {
                Text(l.t("Nog niets onthouden.", "Nothing remembered yet."))
                    .foregroundStyle(SmidviPalette.faint)
                    .listRowBackground(SmidviPalette.raised)
            } else {
                Section(l.t("Herinneringen ({0})", "Memories ({0})", "\(filtered.count)")) {
                    ForEach(filtered) { item in
                        let ownerText = item.agent.flatMap { store.agent(for: $0)?.name } ?? l.t("Alle agents", "All agents")
                        VStack(alignment: .leading, spacing: 8) {
                            Text(item.text)
                                .font(.subheadline)
                                .foregroundStyle(SmidviPalette.ink)
                            HStack {
                                Text("\(ownerText) · \(SmidviFormat.relativeTime(item.at, locale: l.locale))")
                                    .font(.caption)
                                    .foregroundStyle(SmidviPalette.faint)
                                Spacer()
                                Button {
                                    editingMemory = item
                                } label: {
                                    Image(systemName: "pencil")
                                        .foregroundStyle(SmidviPalette.accent)
                                }
                                .buttonStyle(.press)
                                Button(role: .destructive) {
                                    confirmDelete = item
                                } label: {
                                    Image(systemName: "trash")
                                }
                                .buttonStyle(.press)
                                .padding(.leading, 8)
                            }
                        }
                        .padding(.vertical, 4)
                        .listRowBackground(SmidviPalette.raised)
                    }
                }
            }

            if !store.agents.isEmpty {
                Section(l.t("Geheugencontrole plannen", "Schedule memory review")) {
                    ForEach(store.agents) { agent in
                        VStack(alignment: .leading, spacing: 4) {
                            HStack {
                                Text(agent.name).font(.subheadline.weight(.medium))
                                Spacer()
                                Button(l.t("Controle plannen", "Schedule review")) {
                                    Task {
                                        if case .memoryReview(let r) = await store.runAction(.reviewMemories(agent: agent.id)) {
                                            let noteText = r.due
                                                ? l.t("Controle bij de volgende beurt", "Review on next turn")
                                                : r.note
                                            reviewStatusByAgent[agent.id] = "\(r.memories) \(l.t("herinneringen", "memories")) · \(r.turns) \(l.t("beurten", "turns")) · \(noteText)"
                                        }
                                    }
                                }
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(SmidviPalette.accent)
                            }
                            if let st = reviewStatusByAgent[agent.id] {
                                Text(st)
                                    .font(.caption2)
                                    .foregroundStyle(SmidviPalette.soft)
                            }
                        }
                        .listRowBackground(SmidviPalette.raised)
                    }
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Geheugen", "Memory"))
        .searchable(text: $search, prompt: l.t("Zoek in herinneringen", "Search memories"))
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button {
                    creatingNew = true
                } label: {
                    Image(systemName: "plus")
                        .foregroundStyle(SmidviPalette.accent)
                }
            }
        }
        .task { await reload() }
        .refreshable { await reload() }
        .sheet(isPresented: $creatingNew) {
            MemoryEditorSheet(existing: nil) { await reload() }
        }
        .sheet(item: $editingMemory) { item in
            MemoryEditorSheet(existing: item) { await reload() }
        }
        .confirmationDialog(
            l.t("Deze herinnering vergeten?", "Forget this memory?"),
            isPresented: Binding(get: { confirmDelete != nil }, set: { if !$0 { confirmDelete = nil } }),
            titleVisibility: .visible
        ) {
            if let item = confirmDelete {
                Button(l.t("Vergeet", "Forget"), role: .destructive) {
                    Task {
                        if await store.runAction(.deleteMemory(id: item.id), successToast: l.t("Verwijderd", "Deleted")) != nil {
                            await reload()
                        }
                    }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }

    private func reload() async {
        loading = true
        memories = await store.loadMemories()
        loading = false
    }
}

private struct MemoryEditorSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    let existing: MemoryItem?
    let onSaved: () async -> Void

    @State private var text: String = ""
    @State private var agentId: String = ""
    @State private var saving: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            Form {
                Section(l.t("Wat onthouden?", "Remember what?")) {
                    TextEditor(text: $text)
                        .frame(minHeight: 120)
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Voor wie", "For whom")) {
                    Picker(l.t("Agent", "Agent"), selection: $agentId) {
                        Text(l.t("Alle agents", "All agents")).tag("")
                        ForEach(store.agents) { a in
                            Text(a.name).tag(a.id)
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(existing == nil ? l.t("Herinnering toevoegen", "Add memory") : l.t("Herinnering aanpassen", "Edit memory"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Annuleer", "Cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        saving = true
                        Task {
                            defer { saving = false }
                            var item = existing ?? MemoryItem()
                            item.text = text.trimmingCharacters(in: .whitespacesAndNewlines)
                            item.agent = agentId.isEmpty ? nil : agentId
                            if await store.runAction(.saveMemory(item), successToast: l.t("Bewaard", "Saved")) != nil {
                                await onSaved()
                                dismiss()
                            }
                        }
                    }
                    .disabled(saving || text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
            .onAppear {
                if let existing {
                    text = existing.text
                    agentId = existing.agent ?? ""
                }
            }
        }
    }
}
