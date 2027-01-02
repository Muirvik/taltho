// Master searchable Settings hub matching web/static/settings/index.js plus MemberDeviceView.

import SwiftUI

enum SettingsRoute: String, CaseIterable, Identifiable, Hashable {
    // Personal (Jouw instellingen)
    case start, profile, preferences, proactivity, keyboard, invites, billing, device
    // Server (Serverinstellingen)
    case general, providers, personality
    // Agents
    case defaults, memory, vault, browsers, sites
    // People (Personen)
    case members, roles, mcp, audit
    // Server Maintenance
    case storage, google, updates, desktop, importTransfer, experimental

    var id: String { rawValue }

    var icon: String {
        switch self {
        case .start: return "book.fill"
        case .profile: return "person.crop.circle.fill"
        case .preferences: return "slider.horizontal.3"
        case .proactivity: return "bolt.fill"
        case .keyboard: return "keyboard"
        case .invites: return "person.badge.plus"
        case .billing: return "chart.bar.fill"
        case .device: return "lock.shield.fill"
        case .general: return "server.rack"
        case .providers: return "cpu.fill"
        case .personality: return "theatermasks.fill"
        case .defaults: return "sparkles"
        case .memory: return "brain"
        case .vault: return "key.fill"
        case .browsers: return "globe"
        case .sites: return "link"
        case .members: return "person.2.fill"
        case .roles: return "checkmark.shield.fill"
        case .mcp: return "puzzlepiece.extension.fill"
        case .audit: return "list.bullet.clipboard.fill"
        case .storage: return "internaldrive.fill"
        case .google: return "envelope.fill"
        case .updates: return "arrow.down.circle.fill"
        case .desktop: return "display"
        case .importTransfer: return "arrow.left.arrow.right"
        case .experimental: return "flask.fill"
        }
    }

    func title(_ l: L10n) -> String {
        switch self {
        case .start: return l.t("Aan de slag", "Getting started")
        case .profile: return l.t("Profiel", "Profile")
        case .preferences: return l.t("Voorkeuren", "Preferences")
        case .proactivity: return l.t("Proactiviteit", "Proactivity")
        case .keyboard: return l.t("Toetsenbord", "Keyboard")
        case .invites: return l.t("Vrienden uitnodigen", "Invite friends")
        case .billing: return l.t("Facturering", "Billing")
        case .device: return l.t("Apparaten en beveiliging", "Devices and security")
        case .general: return l.t("Algemeen", "General")
        case .providers: return l.t("Aanbieders", "Providers")
        case .personality: return l.t("Persoonlijkheid", "Personality")
        case .defaults: return l.t("Standaarden voor agents", "Agent defaults")
        case .memory: return l.t("Geheugen-instellingen", "Memory settings")
        case .vault: return l.t("Kluis", "Vault")
        case .browsers: return l.t("Browserprofielen", "Browser profiles")
        case .sites: return l.t("Sites", "Sites")
        case .members: return l.t("Leden", "Members")
        case .roles: return l.t("Machtigingen", "Permissions")
        case .mcp: return l.t("MCP-toegang", "MCP access")
        case .audit: return l.t("Auditlog", "Audit log")
        case .storage: return l.t("Opslag", "Storage")
        case .google: return l.t("Google-apps", "Google apps")
        case .updates: return l.t("Updates", "Updates")
        case .desktop: return l.t("Extern bureaublad", "Remote desktop")
        case .importTransfer: return l.t("Importeren & overdracht", "Import & transfer")
        case .experimental: return l.t("Experimenteel", "Experimental")
        }
    }

    var keywords: String {
        switch self {
        case .start: return "help uitleg guide wizard threads kanalen channels skills routines memory vault"
        case .profile: return "naam bio avatar foto heatmap stats tokens streak"
        case .preferences: return "taal language theme thema appearance weergave spraak voice meldingen notifications wallpaper acp steps compact"
        case .proactivity: return "deadlines controle check routines suggesties"
        case .keyboard: return "shortcuts sneltoetsen"
        case .invites: return "uitnodiging code vrienden"
        case .billing: return "credits verbruik tokens"
        case .device: return "push password wachtwoord koppelen pair rechten rights sudo"
        case .general: return "logo privacy email signal verbinding"
        case .providers: return "model ai acp accounts lokaal ollama"
        case .personality: return "stijl regels rules gedrag"
        case .defaults: return "threads parallel spraak stem tijdzone voice timezone gemini credits commits"
        case .memory: return "skills herinneringen leren review"
        case .vault: return "logins api csv crypto wachtwoord totp"
        case .browsers: return "proxy user-agent"
        case .sites: return "websites urls"
        case .members: return "toegang users"
        case .roles: return "rollen roles rechten"
        case .mcp: return "tools servers"
        case .audit: return "geschiedenis log"
        case .storage: return "opruimen cleanup ruimte prullenbak"
        case .google: return "gmail calendar drive"
        case .updates: return "versie release"
        case .desktop: return "scherm delen screen"
        case .importTransfer: return "csv json exporteren backup"
        case .experimental: return "flags beta"
        }
    }
}

struct SettingsView: View {
    @EnvironmentObject private var store: AppStore
    let onOpenChat: (String) -> Void

    @State private var search: String = ""

    private var l: L10n { store.l10n }

    private var groups: [(title: String, routes: [SettingsRoute])] {
        [
            (l.t("Jouw instellingen", "Your settings"), [.start, .profile, .preferences, .proactivity, .keyboard, .invites, .billing, .device]),
            (l.t("Serverinstellingen", "Server settings"), [.general, .providers, .personality]),
            (l.t("Agents", "Agents"), [.defaults, .memory, .vault, .browsers, .sites]),
            (l.t("Personen", "People"), [.members, .roles, .mcp, .audit]),
            (l.t("Server", "Server"), [.storage, .google, .updates, .desktop, .importTransfer, .experimental])
        ]
    }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    HStack(spacing: 12) {
                        Circle()
                            .fill(store.connection == .connected ? SmidviPalette.ok : SmidviPalette.warn)
                            .frame(width: 10, height: 10)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(store.serverDisplayName)
                                .font(.headline)
                                .foregroundStyle(SmidviPalette.ink)
                            Text("\(store.baseURL) · v\(store.serverVersion)")
                                .font(.caption)
                                .foregroundStyle(SmidviPalette.soft)
                                .lineLimit(1)
                        }
                        Spacer()
                        Text(store.serverRights == .full ? l.t("Volledig", "Full") : l.t("Afgeschermd", "Shielded"))
                            .font(.caption2.weight(.semibold))
                            .padding(.horizontal, 8)
                            .padding(.vertical, 4)
                            .background(SmidviPalette.surface2)
                            .foregroundStyle(SmidviPalette.accent)
                            .clipShape(Capsule())
                    }
                    .padding(.vertical, 2)
                }
                .listRowBackground(SmidviPalette.raised)

                ForEach(groups, id: \.title) { group in
                    let filtered = filter(group.routes)
                    if !filtered.isEmpty {
                        Section(group.title) {
                            ForEach(filtered) { route in
                                NavigationLink(value: route) {
                                    HStack(spacing: 12) {
                                        Image(systemName: route.icon)
                                            .font(.system(size: 15))
                                            .foregroundStyle(SmidviPalette.soft)
                                            .frame(width: 24)
                                        Text(route.title(l))
                                            .foregroundStyle(SmidviPalette.ink)
                                    }
                                }
                                .listRowBackground(SmidviPalette.raised)
                            }
                        }
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(l.t("Instellingen", "Settings"))
            .modifier(SheetClose())
            .searchable(text: $search, prompt: l.t("Instellingen zoeken", "Search settings"))
            .navigationDestination(for: SettingsRoute.self) { route in
                destination(for: route)
            }
            .task { await store.loadSettings() }
            .refreshable {
                await store.refreshStart()
                await store.loadSettings()
            }
        }
    }

    private func filter(_ routes: [SettingsRoute]) -> [SettingsRoute] {
        let q = search.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return routes }
        return routes.filter {
            $0.title(l).lowercased().contains(q) || $0.keywords.lowercased().contains(q)
        }
    }

    @ViewBuilder
    private func destination(for route: SettingsRoute) -> some View {
        switch route {
        case .start: GettingStartedGuideView()
        case .profile: ProfileSettingsView()
        case .preferences: PreferencesSettingsView()
        case .proactivity: ProactivitySettingsView(onOpenChat: onOpenChat)
        case .keyboard: KeyboardSettingsView()
        case .invites: InvitationsSettingsView()
        case .billing: BillingSettingsView()
        case .device: DevicesSecuritySettingsView()
        case .general: ServerGeneralView()
        case .providers: ProvidersSettingsView()
        case .personality: PersonalitySettingsView()
        case .defaults: AgentDefaultsView()
        case .memory: MemorySettingsView()
        case .vault: VaultView()
        case .browsers: BrowserProfilesView()
        case .sites: SitesSettingsView()
        case .members: MembersSettingsView()
        case .roles: RolesSettingsView()
        case .mcp: McpAccessView()
        case .audit: AuditLogView()
        case .storage: StorageSettingsView()
        case .google: GoogleAppsView()
        case .updates: UpdatesSettingsView()
        case .desktop: ExternalDesktopView()
        case .importTransfer: ImportTransferView()
        case .experimental: ExperimentalSettingsView()
        }
    }
}

/// Device, password and sign-out screen shown when signed in as a Member account.
struct MemberDeviceView: View {
    @EnvironmentObject private var store: AppStore
    @State private var oldPassword: String = ""
    @State private var newPassword: String = ""
    @State private var changingPw: Bool = false
    @State private var confirmSignOut: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            List {
                Section(l.t("Account", "Account")) {
                    LabeledContent(l.t("Naam", "Name"), value: store.currentMember?.name ?? "")
                    LabeledContent(l.t("Rol", "Role"), value: store.isViewer ? l.t("Alleen lezen", "Read only") : l.t("Chatten", "Chat"))
                    LabeledContent(l.t("Server", "Server"), value: store.baseURL)
                    if let appVersion = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String, !appVersion.isEmpty {
                        LabeledContent(l.t("App-versie", "App version"), value: appVersion)
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Weergave en taal", "Appearance and language")) {
                    Picker(l.t("Thema", "Theme"), selection: $store.theme) {
                        Text(l.t("Systeem", "System")).tag(AppTheme.system)
                        Text(l.t("Donker", "Dark")).tag(AppTheme.dark)
                        Text(l.t("Licht", "Light")).tag(AppTheme.light)
                    }
                    Picker(l.t("Taal", "Language"), selection: $store.language) {
                        ForEach(AppLanguage.allCases) { item in
                            Text(item.label).tag(item)
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Wachtwoord wijzigen", "Change password")) {
                    SecureField(l.t("Huidig wachtwoord", "Current password"), text: $oldPassword)
                    SecureField(l.t("Nieuw wachtwoord (min. 10 tekens)", "New password (min. 10 chars)"), text: $newPassword)
                    Button(l.t("Verander wachtwoord", "Change password")) {
                        changingPw = true
                        Task {
                            defer { changingPw = false }
                            if await store.runAction(.password(old: oldPassword, new: newPassword), successToast: l.t("Wachtwoord veranderd.", "Password changed.")) != nil {
                                oldPassword = ""
                                newPassword = ""
                            }
                        }
                    }
                    .foregroundStyle(SmidviPalette.accent)
                    .disabled(changingPw || oldPassword.isEmpty || newPassword.count < 10)
                }
                .listRowBackground(SmidviPalette.raised)

                Section {
                    Button(role: .destructive) {
                        confirmSignOut = true
                    } label: {
                        HStack {
                            Spacer()
                            Text(l.t("Uitloggen", "Sign out")).fontWeight(.semibold)
                            Spacer()
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(l.t("Dit apparaat", "This device"))
            .modifier(SheetClose())
            .confirmationDialog(
                l.t("Weet je zeker dat je wilt uitloggen?", "Are you sure you want to sign out?"),
                isPresented: $confirmSignOut,
                titleVisibility: .visible
            ) {
                Button(l.t("Uitloggen", "Sign out"), role: .destructive) {
                    Task { await store.signOut() }
                }
                Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
            }
        }
    }
}
