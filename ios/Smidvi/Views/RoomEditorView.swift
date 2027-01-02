// Create, edit and delete a Channel (Room) with ordered agent membership.

import SwiftUI

struct RoomEditorView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    let existing: Chat?
    let onSaved: (Chat) -> Void
    var onDeleted: (() -> Void)? = nil

    @State private var title: String = ""
    @State private var memberIds: [String] = []
    @State private var saving: Bool = false
    @State private var confirmDelete: Bool = false

    private var l: L10n { store.l10n }
    private var isNew: Bool { existing == nil }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Text(l.t(
                        "Een kanaal is een groepsgesprek met meerdere agents. Gebruik @naam om iemand aan te spreken; zonder naam antwoordt de eerste geselecteerde agent.",
                        "A channel is a group conversation with several agents. Use @name to address someone; without a name the first selected agent answers."
                    ))
                    .font(.footnote)
                    .foregroundStyle(SmidviPalette.soft)
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Naam", "Name")) {
                    TextField(l.t("Bijvoorbeeld: Planning", "For example: Planning"), text: $title)
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Wie doen er mee?", "Who takes part?")) {
                    if store.agents.isEmpty {
                        Text(l.t("Maak eerst een agent aan.", "Create an agent first."))
                            .foregroundStyle(SmidviPalette.faint)
                    } else {
                        ForEach(store.agents) { agent in
                            let index = memberIds.firstIndex(of: agent.id)
                            Button {
                                if let idx = index {
                                    memberIds.remove(at: idx)
                                } else {
                                    memberIds.append(agent.id)
                                }
                            } label: {
                                HStack(spacing: 12) {
                                    AgentFaceView(agent: agent, size: 32)
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(agent.name)
                                            .foregroundStyle(SmidviPalette.ink)
                                        Text(index == 0
                                             ? l.t("Antwoordt als je niemand noemt", "Answers when you name nobody")
                                             : agent.role)
                                            .font(.caption)
                                            .foregroundStyle(index == 0 ? SmidviPalette.accent : SmidviPalette.faint)
                                            .lineLimit(1)
                                    }
                                    Spacer()
                                    if let idx = index {
                                        Text("#\(idx + 1)")
                                            .font(.caption.weight(.bold))
                                            .foregroundStyle(SmidviPalette.accent)
                                        Image(systemName: "checkmark.circle.fill")
                                            .foregroundStyle(SmidviPalette.accent)
                                    }
                                }
                            }
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                if let existing {
                    Section {
                        Button(role: .destructive) {
                            confirmDelete = true
                        } label: {
                            HStack {
                                Spacer()
                                Text(l.t("Verwijder kanaal", "Delete channel"))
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
                                if await store.deleteChat(existing.id) {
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
            .navigationTitle(isNew ? l.t("Nieuw kanaal", "New channel") : l.t("Kanaal aanpassen", "Edit channel"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Annuleer", "Cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(isNew ? l.t("Maak kanaal", "Make channel") : l.t("Bewaar", "Save")) {
                        saving = true
                        Task {
                            defer { saving = false }
                            var chat = existing ?? Chat(kind: .room)
                            chat.title = title.trimmingCharacters(in: .whitespacesAndNewlines)
                            chat.members = memberIds
                            if let saved = await store.saveChat(chat) {
                                onSaved(saved)
                            }
                        }
                    }
                    .disabled(saving || title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || memberIds.isEmpty)
                }
            }
            .onAppear {
                if let existing {
                    title = existing.title
                    memberIds = existing.members
                }
            }
        }
    }
}
