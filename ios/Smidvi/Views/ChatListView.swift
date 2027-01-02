// The list, matching web/src/side.rs: big faces at the top, agents, channels, threads, archive, and search at the bottom.

import SwiftUI

struct ChatListView: View {
    @EnvironmentObject private var store: AppStore
    @Binding var path: [String]
    /// The list stands beside the open chat.
    var beside = false
    let onMenu: () -> Void
    let onUsage: () -> Void

    @State private var filterText: String = ""
    @State private var unreadOnly: Bool = false
    @State private var showArchive: Bool = false
    @State private var showNewRoom: Bool = false
    @State private var showNewAgent: Bool = false
    @State private var showGlobalSearch: Bool = false
    @State private var confirmDeleteChat: Chat?
    @State private var editing: Agent?
    @FocusState private var searching: Bool

    private var l: L10n { store.l10n }

    private func list(_ kind: ChatKind, archived: Bool = false) -> [Chat] {
        store.sortedChats(kind: kind, archived: archived, filter: filterText).filter {
            !unreadOnly || $0.unread > 0 || !store.questions(for: $0.id).isEmpty
        }
    }

    var body: some View {
        let direct = list(.direct)
        let rooms = list(.room)
        let threads = list(.thread)
        let archived = unreadOnly ? [] : list(.thread, archived: true)
        // With only a few agents the rows say more than big faces do.
        let pinned = direct.count > 4 && filterText.isEmpty && !unreadOnly ? Array(direct.prefix(4)) : []

        List {
            Group {
                if store.connection == .reconnecting {
                    HStack(spacing: 8) {
                        ProgressView()
                        Text(l.t("Opnieuw verbinden...", "Reconnecting..."))
                            .font(.footnote)
                            .foregroundStyle(SmidviPalette.warn)
                    }
                }

                if !store.isMember && store.agents.isEmpty {
                    FirstStepsCard(onNewAgent: { showNewAgent = true })
                }

                if store.isMember && direct.isEmpty && filterText.isEmpty && !unreadOnly {
                    VStack(alignment: .leading, spacing: 12) {
                        Text(l.t("De eigenaar moet je eerst een agent toewijzen.",
                                 "The owner needs to grant you access to an agent."))
                            .font(.subheadline)
                            .foregroundStyle(SmidviPalette.soft)
                        Button(l.t("Toegang vernieuwen", "Refresh access")) {
                            Task { await store.refreshStart() }
                        }
                        .foregroundStyle(SmidviPalette.accent)
                    }
                    .padding(.vertical, 8)
                }

                if !pinned.isEmpty {
                    HStack(alignment: .top, spacing: 4) {
                        ForEach(pinned) { chat in PinnedFace(chat: chat) { path = [chat.id] } }
                    }
                    .padding(.horizontal, 4)
                    .padding(.vertical, 8)
                }

                if unreadOnly && direct.isEmpty && rooms.isEmpty && threads.isEmpty {
                    Text(l.t("Je bent helemaal bij.", "You are all caught up."))
                        .font(.subheadline)
                        .foregroundStyle(SmidviPalette.faint)
                        .padding(8)
                }

                let rest = Array(direct.dropFirst(pinned.count))
                if !rest.isEmpty {
                    title(l.t("Agents", "Agents"))
                    ForEach(rest) { row($0) }
                }
                if !rooms.isEmpty {
                    title(l.t("Kanalen", "Channels"))
                    ForEach(rooms) { row($0) }
                }
                let helpers = helpers
                if !helpers.isEmpty {
                    title("Sub-agents")
                    ForEach(helpers) { a in
                        Button { editing = a } label: { helper(a).padding(8).contentShape(Rectangle()) }.buttonStyle(.press)
                    }
                }
                if !threads.isEmpty {
                    title(l.t("Threads", "Threads"))
                    ForEach(threads) { chat in row(chat).swipeActions(edge: .trailing) { threadActions(chat) } }
                }
                if !archived.isEmpty {
                    Button {
                        withAnimation { showArchive.toggle() }
                    } label: {
                        HStack(spacing: 8) {
                            Text(l.t("Archief", "Archive"))
                            Text("\(archived.count)").foregroundStyle(SmidviPalette.faint)
                            Image(systemName: "chevron.down")
                                .font(.caption2.weight(.semibold))
                                .rotationEffect(.degrees(showArchive ? 0 : -90))
                            Spacer()
                        }
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(SmidviPalette.soft)
                        .padding(.horizontal, 8)
                        .padding(.top, 12)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.press)
                    if showArchive {
                        ForEach(archived) { chat in row(chat).swipeActions(edge: .trailing) { threadActions(chat) } }
                    }
                }
                if !filterText.isEmpty && !store.isMember {
                    Button {
                        showGlobalSearch = true
                    } label: {
                        Label(l.t("Zoek in alle berichten", "Search all messages"), systemImage: "text.magnifyingglass")
                            .font(.subheadline.weight(.medium))
                            .foregroundStyle(SmidviPalette.accent)
                            .padding(8)
                    }
                }
            }
            .listRowBackground(Color.clear)
            .listRowSeparator(.hidden)
            .listRowInsets(EdgeInsets(top: 1, leading: 8, bottom: 1, trailing: 8))
        }
        .listStyle(.plain)
        .environment(\.defaultMinListRowHeight, 1)
        .scrollContentBackground(.hidden)
        .scrollDismissesKeyboard(.immediately)
        .refreshable { await store.refreshStart() }
        .background(SmidviPalette.bg.ignoresSafeArea())
        .safeAreaInset(edge: .top, spacing: 0) { head }
        .safeAreaInset(edge: .bottom, spacing: 0) { search }
        .sheet(isPresented: $showNewRoom) {
            RoomEditorView(existing: nil) { created in
                showNewRoom = false
                path = [created.id]
            }
        }
        .sheet(isPresented: $showNewAgent) {
            NavigationStack {
                AgentEditorView(existing: nil) { agent in
                    showNewAgent = false
                    if let direct = store.delegationChat(for: agent) { path = [direct.id] }
                }
            }
        }
        .sheet(item: $editing) { a in
            NavigationStack { AgentEditorView(existing: a) { _ in editing = nil } }
        }
        .sheet(isPresented: $showGlobalSearch) {
            GlobalSearchSheet(query: filterText) { chatId, msgId in
                showGlobalSearch = false
                store.jumpToChat(chatId, messageId: msgId)
            }
        }
        .confirmationDialog(
            l.t("Gesprek verwijderen? Alle berichten verdwijnen.", "Delete chat? All messages will be removed."),
            isPresented: Binding(
                get: { confirmDeleteChat != nil },
                set: { if !$0 { confirmDeleteChat = nil } }
            ),
            titleVisibility: .visible
        ) {
            if let chat = confirmDeleteChat {
                Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                    Task { _ = await store.deleteChat(chat.id) }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }

    // MARK: - Pieces

    private var head: some View {
        VStack(spacing: 8) {
            HStack(spacing: 8) {
                Button(action: onMenu) {
                    RoundKey(icon: "line.3.horizontal.decrease")
                        .overlay(alignment: .topTrailing) {
                            if !store.isMember && !store.skillProposals.isEmpty {
                                Circle().fill(SmidviPalette.accentFill).frame(width: 10, height: 10)
                            }
                        }
                }
                .accessibilityLabel(l.t("Menu", "Menu"))
                Text(store.serverDisplayName)
                    .font(.headline)
                    .foregroundStyle(SmidviPalette.ink)
                    .lineLimit(1)
                    .frame(maxWidth: .infinity)
                if store.isMember {
                    Color.clear.frame(width: 44, height: 44)
                } else {
                    RingsKey(open: onUsage)
                    Menu {
                        Button { showNewAgent = true } label: { Label(l.t("Nieuwe agent", "New agent"), systemImage: "face.smiling") }
                        if !store.agents.isEmpty {
                            Button { showNewRoom = true } label: { Label(l.t("Nieuw kanaal", "New channel"), systemImage: "number") }
                        }
                    } label: {
                        RoundKey(icon: "plus")
                    }
                    .accessibilityLabel(l.t("Nieuw", "New"))
                }
            }
            HStack(spacing: 4) {
                tab(l.t("Alles", "All"), unread: false)
                tab(l.t("Ongelezen", "Unread"), unread: true)
                Spacer()
            }
        }
        .padding(.horizontal, 16)
        .padding(.top, 4)
        .padding(.bottom, 8)
        .background(SmidviPalette.bg)
    }

    private func tab(_ name: String, unread: Bool) -> some View {
        let on = unreadOnly == unread
        return Button { withAnimation(.snappy(duration: 0.25)) { unreadOnly = unread } } label: {
            Text(name)
                .font(.subheadline.weight(.medium))
                .foregroundStyle(on ? SmidviPalette.ink : SmidviPalette.faint)
                .padding(.horizontal, 16)
                .frame(minHeight: 36)
                .background(on ? SmidviPalette.surface2 : .clear, in: Capsule())
                .frame(minHeight: 44)
                .contentShape(Rectangle())
        }
        .buttonStyle(.press)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private var search: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass").foregroundStyle(SmidviPalette.faint)
            TextField(l.t("Zoeken", "Search"), text: $filterText)
                .focused($searching)
                .submitLabel(.search)
                .autocorrectionDisabled()
                .foregroundStyle(SmidviPalette.ink)
            if !filterText.isEmpty {
                Button { filterText = ""; searching = false } label: {
                    Image(systemName: "xmark.circle.fill").foregroundStyle(SmidviPalette.faint).frame(width: 32, height: 44)
                }
                .accessibilityLabel(l.t("Wissen", "Clear"))
            }
        }
        .padding(.horizontal, 16)
        .frame(height: 46)
        .background(SmidviPalette.surface2, in: Capsule())
        .overlay(Capsule().stroke(SmidviPalette.line, lineWidth: 1))
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(LinearGradient(colors: [SmidviPalette.bg.opacity(0), SmidviPalette.bg], startPoint: .top, endPoint: .center).ignoresSafeArea())
    }

    private func title(_ name: String) -> some View {
        Text(name)
            .font(.subheadline.weight(.semibold))
            .foregroundStyle(SmidviPalette.ink)
            .padding(.horizontal, 8)
            .padding(.top, 12)
            .padding(.bottom, 4)
            .accessibilityAddTraits(.isHeader)
    }

    /// Agents that work for another agent. They have no chat of their own.
    private var helpers: [Agent] {
        guard !store.isMember, !unreadOnly else { return [] }
        return store.agents.filter { $0.parent != nil && (filterText.isEmpty || $0.name.localizedCaseInsensitiveContains(filterText)) }
    }

    private func helper(_ a: Agent) -> some View {
        let lead = a.parent.flatMap { store.agent(for: $0)?.name } ?? ""
        let model = a.options["model"]?.stringValue ?? ""
        let ai = model.isEmpty ? store.brain(for: a.brain)?.name ?? a.brain : model
        return HStack(spacing: 12) {
            AgentFaceView(agent: a, size: 36, busy: store.workingByChat.values.contains { $0.contains(a.id) })
            PageRow(name: a.name, below: lead.isEmpty ? ai : ai.isEmpty ? lead : "\(lead) (\(ai))")
        }
    }

    private func row(_ chat: Chat) -> some View {
        Button { path = [chat.id] } label: {
            ChatRow(chat: chat)
                .padding(.horizontal, 8)
                .padding(.vertical, 10)
                .background(beside && path.last == chat.id ? SmidviPalette.here : .clear, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                .contentShape(Rectangle())
        }
        .buttonStyle(.press)
    }

    @ViewBuilder
    private func threadActions(_ chat: Chat) -> some View {
        if !store.isMember {
            Button {
                var updated = chat
                updated.archived.toggle()
                Task { _ = await store.saveChat(updated) }
            } label: {
                if chat.archived {
                    Label(l.t("Terugzetten", "Restore"), systemImage: "arrow.uturn.backward")
                } else {
                    Label(l.t("Archiveer", "Archive"), systemImage: "archivebox")
                }
            }
            .tint(chat.archived ? SmidviPalette.ok : SmidviPalette.warn)
            Button(role: .destructive) { confirmDeleteChat = chat } label: {
                Label(l.t("Verwijder", "Delete"), systemImage: "trash")
            }
        }
    }
}

private struct Badge: View {
    let count: UInt32
    var body: some View {
        Text("\(min(count, 99))")
            .font(.caption2.weight(.bold))
            .monospacedDigit()
            .padding(.horizontal, 6)
            .frame(minWidth: 18, minHeight: 18)
            .background(SmidviPalette.accentFill, in: Capsule())
            .foregroundStyle(SmidviPalette.onAccent)
    }
}

/// One of the four big faces at the top.
private struct PinnedFace: View {
    @EnvironmentObject private var store: AppStore
    let chat: Chat
    let open: () -> Void
    /// Beside a conversation the list is narrow.
    private let size: CGFloat = UIDevice.current.userInterfaceIdiom == .pad ? 52 : 68

    var body: some View {
        let agent = chat.members.first.flatMap { store.agent(for: $0) } ?? Agent()
        let asks = !store.questions(for: chat.id).isEmpty
        Button(action: open) {
            VStack(spacing: 2) {
                AgentFaceView(agent: agent, size: size, busy: store.isWorking(chatId: chat.id))
                    .overlay(alignment: .topTrailing) {
                        if chat.unread > 0 { Badge(count: chat.unread) }
                        else if asks { Circle().fill(SmidviPalette.warn).frame(width: 12, height: 12) }
                    }
                    .padding(.bottom, 4)
                Text(agent.name).font(.footnote.weight(.semibold)).foregroundStyle(SmidviPalette.ink)
                Text(agent.role).font(.caption2).foregroundStyle(SmidviPalette.faint)
            }
            .lineLimit(1)
            .padding(.horizontal, 4)
            .frame(maxWidth: .infinity)
            .contentShape(Rectangle())
        }
        .buttonStyle(.press)
        .accessibilityElement(children: .combine)
    }
}

private struct ChatRow: View {
    @EnvironmentObject private var store: AppStore
    let chat: Chat

    private var l: L10n { store.l10n }

    private var name: some View {
        Text(store.chatTitle(chat)).font(.callout.weight(.semibold)).foregroundStyle(SmidviPalette.ink)
    }

    @ViewBuilder
    private func role(_ agents: [Agent]) -> some View {
        if chat.kind == .direct, let role = agents.first?.role, !role.isEmpty {
            Text(role)
                .font(.caption)
                .foregroundStyle(SmidviPalette.faint)
                .padding(.horizontal, 8)
                .padding(.vertical, 2)
                .background(SmidviPalette.surface2, in: Capsule())
        }
    }

    var body: some View {
        let agents = chat.members.compactMap { store.agent(for: $0) }
        let working = store.isWorking(chatId: chat.id)
        let asks = !store.questions(for: chat.id).isEmpty

        let subtitle: String = {
            if asks { return l.t("Wacht op jou", "Waits for you") }
            if working { return l.t("Is bezig", "Is working") }
            if !chat.last.isEmpty { return chat.last }
            if chat.kind == .room && !agents.isEmpty { return agents.map(\.name).joined(separator: ", ") }
            return l.t("Nog geen berichten", "No messages yet")
        }()

        HStack(spacing: 12) {
            if chat.kind == .thread {
                Image(systemName: "arrow.turn.down.right")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(SmidviPalette.soft)
                    .frame(width: 36, height: 36)
                    .background(SmidviPalette.surface2, in: Circle())
                    .frame(width: 52)
            } else if agents.count > 1 {
                RoomFaces(agents: agents, size: 52, busy: working)
            } else {
                AgentFaceView(agent: agents.first ?? Agent(), size: 52, busy: working)
            }

            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    // The role shows only where it fits whole.
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 6) { name; role(agents) }.fixedSize()
                        name
                    }
                    Spacer(minLength: 4)
                    if chat.at > 0 {
                        Text(SmidviFormat.relativeTime(chat.at, locale: l.locale))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.faint)
                            .fixedSize()
                    }
                }
                HStack(spacing: 8) {
                    Text(subtitle)
                        .font(.subheadline)
                        .foregroundStyle(asks ? SmidviPalette.warn : SmidviPalette.faint)
                    Spacer(minLength: 0)
                    if chat.unread > 0 { Badge(count: chat.unread) }
                }
            }
            .lineLimit(1)
        }
        .accessibilityElement(children: .combine)
    }
}

private struct FirstStepsCard: View {
    @EnvironmentObject private var store: AppStore
    let onNewAgent: () -> Void

    private var l: L10n { store.l10n }
    private var hasConnectedAI: Bool {
        store.accounts.contains { $0.status == .connected }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(l.t("Welkom bij Smidvi", "Welcome to Smidvi"))
                .font(.display(22, relativeTo: .title2))
                .foregroundStyle(SmidviPalette.ink)
            Text(hasConnectedAI
                 ? l.t("Je AI is gekoppeld. Maak nu je eerste agent aan om te beginnen.",
                       "Your AI is connected. Create your first agent to get started.")
                 : l.t("Koppel eerst een AI-account via het menu, Werkplek, AI-accounts en maak daarna je eerste agent.",
                       "Connect an AI account in the menu under Workspace, AI accounts, then create your first agent."))
                .font(.subheadline)
                .foregroundStyle(SmidviPalette.soft)
            Button {
                onNewAgent()
            } label: {
                Text(l.t("Nieuwe agent maken", "Create new agent"))
                    .font(.subheadline.weight(.semibold))
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 12)
                    .background(SmidviPalette.main)
                    .foregroundStyle(SmidviPalette.onMain)
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            }
        }
        .padding(.vertical, 8)
    }
}

struct GlobalSearchSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    @State var query: String = ""
    let onSelect: (String, String) -> Void

    @State private var results: [FoundMessage] = []
    @State private var searched: Bool = false
    @State private var searchTask: Task<Void, Never>?

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            List {
                if searched && results.isEmpty {
                    Text(l.t("Niets gevonden.", "Nothing found."))
                        .foregroundStyle(SmidviPalette.faint)
                        .listRowBackground(SmidviPalette.raised)
                }
                ForEach(results) { item in
                    Button {
                        onSelect(item.chat, item.message)
                    } label: {
                        VStack(alignment: .leading, spacing: 4) {
                            HStack {
                                Text(headerText(for: item))
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(SmidviPalette.accent)
                                Spacer()
                                Text(SmidviFormat.relativeTime(item.at, locale: l.locale))
                                    .font(.caption2)
                                    .foregroundStyle(SmidviPalette.faint)
                            }
                            Text(item.text)
                                .font(.subheadline)
                                .foregroundStyle(SmidviPalette.ink)
                                .lineLimit(3)
                        }
                        .padding(.vertical, 4)
                    }
                    .listRowBackground(SmidviPalette.raised)
                }
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(l.t("Zoeken in berichten", "Search messages"))
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $query, prompt: l.t("Zoek in alle berichten", "Search all messages"))
            .onChange(of: query, initial: true) { _, value in
                searchTask?.cancel()
                let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
                if trimmed.count < 2 {
                    results = []
                    searched = false
                    return
                }
                searchTask = Task {
                    try? await Task.sleep(nanoseconds: 180_000_000)
                    guard !Task.isCancelled else { return }
                    let found = await store.searchMessages(trimmed)
                    guard !Task.isCancelled else { return }
                    results = found
                    searched = true
                }
            }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Sluiten", "Close")) { dismiss() }
                }
            }
        }
    }

    private func headerText(for item: FoundMessage) -> String {
        let who: String
        switch item.author {
        case .owner: who = l.t("Jij", "You")
        case .agent(let id): who = store.agent(for: id)?.name ?? "Agent"
        case .smidvi: who = "Smidvi"
        }
        let place = store.chat(for: item.chat).map { store.chatTitle($0) } ?? ""
        return place.isEmpty || place == who ? who : "\(who), \(place)"
    }
}
