// The whole app: the list and a chat (side by side on a wide iPad), and every other part behind the menu.

import SwiftUI

struct RootView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.horizontalSizeClass) private var width
    @Environment(\.accessibilityReduceMotion) private var still
    @State private var section: AppSection = .chats
    /// The open chat, or nothing. A list, so the phone can push it.
    @State private var path: [String] = []
    @State private var open = false
    @State private var searching = false
    @AccessibilityFocusState private var onMenu: Bool
    /// How far a finger has moved the page, from 0 (closed) to 1 (open).
    @State private var drag: CGFloat?

    private var l: L10n { store.l10n }

    var body: some View {
        GeometryReader { space in
            let drawer = min(320, space.size.width * 0.82)
            let shown = drag ?? (open ? 1 : 0)
            ZStack(alignment: .topLeading) {
                DrawerView(current: section, choose: choose, search: { move(false); searching = true })
                    .accessibilityElement(children: .contain)
                    .accessibilityFocused($onMenu)
                    .frame(width: drawer)
                    .offset(x: (shown - 1) * drawer * 0.25)
                    .opacity(shown > 0 ? 1 : 0)
                    .accessibilityHidden(!open)
                    .accessibilityAction(.escape) { move(false) }
                page
                    // With the menu open, VoiceOver stays in the menu and its closing key.
                    .accessibilityHidden(open)
                    .overlay {
                        if shown > 0 {
                            Color.black.opacity(0.35 * shown).ignoresSafeArea()
                                .onTapGesture { move(false) }
                                .accessibilityElement()
                                .accessibilityAddTraits(.isButton)
                                .accessibilityLabel(l.t("Menu sluiten", "Close menu"))
                                .accessibilityAction { move(false) }
                        }
                    }
                    .background(SmidviPalette.bg.ignoresSafeArea())
                    .mask { RoundedRectangle(cornerRadius: shown > 0 ? 36 : 0, style: .continuous).ignoresSafeArea() }
                    .offset(x: shown * drawer)
                    .simultaneousGesture(swipe(drawer), including: canSwipe ? .all : .subviews)

                if let toast = store.toastMessage {
                    ToastBanner(message: toast, isError: store.toastIsError) { store.dismissToast() }
                        .padding(.top, 8)
                        .transition(.move(edge: .top).combined(with: .opacity))
                        .zIndex(10)
                }
            }
        }
        .background(Timber().ignoresSafeArea())
        .tint(SmidviPalette.accent)
        .animation(.spring(duration: 0.4, bounce: 0.3), value: store.toastMessage)
        .onChange(of: store.requestedChatId) { _, chatId in
            guard let chatId, !chatId.isEmpty else { return }
            store.requestedChatId = nil
            openChat(chatId)
        }
        .sheet(isPresented: $searching) {
            GlobalSearchSheet(query: "") { chatId, messageId in
                searching = false
                store.jumpToChat(chatId, messageId: messageId)
            }
        }
        // A deleted chat does not stay open beside the list.
        .onChange(of: store.chats.map(\.id)) { _, ids in
            if width == .regular, let id = path.last, !ids.isEmpty, !ids.contains(id) { path = [] }
        }
    }

    /// Beside the list a part can cover the open chat. Choosing that same chat shows it again.
    private var picked: Binding<[String]> {
        Binding(get: { path }, set: {
            path = $0
            if !$0.isEmpty { section = .chats }
        })
    }

    @ViewBuilder
    private var page: some View {
        if width == .regular {
            NavigationSplitView {
                ChatListView(path: picked, beside: true, onMenu: { move(true) }, onUsage: { choose(.usage) })
                    .toolbar(.hidden, for: .navigationBar)
                    .overlay(alignment: .trailing) { Rectangle().fill(SmidviPalette.line).frame(width: 1).ignoresSafeArea() }
                    .navigationSplitViewColumnWidth(min: 300, ideal: 340, max: 400)
            } detail: {
                if section != .chats {
                    SectionView(section: section, openChat: openChat, choose: choose).id(section)
                        .environment(\.sectionKey, SectionKey(icon: "xmark", isMenu: false) { section = .chats })
                } else {
                    NavigationStack {
                        if let id = path.last {
                            ChatDetailView(chatId: id).id(id)
                        } else {
                            nobody
                        }
                    }
                }
            }
            .navigationSplitViewStyle(.balanced)
        } else if section != .chats {
            SectionView(section: section, openChat: openChat, choose: choose).id(section)
                .environment(\.sectionKey, SectionKey(icon: "line.3.horizontal.decrease", isMenu: true) { move(true) })
        } else {
            NavigationStack(path: $path) {
                ChatListView(path: $path, onMenu: { move(true) }, onUsage: { choose(.usage) })
                    .toolbar(.hidden, for: .navigationBar)
                    .navigationDestination(for: String.self) { ChatDetailView(chatId: $0) }
            }
        }
    }

    /// From the left edge the same swipe goes back inside a chat or a part, so there the menu leaves it alone.
    private var canSwipe: Bool { open || (width != .regular && section == .chats && path.isEmpty) }

    private func swipe(_ drawer: CGFloat) -> some Gesture {
        DragGesture(minimumDistance: 16, coordinateSpace: .global)
            .onChanged { v in
                guard canSwipe, drag != nil || (abs(v.translation.width) > abs(v.translation.height) && (open || v.startLocation.x < 28)) else { return }
                drag = min(1, max(0, (open ? 1 : 0) + v.translation.width / drawer))
            }
            .onEnded { v in
                guard let now = drag else { return }
                let going = v.predictedEndTranslation.width - v.translation.width
                move(now + going / drawer > 0.5)
            }
    }

    private func move(_ to: Bool) {
        withAnimation(still ? nil : .spring(response: 0.34, dampingFraction: 0.9)) {
            open = to
            drag = nil
        }
        onMenu = to
        if to { UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil) }
    }

    private func choose(_ to: AppSection) {
        if to == .chats { path = [] }
        section = to
        move(false)
    }

    private var nobody: some View {
        VStack(spacing: 16) {
            HStack(spacing: 12) {
                ForEach(store.agents.filter { $0.parent == nil }.prefix(3)) { AgentFaceView(agent: $0, size: 72) }
            }
            Text(l.t("Met wie wil je praten?", "Who do you want to talk to?"))
                .font(.title3.weight(.semibold))
                .foregroundStyle(SmidviPalette.ink)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(SmidviPalette.bg.ignoresSafeArea())
    }

    private func openChat(_ chatId: String) {
        section = .chats
        path = [chatId]
        if open { move(false) }
    }
}

/// One part of the menu, with a navigation bar of its own.
struct SectionView: View {
    let section: AppSection
    let openChat: (String) -> Void
    let choose: (AppSection) -> Void

    var body: some View {
        switch section {
        case .agents: AgentsView { openChat($0.id) }
        case .settings: SettingsView(onOpenChat: openChat)
        case .device: MemberDeviceView()
        default: NavigationStack { inner.modifier(SheetClose()) }
        }
    }

    @ViewBuilder
    private var inner: some View {
        switch section {
        case .threads: ThreadsView(openChat: openChat)
        case .email: MailView(openChat: openChat)
        case .planning: PlanningView(openChat: openChat)
        case .workflows: WorkflowsView(openChat: openChat)
        case .dashboard: DashboardView(openChat: openChat, choose: choose)
        case .marketplace: MarketplaceView(openChat: openChat, choose: choose)
        case .usage: UsageView(choose: choose)
        case .library: FilesView(onOpenChat: openChat)
        case .computers: ComputersView()
        case .members: MembersSettingsView()
        case .memory: MemoryView()
        case .skills: SkillsView()
        case .accounts: AccountsView(onOpenNewAgent: { choose(.agents) })
        case .vault: VaultView()
        case .ssh: SshView()
        case .profile: ProfileSettingsView()
        case .about: AboutView()
        case .chats, .agents, .settings, .device: EmptyView()
        }
    }
}

/// A round key of 44 points, as at the top of every screen.
struct RoundKey: View {
    let icon: String
    var filled = false
    var body: some View {
        Image(systemName: icon)
            .font(.system(size: 17, weight: .medium))
            .foregroundStyle(filled ? SmidviPalette.onMain : SmidviPalette.ink)
            .frame(width: 44, height: 44)
            .background(filled ? SmidviPalette.main : SmidviPalette.surface2, in: Circle())
            .contentShape(Circle())
    }
}

/// The key at the top left of a part: the menu, or "Close" beside a list and on a sheet.
struct SheetClose: ViewModifier {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    @Environment(\.sectionKey) private var key
    func body(content: Content) -> some View {
        content.toolbar {
            ToolbarItem(placement: .topBarLeading) {
                Button { if let key { key.action() } else { dismiss() } } label: { Image(systemName: key?.icon ?? "xmark") }
                    .accessibilityLabel(key?.isMenu == true ? store.l10n.t("Menu","Menu") : store.l10n.t("Sluiten", "Close"))
            }
        }
    }
}
