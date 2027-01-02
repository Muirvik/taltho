// The menu beside everything: the screen moves aside and stays in sight. The same parts as Rail in web/src/side.rs.

import SwiftUI

enum AppSection: String, Identifiable, CaseIterable {
    case chats, agents, threads, email, planning, workflows, dashboard, marketplace, usage, library, computers, members
    case memory, skills, accounts, vault, ssh
    case settings, profile, device, about
    var id: String { rawValue }

    static let main: [AppSection] = [.chats, .agents, .threads, .email, .planning, .workflows, .dashboard, .marketplace, .usage, .library, .computers, .members]
    static let tools: [AppSection] = [.memory, .skills, .accounts, .vault, .ssh]

    func hint(_ l: L10n) -> String {
        switch self {
        case .chats: return l.t("Praat met je agents en kanalen.", "Talk with your agents and channels.")
        case .threads: return l.t("Losse onderwerpen, elk met een eigen gesprek.", "Single topics, each with its own conversation.")
        case .email: return l.t("Lees en beantwoord je mail, met hulp van een agent.", "Read and answer your mail, with help from an agent.")
        case .planning: return l.t("Taken die vanzelf starten, op een vast moment.", "Tasks that start by themselves, at a set time.")
        case .workflows: return l.t("Laat agents na elkaar aan één klus werken.", "Let agents work on one job in turn.")
        case .dashboard: return l.t("Je belangrijkste cijfers en kaarten bij elkaar.", "Your most important numbers and cards together.")
        case .marketplace: return l.t("Skills en koppelingen om toe te voegen.", "Skills and connections to add.")
        case .usage: return l.t("Limieten en kosten per AI.", "Limits and costs for each AI.")
        case .library: return l.t("Alle bestanden uit je gesprekken.", "All files from your conversations.")
        case .computers: return l.t("Kijk mee op de computer van een agent.", "Watch the computer of an agent.")
        case .members: return l.t("Wie mag inloggen, en met welke agents.", "Who can sign in, and with which agents.")
        case .memory: return l.t("Wat je agents over jou onthouden.", "What your agents remember about you.")
        case .skills: return l.t("Werkwijzen die je agents kennen.", "Ways of working that your agents know.")
        case .accounts: return l.t("De AI-abonnementen waar je agents op draaien.", "The AI plans that your agents run on.")
        case .vault: return l.t("Wachtwoorden en sleutels, versleuteld bewaard.", "Passwords and keys, stored encrypted.")
        case .ssh: return l.t("Servers waar je agents bij mogen.", "Servers that your agents may reach.")
        case .settings: return l.t("Uiterlijk, meldingen, server en updates.", "Appearance, notifications, server and updates.")
        case .device: return l.t("Dit apparaat en je wachtwoord.", "This device and your password.")
        case .about: return l.t("Waar de naam vandaan komt.", "Where the name comes from.")
        case .agents: return l.t("Maak agents en pas ze aan.", "Create and edit agents.")
        default: return title(l)
        }
    }

    var icon: String {
        switch self {
        case .chats: return "bubble.left.and.bubble.right"
        case .agents: return "face.smiling"
        case .threads: return "number"
        case .email: return "envelope"
        case .planning: return "calendar"
        case .workflows: return "arrow.triangle.branch"
        case .dashboard: return "square.grid.2x2"
        case .marketplace: return "storefront"
        case .usage: return "chart.bar"
        case .library: return "books.vertical"
        case .computers: return "display"
        case .members: return "person.2"
        case .memory: return "bookmark"
        case .skills: return "doc.text"
        case .accounts: return "key"
        case .vault: return "lock.shield"
        case .ssh: return "terminal"
        case .settings: return "gearshape"
        case .profile: return "person.crop.circle"
        case .device: return "iphone"
        case .about: return "hammer"
        }
    }

    func title(_ l: L10n) -> String {
        switch self {
        case .chats: return l.t("Gesprekken", "Chats")
        case .agents: return l.t("Agents", "Agents")
        case .threads: return l.t("Threads", "Threads")
        case .email: return l.t("E-mail", "Email")
        case .planning: return l.t("Planning", "Schedule")
        case .workflows: return l.t("Werkstromen", "Workflows")
        case .dashboard: return l.t("Dashboard", "Dashboard")
        case .marketplace: return l.t("Marktplaats", "Marketplace")
        case .usage: return l.t("Gebruik", "Usage")
        case .library: return l.t("Bibliotheek", "Library")
        case .computers: return l.t("Computers", "Computers")
        case .members: return l.t("Leden", "Members")
        case .memory: return l.t("Geheugen", "Memory")
        case .skills: return l.t("Skills", "Skills")
        case .accounts: return l.t("AI-accounts", "AI accounts")
        case .vault: return l.t("Kluis", "Vault")
        case .ssh: return "SSH"
        case .settings: return l.t("Instellingen", "Settings")
        case .profile: return l.t("Profiel", "Profile")
        case .device: return l.t("Apparaat en uitloggen", "Device and sign out")
        case .about: return l.t("Over Smidvi", "About Smidvi")
        }
    }
}

/// The key at the top left of a part: it opens the menu, or closes the part beside the list.
struct SectionKey {
    let icon: String
    let isMenu: Bool
    let action: () -> Void
}

private struct SectionKeyPlace: EnvironmentKey { static let defaultValue: SectionKey? = nil }
extension EnvironmentValues {
    var sectionKey: SectionKey? {
        get { self[SectionKeyPlace.self] }
        set { self[SectionKeyPlace.self] = newValue }
    }
}

struct DrawerView: View {
    @EnvironmentObject private var store: AppStore
    @State private var editing = false
    @State private var preview: AppSection?
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(\.colorScheme) private var sheetScheme
    let current: AppSection
    let choose: (AppSection) -> Void
    let search: () -> Void

    private var l: L10n { store.l10n }

    private func value(_ section: AppSection) -> String {
        switch section {
        case .planning:
            guard let next = store.nextRoutine else { return "" }
            return SmidviFormat.ahead(next, l: l, zone: store.serverZone)
        case .usage: return CostSlice.month(store.costs, locale: l.locale)
        case .members: return store.people > 0 ? "\(store.people)" : ""
        case .threads:
            let open = store.chats.filter { $0.kind == .thread && !$0.archived }.reduce(0) { $0 + Int($1.unread) }
            return open > 0 ? "\(open)" : ""
        case .skills: return store.skillProposals.isEmpty ? "" : "+\(store.skillProposals.count)"
        default: return ""
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            head.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 12)
            ScrollView {
                VStack(spacing: 2) {
                    if store.isMember {
                        row(.chats)
                        row(.device)
                    } else {
                        Button(action: search) { line("magnifyingglass", l.t("Zoeken", "Search"), "", on: false) }.buttonStyle(.press)
                        ForEach(store.sidebar.visible, id: \.self) { id in
                            if let section = AppSection(rawValue: id) { row(section) }
                            else { Divider().padding(8) }
                        }
                    }
                }
                .padding(.horizontal, 12)
                .padding(.bottom, 12)
            }
            .scrollIndicators(.hidden)
            if !store.isMember {
                Button { editing = true } label: {
                    line("slider.horizontal.3", l.t("Menu aanpassen", "Edit menu"), "", on: false)
                }.padding(.horizontal, 12).buttonStyle(.press)
                .sheet(isPresented: $editing) { SidebarEditor(draft: store.sidebar).environment(\.colorScheme, sheetScheme) }
            }
            row(.about).padding(.horizontal, 12).padding(.bottom, 8)
            foot
        }
        .background(Timber().ignoresSafeArea())
        // The wall is dark in both themes, so everything on it uses the dark colours.
        .environment(\.colorScheme, .dark)
    }

    private var head: some View {
        HStack(spacing: 12) {
            ServerMark(size: 44)
                .overlay(alignment: .bottomTrailing) {
                    Circle()
                        .fill(store.connection == .connected ? SmidviPalette.ok : SmidviPalette.warn)
                        .frame(width: 12, height: 12)
                        .overlay(Circle().stroke(SmidviPalette.wall, lineWidth: 2))
                }
            VStack(alignment: .leading, spacing: 1) {
                Text(store.serverDisplayName).font(.display(18, relativeTo: .headline)).foregroundStyle(SmidviPalette.ink)
                Text(status).font(.footnote).foregroundStyle(SmidviPalette.faint)
            }
            .lineLimit(1)
            .accessibilityElement(children: .combine)
            Spacer(minLength: 0)
            Button { choose(store.isMember ? .device : .settings) } label: { RoundKey(icon: "gearshape") }
                .accessibilityLabel(l.t("Instellingen", "Settings"))
        }
    }

    private var status: String {
        let line = store.connection == .connected ? l.t("Verbonden", "Connected") : l.t("Geen verbinding", "No connection")
        guard !store.isMember, store.people > 0 else { return line }
        return line + " · " + (store.people == 1 ? l.t("1 lid", "1 member") : "\(store.people) " + l.t("leden", "members"))
    }

    private func row(_ section: AppSection) -> some View {
        let on = section == current
        let side = value(section)
        let hint = section.hint(l)
        return Button { choose(section) } label: {
            line(section.icon, section.title(l), side, on: on, hovering: preview == section)
        }
            .buttonStyle(.press)
            .onHover { inside in
                if inside { preview = section } else if preview == section { preview = nil }
            }
            .contextMenu { Button(section.title(l)) { choose(section) } } preview: {
                Label(hint + (side.isEmpty ? "" : " · " + side), systemImage: section.icon)
                    .padding().frame(width: 260)
            }
            .accessibilityHint(hint)
            .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func line(_ icon: String, _ name: String, _ side: String, on: Bool, hovering: Bool = false) -> some View {
        HStack(spacing: 14) {
            Image(systemName: icon).font(.system(size: 18)).frame(width: 26)
                .symbolEffect(.bounce, value: hovering && !reduced)
            VStack(alignment: .leading, spacing: 3) {
                Text(name).font(.body.weight(.medium)).lineLimit(1)
                if hovering, let preview {
                    Text(preview.hint(l)).font(.caption).foregroundStyle(SmidviPalette.faint).fixedSize(horizontal: false, vertical: true)
                }
            }.padding(.vertical, 5)
            Spacer(minLength: 8)
            Text(side).font(.footnote).monospacedDigit().foregroundStyle(on ? SmidviPalette.onCopper : SmidviPalette.faint).lineLimit(1)
        }
        .foregroundStyle(on ? SmidviPalette.onCopper : SmidviPalette.ink)
        .padding(.horizontal, 12)
        .frame(minHeight: 46)
        .background(on ? SmidviPalette.copper : .clear, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        .contentShape(Rectangle())
    }

    private var foot: some View {
        let name = store.isMember ? store.currentMember?.name ?? "" : store.ownerName
        return VStack(alignment: .leading, spacing: 8) {
            if !store.isMember { RingsKey { choose(.usage) } }
            Button { choose(store.isMember ? .device : .profile) } label: {
                HStack(spacing: 12) {
                    Text(name.prefix(1).uppercased())
                        .font(.headline)
                        .frame(width: 40, height: 40)
                        .background(SmidviPalette.here, in: Circle())
                    VStack(alignment: .leading, spacing: 1) {
                        Text(name).font(.subheadline.weight(.semibold))
                        Text(store.isMember ? l.t("Lid", "Member") : l.t("Eigenaar", "Owner")).font(.footnote).foregroundStyle(SmidviPalette.faint)
                    }
                    .lineLimit(1)
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(SmidviPalette.faint)
                }
                .foregroundStyle(SmidviPalette.ink)
                .contentShape(Rectangle())
            }
            .buttonStyle(.press)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .overlay(alignment: .top) { Rectangle().fill(SmidviPalette.line).frame(height: 1) }
    }
}

/// The logo of the server, or the anvil.
struct ServerMark: View {
    @EnvironmentObject private var store: AppStore
    let size: CGFloat
    @State private var picture: UIImage?

    var body: some View {
        Group {
            if let picture {
                Image(uiImage: picture).resizable().scaledToFill()
            } else {
                SmidviMark()
                    .fill(SmidviPalette.mark)
                    .padding(size * 0.16)
                    .background(SmidviPalette.surface2)
            }
        }
        .frame(width: size, height: size)
        .clipShape(Circle())
        .accessibilityHidden(true)
        .task(id: store.settings.server.server_logo) {
            let id = store.settings.server.server_logo
            picture = id.isEmpty ? nil : await store.downloadImageById(id).flatMap(UIImage.init(data:))
        }
    }
}

/// One ring for each AI that reports its limits. Opens the usage.
struct RingsKey: View {
    @EnvironmentObject private var store: AppStore
    let open: () -> Void

    var body: some View {
        let rings = UsageRing.all(store.accounts)
        if !rings.isEmpty {
            Button(action: open) {
                HStack(spacing: 6) { ForEach(rings) { RingView(ring: $0) } }
                    .padding(.horizontal, 8)
                    .frame(minWidth: 44, minHeight: 44)
                    .background(SmidviPalette.surface2, in: Capsule())
                    .contentShape(Capsule())
            }
            .buttonStyle(.press)
            .accessibilityElement(children: .ignore)
            .accessibilityAddTraits(.isButton)
            .accessibilityLabel(store.l10n.t("Gebruik per AI", "Usage by AI"))
            .accessibilityValue(rings.map { "\($0.service.title) \(Int($0.used))%" }.joined(separator: ", "))
        }
    }
}

struct RingView: View {
    let ring: UsageRing
    var body: some View {
        let full = ring.used >= 90
        ZStack {
            Circle().stroke(SmidviPalette.line, lineWidth: 3)
            Circle()
                .trim(from: 0, to: ring.used / 100)
                .stroke(full ? SmidviPalette.bad : SmidviPalette.ok, style: StrokeStyle(lineWidth: 3, lineCap: .round))
                .rotationEffect(.degrees(-90))
            Text(ring.service.title.prefix(1)).font(.system(size: 11, weight: .semibold)).foregroundStyle(SmidviPalette.ink)
        }
        .frame(width: 26, height: 26)
    }
}

struct SidebarMenu: Codable, Equatable, Sendable {
    var order: [String] = []
    var hidden: [String] = []
    static let keys = AppSection.main.map(\.rawValue) + ["line"] + AppSection.tools.map(\.rawValue)

    var parts: [String] {
        var seen = Set<String>()
        var items = order.filter { Self.keys.contains($0) && seen.insert($0).inserted }
        for (index, key) in Self.keys.enumerated() where !seen.contains(key) {
            let at = index == 0 ? 0 : (items.firstIndex(of: Self.keys[index - 1]) ?? -1) + 1
            items.insert(key, at: at)
        }
        return items
    }

    var visible: [String] {
        var items = parts.filter { $0 == "chats" || !hidden.contains($0) }
        if items.first == "line" || items.last == "line" { items.removeAll { $0 == "line" } }
        return items
    }
}

private struct SidebarEditor: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    @State var draft: SidebarMenu
    @State private var saving = false
    @State private var failed = false
    private var l: L10n { store.l10n }

    private func enabled(_ key: String) -> Binding<Bool> {
        Binding(get: { !draft.hidden.contains(key) }, set: { show in
            draft.hidden.removeAll { $0 == key }
            if !show { draft.hidden.append(key) }
        })
    }

    var body: some View {
        NavigationStack {
            List {
                ForEach(draft.parts, id: \.self) { key in
                    let section = AppSection(rawValue: key)
                    let name = section?.title(l) ?? l.t("Scheidingslijn", "Divider")
                    let label = Label(name, systemImage: section?.icon ?? "minus")
                    if key == "chats" { label } else { Toggle(isOn: enabled(key)) { label } }
                }
                .onMove { from, to in
                    var items = draft.parts
                    items.move(fromOffsets: from, toOffset: to)
                    draft.order = items
                }
                Button(l.t("Standaard herstellen", "Restore defaults")) { draft = SidebarMenu() }
            }
            .environment(\.editMode, .constant(.active))
            .navigationTitle(l.t("Menu aanpassen", "Edit menu"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(l.t("Annuleren", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        saving = true
                        Task {
                            if await store.runAction(.saveMenu(draft)) != nil { dismiss() }
                            else { failed = true }
                            saving = false
                        }
                    }
                }
            }
            .disabled(saving)
            .interactiveDismissDisabled(saving)
            .alert(l.t("Menu niet opgeslagen", "Menu not saved"), isPresented: $failed) { Button("OK") {} }
        }
    }
}
