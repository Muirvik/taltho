// All 8 Personal Settings screens: Getting Started, Profile, Preferences, Proactivity, Keyboard, Invitations, Billing, Devices & Security.

import PhotosUI
import SwiftUI
import UIKit

// MARK: - 1. Getting Started Guide

struct GettingStartedGuideView: View {
    @EnvironmentObject private var store: AppStore
    private var l: L10n { store.l10n }

    var body: some View {
        List {
            Section {
                Text(l.t(
                    "Welkom bij Smidvi. Deze pagina legt uit waarvoor de belangrijkste onderdelen en instellingen dienen.",
                    "Welcome to Smidvi. This page explains what the main parts and settings are for."
                ))
                .font(.footnote)
                .foregroundStyle(SmidviPalette.soft)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("In vier stappen aan de slag", "Get started in four steps")) {
                guideStep(1, l.t("Koppel je AI", "Connect your AI"),
                          l.t("Voeg je Claude-, Codex- of andere account toe onder Menu > AI-accounts.", "Add your Claude, Codex or other account under Menu > AI accounts."))
                guideStep(2, l.t("Maak een agent", "Make an agent"),
                          l.t("Kies een naam, rol en AI onder Agents. Daarna kun je direct chatten.", "Choose a name, role and AI under Agents. Then start chatting right away."))
                guideStep(3, l.t("Stel je voorkeuren in", "Set your preferences"),
                          l.t("Kies taal, thema, meldingen en weergave onder Instellingen > Voorkeuren.", "Choose language, theme, notifications and appearance under Settings > Preferences."))
                guideStep(4, l.t("Organiseer je werk", "Organise your work"),
                          l.t("Gebruik kanalen voor groepsgesprekken, threads voor losse onderwerpen, skills voor werkwijzen en routines voor geplande taken.",
                              "Use channels for group conversations, threads for separate topics, skills for workflows and routines for scheduled jobs."))
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Onderdelen", "Main parts")) {
                guideCard("Agents & Threads", l.t("Directe chats voor dagelijkse vragen; start een losse thread voor één apart onderwerp en archiveer die zodra je klaar bent.", "Direct chats for everyday work; start a thread for one separate topic and archive it when done."))
                guideCard(l.t("Kanalen", "Channels"), l.t("Groepsgesprekken met meerdere agents. Gebruik @naam om een specifieke agent aan te spreken.", "Group chats with multiple agents. Use @name to address a specific agent."))
                guideCard("Skills, Routines & Memory", l.t("Werkwijzen, periodieke of webhook-taken en blijvende feiten die agents over gesprekken heen onthouden.", "Reusable workflows, scheduled or webhook jobs, and durable facts agents remember across chats."))
                guideCard(l.t("Kluis, Bestanden & SSH", "Vault, Files & SSH"), l.t("Versleutelde logins/sleutels met TOTP, gedeelde bijlagen en gecontroleerde SSH-servers per agent.", "Encrypted logins/keys with TOTP, shared attachments and verified SSH servers per agent."))
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Aan de slag", "Getting started"))
    }

    private func guideStep(_ n: Int, _ title: String, _ text: String) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Text("\(n)")
                .font(.caption.weight(.bold))
                .frame(width: 24, height: 24)
                .background(SmidviPalette.main)
                .foregroundStyle(SmidviPalette.onMain)
                .clipShape(Circle())
            VStack(alignment: .leading, spacing: 4) {
                Text(title).font(.subheadline.weight(.semibold))
                Text(text).font(.caption).foregroundStyle(SmidviPalette.soft)
            }
        }
        .padding(.vertical, 4)
    }

    private func guideCard(_ title: String, _ text: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).font(.subheadline.weight(.semibold))
            Text(text).font(.caption).foregroundStyle(SmidviPalette.soft)
        }
        .padding(.vertical, 2)
    }
}

// MARK: - 2. Profile & Yearly Activity Stats

struct ProfileSettingsView: View {
    @EnvironmentObject private var store: AppStore

    @State private var displayName: String = ""
    @State private var bio: String = ""
    @State private var avatarFile: String = ""
    @State private var shareEnabled: Bool = false
    @State private var avatarData: Data?
    @State private var photoItem: PhotosPickerItem?
    @State private var saving: Bool = false

    private var l: L10n { store.l10n }
    private var stats: ProfileStats { store.settings.stats }

    var body: some View {
        Form {
            Section(l.t("Persoonlijke gegevens", "Personal details")) {
                HStack(spacing: 16) {
                    if let avatarData, let uiImage = UIImage(data: avatarData) {
                        Image(uiImage: uiImage)
                            .resizable()
                            .scaledToFill()
                            .frame(width: 56, height: 56)
                            .clipShape(Circle())
                    } else {
                        Circle()
                            .fill(SmidviPalette.accent.opacity(0.2))
                            .frame(width: 56, height: 56)
                            .overlay(
                                Text(String((displayName.isEmpty ? store.ownerName : displayName).prefix(1)).uppercased())
                                    .font(.title3.weight(.bold))
                                    .foregroundStyle(SmidviPalette.accent)
                            )
                    }
                    VStack(alignment: .leading, spacing: 8) {
                        PhotosPicker(selection: $photoItem, matching: .images) {
                            Text(l.t("Profielfoto kiezen", "Choose profile photo"))
                                .font(.subheadline.weight(.medium))
                                .foregroundStyle(SmidviPalette.accent)
                        }
                        if !avatarFile.isEmpty {
                            Button(l.t("Foto verwijderen", "Remove photo"), role: .destructive) {
                                avatarFile = ""
                                avatarData = nil
                            }
                            .font(.caption)
                        }
                    }
                }
                .padding(.vertical, 4)

                TextField(l.t("Weergavenaam", "Display name"), text: $displayName)
                VStack(alignment: .leading, spacing: 4) {
                    Text(l.t("Bio", "Bio")).font(.caption).foregroundStyle(SmidviPalette.faint)
                    TextEditor(text: $bio).frame(minHeight: 72)
                }
                Toggle(l.t("Naam en bio delen", "Share name and bio"), isOn: $shareEnabled)
                    .tint(SmidviPalette.accentFill)

                if shareEnabled {
                    let shareText = [displayName, bio].filter { !$0.isEmpty }.joined(separator: "\n")
                    HStack {
                        Button(l.t("Profiel kopiëren", "Copy profile")) {
                            UIPasteboard.general.string = shareText
                            store.showToast(l.t("Naam en bio gekopieerd.", "Name and bio copied."))
                        }
                        .foregroundStyle(SmidviPalette.accent)
                        Spacer()
                        ShareLink(item: shareText) {
                            Label(l.t("Delen", "Share"), systemImage: "square.and.arrow.up")
                                .foregroundStyle(SmidviPalette.accent)
                        }
                    }
                }

                Button {
                    saving = true
                    Task {
                        defer { saving = false }
                        let edit = ProfileEdit(
                            display_name: displayName.trimmingCharacters(in: .whitespacesAndNewlines),
                            bio: bio,
                            avatar_file: avatarFile,
                            share_enabled: shareEnabled
                        )
                        _ = await store.runAction(.saveProfile(edit), successToast: l.t("Profiel bewaard", "Profile saved"))
                    }
                } label: {
                    Text(l.t("Profiel bewaren", "Save profile"))
                        .fontWeight(.semibold)
                        .foregroundStyle(SmidviPalette.accent)
                }
                .disabled(saving || displayName.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Afgelopen jaar", "Past year")) {
                if stats.tokens_estimated {
                    Text(l.t("Tokenaantallen zijn schattingen op basis van berichten.", "Token counts are estimates based on messages."))
                        .font(.caption)
                        .foregroundStyle(SmidviPalette.faint)
                }
                LabeledContent("Tokens", value: SmidviFormat.number(stats.tokens_year, locale: l.locale))
                LabeledContent(l.t("Berichten", "Messages"), value: SmidviFormat.number(stats.messages_year, locale: l.locale))
                LabeledContent(l.t("Actieve dagen", "Active days"), value: "\(stats.active_days_year)")
                LabeledContent(l.t("Drukste dag", "Busiest day"), value: stats.busiest_day.isEmpty
                               ? l.t("Geen activiteit", "No activity")
                               : "\(stats.busiest_day) (\(SmidviFormat.number(stats.busiest_day_tokens, locale: l.locale)) tokens)")
                LabeledContent(l.t("Huidige reeks", "Current streak"), value: "\(stats.current_streak) \(stats.current_streak == 1 ? l.t("dag", "day") : l.t("dagen", "days"))")
                LabeledContent(l.t("Langste reeks", "Longest streak"), value: "\(stats.longest_streak) \(stats.longest_streak == 1 ? l.t("dag", "day") : l.t("dagen", "days"))")
            }
            .listRowBackground(SmidviPalette.raised)

            if !stats.heatmap.isEmpty {
                Section(l.t("Activiteitskaart", "Activity heatmap")) {
                    ActivityHeatmapView(days: stats.heatmap)
                        .padding(.vertical, 8)
                }
                .listRowBackground(SmidviPalette.raised)
            }

            if !stats.providers.isEmpty {
                Section(l.t("Aanbieders", "Providers")) {
                    ForEach(stats.providers) { p in
                        LabeledContent(p.name, value: "\(SmidviFormat.number(p.value, locale: l.locale)) tokens")
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }

            if !stats.models.isEmpty {
                Section(l.t("Modellen", "Models")) {
                    ForEach(stats.models) { m in
                        LabeledContent(m.name, value: "\(SmidviFormat.number(m.value, locale: l.locale)) tokens")
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }

            if !stats.teammates.isEmpty {
                Section(l.t("Actieve teamgenoten", "Active teammates")) {
                    ForEach(stats.teammates) { tm in
                        LabeledContent(tm.name, value: "\(SmidviFormat.number(tm.tokens, locale: l.locale)) tokens · \(tm.messages) \(l.t("berichten", "msgs"))")
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Profiel", "Profile"))
        .task {
            await store.loadSettings()
            let p = store.settings.profile
            displayName = p.display_name.isEmpty ? p.name : p.display_name
            bio = p.bio
            avatarFile = p.avatar_file
            shareEnabled = p.share_enabled
            if !p.avatar_file.isEmpty {
                avatarData = await store.downloadImageById(p.avatar_file)
            }
        }
        .onChange(of: photoItem) { _, item in
            guard let item else { return }
            Task {
                defer { photoItem = nil }
                if let data = try? await item.loadTransferable(type: Data.self),
                   let uploaded = try? await store.uploadAttachment(fileName: "avatar.jpg", data: data) {
                    avatarFile = uploaded.id
                    avatarData = data
                }
            }
        }
    }
}

private struct ActivityHeatmapView: View {
    let days: [ActivityDay]

    var body: some View {
        let peak = max(1, days.map(\.count).max() ?? 1)
        let recent = Array(days.suffix(140))
        let rows = Array(repeating: GridItem(.fixed(11), spacing: 4), count: 7)
        ScrollView(.horizontal, showsIndicators: false) {
            LazyHGrid(rows: rows, spacing: 4) {
                ForEach(recent) { day in
                    let intensity = day.count == 0 ? 0.0 : (0.25 + 0.75 * sqrt(Double(day.count) / Double(peak)))
                    RoundedRectangle(cornerRadius: 2, style: .continuous)
                        .fill(day.count == 0 ? SmidviPalette.surface2 : SmidviPalette.accent.opacity(intensity))
                        .frame(width: 11, height: 11)
                }
            }
        }
    }
}

// MARK: - 3. Preferences & Notifications

struct PreferencesSettingsView: View {
    @EnvironmentObject private var store: AppStore

    @State private var prefs: PersonalSettings = PersonalSettings()
    @State private var notify: NotificationPrefs = NotificationPrefs()
    @State private var pushToTalkText: String = ""
    @State private var wallpaperItem: PhotosPickerItem?
    @State private var saving: Bool = false

    private var l: L10n { store.l10n }
    private var codexAccounts: [Account] { store.accounts.filter { $0.service == .codex } }

    var body: some View {
        Form {
            Section(l.t("Gedrag en weergave", "Behaviour and display")) {
                Picker(l.t("Taal", "Language"), selection: $prefs.language) {
                    Text(l.t("Systeem", "System")).tag(LanguageChoice.system)
                    ForEach(AppLanguage.allCases) { lang in
                        Text(lang.label).tag(LanguageChoice(rawValue: lang.rawValue) ?? .en)
                    }
                }
                Picker(l.t("Thema", "Theme"), selection: $prefs.theme) {
                    Text(l.t("Systeem", "System")).tag(ThemeChoice.system)
                    Text(l.t("Donker", "Dark")).tag(ThemeChoice.dark)
                    Text(l.t("Licht", "Light")).tag(ThemeChoice.light)
                }
                Picker(l.t("Verzenden met", "Send with"), selection: $prefs.send_key) {
                    Text("Enter").tag(SendKey.enter)
                    Text("Ctrl / ⌘ + Enter").tag(SendKey.ctrlEnter)
                }
                Picker(l.t("Chats sorteren", "Sort chats"), selection: $prefs.chat_sort) {
                    Text(l.t("Ongelezen eerst", "Unread first")).tag(ChatSort.unreadFirst)
                    Text(l.t("Recente activiteit", "Recent activity")).tag(ChatSort.recent)
                    Text(l.t("Handmatig", "Manual")).tag(ChatSort.manual)
                }
                Toggle(l.t("Stappen uitgeklapt tonen", "Expand agent steps"), isOn: $prefs.show_steps).tint(SmidviPalette.accentFill)
                Toggle(l.t("Informatieve ACP-notities tonen", "Show informational ACP notices"), isOn: $prefs.show_acp_notices).tint(SmidviPalette.accentFill)
                Toggle(l.t("Compacte berichtacties", "Compact message actions"), isOn: $prefs.compact_messages).tint(SmidviPalette.accentFill)
                Toggle(l.t("Smidvi als bron vermelden", "Identify Smidvi as source"), isOn: $prefs.share_referrer).tint(SmidviPalette.accentFill)
            }
            .listRowBackground(SmidviPalette.raised)

            if prefs.chat_sort == .manual {
                Section(l.t("Handmatige volgorde", "Manual chat order")) {
                    NavigationLink(l.t("Volgorde aanpassen", "Reorder chats")) {
                        ManualChatOrderView()
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }

            Section(l.t("Tekst en kleur", "Text and colour")) {
                Picker(l.t("Jouw ballonnen", "Your bubbles"), selection: $prefs.bubble_style) {
                    Text(l.t("Vol", "Full")).tag(BubbleStyle.full)
                    Text(l.t("Tint", "Tint")).tag(BubbleStyle.tint)
                    Text(l.t("Uit", "Off")).tag(BubbleStyle.off)
                }
                Picker(l.t("Chatachtergrond", "Chat background"), selection: $prefs.chat_background) {
                    Text(l.t("Standaard", "Default")).tag("default")
                    Text(l.t("Zee", "Sea")).tag("sea")
                    Text(l.t("Koper", "Copper")).tag("amber")
                }
                Picker(l.t("Tekstdikte", "Font weight"), selection: $prefs.text_weight) {
                    Text(l.t("Licht", "Light")).tag(SizeChoice.small)
                    Text(l.t("Normaal", "Normal")).tag(SizeChoice.normal)
                    Text(l.t("Stevig", "Medium")).tag(SizeChoice.large)
                }
                Picker(l.t("Letterafstand", "Letter spacing"), selection: $prefs.letter_spacing) {
                    Text(l.t("Krap", "Tight")).tag(SpacingChoice.tight)
                    Text(l.t("Normaal", "Normal")).tag(SpacingChoice.normal)
                    Text(l.t("Ruim", "Wide")).tag(SpacingChoice.wide)
                }
                Picker(l.t("Tekstgrootte", "Text size"), selection: $prefs.chat_text_size) {
                    Text(l.t("Klein", "Small")).tag(SizeChoice.small)
                    Text(l.t("Normaal", "Normal")).tag(SizeChoice.normal)
                    Text(l.t("Groot", "Large")).tag(SizeChoice.large)
                }
                Picker(l.t("Regelafstand", "Line spacing"), selection: $prefs.chat_line_height) {
                    Text(l.t("Krap", "Tight")).tag(SpacingChoice.tight)
                    Text(l.t("Normaal", "Normal")).tag(SpacingChoice.normal)
                    Text(l.t("Ruim", "Wide")).tag(SpacingChoice.wide)
                }
                Picker(l.t("Chatbreedte", "Chat width"), selection: $prefs.chat_width) {
                    Text(l.t("Standaard", "Standard")).tag(WidthChoice.standard)
                    Text(l.t("Smal", "Narrow")).tag(WidthChoice.narrow)
                    Text(l.t("Breed", "Wide")).tag(WidthChoice.wide)
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Achtergrond en beweging", "Background and motion")) {
                PhotosPicker(selection: $wallpaperItem, matching: .images) {
                    Label(prefs.wallpaper_file.isEmpty ? l.t("Achtergrondafbeelding kiezen", "Choose wallpaper") : l.t("Achtergrond wijzigen", "Change wallpaper"), systemImage: "photo")
                        .foregroundStyle(SmidviPalette.accent)
                }
                if !prefs.wallpaper_file.isEmpty {
                    Button(l.t("Achtergrond wissen", "Clear wallpaper"), role: .destructive) {
                        prefs.wallpaper_file = ""
                    }
                }
                Toggle(l.t("Achtergrondvervaging", "Background blur"), isOn: $prefs.glass).tint(SmidviPalette.accentFill)
                Toggle(l.t("Bewegende agentgezichten", "Animated agent faces"), isOn: $prefs.moving_faces).tint(SmidviPalette.accentFill)
                Toggle(l.t("Pictogramanimaties", "Icon animations"), isOn: $prefs.pixel_animations).tint(SmidviPalette.accentFill)
                Toggle(l.t("Startanimatie", "Startup animation"), isOn: $prefs.start_animation).tint(SmidviPalette.accentFill)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Live spraak", "Live voice")) {
                TextField(l.t("Praattoets (bijv. Ctrl+Alt+V)", "Push to talk (e.g. Ctrl+Alt+V)"), text: $pushToTalkText)
                Toggle(l.t("Codex live spraak", "Codex live voice"), isOn: $prefs.live_codex).tint(SmidviPalette.accentFill)
                TextField(l.t("Codex model (leeg = automatisch)", "Codex model (blank = auto)"), text: $prefs.live_codex_model)
                    .textInputAutocapitalization(.never)
                Picker(l.t("Codex-account", "Codex account"), selection: $prefs.live_codex_account) {
                    Text(l.t("Automatisch", "Automatic")).tag("")
                    ForEach(codexAccounts) { a in Text(a.name).tag(a.id) }
                }
                Toggle(l.t("Gemini live spraak", "Gemini live voice"), isOn: $prefs.live_gemini).tint(SmidviPalette.accentFill)

                Button(l.t("Voorkeuren bewaren", "Save preferences")) {
                    savePreferences()
                }
                .fontWeight(.semibold)
                .foregroundStyle(SmidviPalette.accent)
                .disabled(saving)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Meldingen", "Notifications")) {
                Toggle(l.t("Proactieve controles", "Proactive checks"), isOn: $notify.proactivity).tint(SmidviPalette.accentFill)
                Toggle(l.t("Vragen", "Questions"), isOn: $notify.questions).tint(SmidviPalette.accentFill)
                Toggle(l.t("Goedkeuringen", "Approvals"), isOn: $notify.approvals).tint(SmidviPalette.accentFill)
                Toggle(l.t("Aanmeldverzoeken", "Sign-in requests"), isOn: $notify.signin_requests).tint(SmidviPalette.accentFill)
                Toggle(l.t("Browseroverdrachten", "Browser handoffs"), isOn: $notify.browser_handoffs).tint(SmidviPalette.accentFill)
                Toggle(l.t("Antwoorden op taken", "Task replies"), isOn: $notify.answers).tint(SmidviPalette.accentFill)
                Toggle(l.t("Fouten", "Failures"), isOn: $notify.failures).tint(SmidviPalette.accentFill)
                Toggle(l.t("Routineresultaten", "Routine results"), isOn: $notify.routine_results).tint(SmidviPalette.accentFill)
                Toggle(l.t("Threadantwoorden", "Thread replies"), isOn: $notify.thread_replies).tint(SmidviPalette.accentFill)
                Toggle(l.t("Alleen mijn agents", "Only my agents"), isOn: $notify.only_my_agents).tint(SmidviPalette.accentFill)
                Toggle(l.t("Gebruiksmetadata delen", "Share usage metadata"), isOn: $notify.share_usage_metadata).tint(SmidviPalette.accentFill)
                Toggle(l.t("Alleen bij afwezigheid", "Only when away"), isOn: $notify.away_only).tint(SmidviPalette.accentFill)
                Stepper(l.t("Weg na {0} s", "Away after {0} s", "\(notify.away_after_seconds)"),
                        value: $notify.away_after_seconds, in: 0...3600, step: 15)
                Picker(l.t("Geluid taak voltooid", "Task completed sound"), selection: $notify.task_sound) {
                    Text(l.t("Uit", "Off")).tag("none")
                    Text(l.t("Klassiek", "Classic")).tag("classic")
                    Text(l.t("Zacht", "Soft")).tag("soft")
                }
                Picker(l.t("Actiegeluiden", "Action sounds"), selection: $notify.action_sound) {
                    Text(l.t("Uit", "Off")).tag("none")
                    Text(l.t("Klassiek", "Classic")).tag("classic")
                    Text(l.t("Zacht", "Soft")).tag("soft")
                }

                DisclosureGroup(l.t("Gedempte uitzonderingen", "Muted exceptions")) {
                    muteToggle(target: "server", label: store.serverDisplayName)
                    ForEach(store.agents) { a in muteToggle(target: "agent:\(a.id)", label: a.name) }
                    ForEach(store.chats.filter { !$0.archived }) { c in muteToggle(target: "chat:\(c.id)", label: store.chatTitle(c)) }
                }

                Button(l.t("Meldingen bewaren", "Save notifications")) {
                    saving = true
                    Task {
                        defer { saving = false }
                        _ = await store.runAction(.saveNotificationPrefs(notify), successToast: l.t("Meldingen bewaard", "Notifications saved"))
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
        .navigationTitle(l.t("Voorkeuren", "Preferences"))
        .task {
            await store.loadSettings()
            await store.loadAccounts()
            prefs = store.settings.preferences
            prefs.language = store.selectedLanguage
            notify = store.settings.preferences.notifications
            pushToTalkText = prefs.push_to_talk.joined(separator: "+")
        }
        .onChange(of: wallpaperItem) { _, item in
            guard let item else { return }
            Task {
                defer { wallpaperItem = nil }
                if let data = try? await item.loadTransferable(type: Data.self),
                   let uploaded = try? await store.uploadAttachment(fileName: "wallpaper.jpg", data: data) {
                    prefs.wallpaper_file = uploaded.id
                }
            }
        }
    }

    private func muteToggle(target: String, label: String) -> some View {
        Toggle(label, isOn: Binding(
            get: { notify.exceptions.contains { $0.target == target && $0.mute } },
            set: { muted in
                notify.exceptions.removeAll { $0.target == target }
                if muted { notify.exceptions.append(NotificationException(target: target, mute: true)) }
            }
        ))
        .tint(SmidviPalette.accentFill)
    }

    private func savePreferences() {
        saving = true
        var toSave = prefs
        toSave.push_to_talk = pushToTalkText.split(separator: "+").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        toSave.notifications = notify
        Task {
            defer { saving = false }
            if await store.runAction(.savePreferences(toSave), successToast: l.t("Voorkeuren bewaard", "Preferences saved")) != nil {
                switch toSave.theme {
                case .system: store.theme = .system
                case .dark: store.theme = .dark
                case .light: store.theme = .light
                }
                store.useLanguage(toSave.language)
            }
        }
    }
}

private struct ManualChatOrderView: View {
    @EnvironmentObject private var store: AppStore
    private var l: L10n { store.l10n }

    var body: some View {
        List {
            ForEach([ChatKind.direct, .room, .thread], id: \.self) { kind in
                let items = store.sortedChats(kind: kind, archived: false)
                if !items.isEmpty {
                    Section(kind == .direct ? "Agents" : (kind == .room ? l.t("Kanalen", "Channels") : "Threads")) {
                        ForEach(items) { chat in
                            Text(store.chatTitle(chat))
                        }
                        .onMove { from, to in
                            var ids = items.map(\.id)
                            ids.move(fromOffsets: from, toOffset: to)
                            var combined = store.manualChatOrder.filter { !ids.contains($0) }
                            combined.append(contentsOf: ids)
                            store.manualChatOrder = combined
                        }
                    }
                    .listRowBackground(SmidviPalette.raised)
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .environment(\.editMode, .constant(.active))
        .navigationTitle(l.t("Handmatige volgorde", "Manual order"))
    }
}

// MARK: - 4. Proactivity

struct ProactivitySettingsView: View {
    @EnvironmentObject private var store: AppStore
    let onOpenChat: (String) -> Void

    @State private var p: ProactivitySettings = ProactivitySettings()
    @State private var sourcesText: String = ""
    @State private var serversText: String = ""
    @State private var busy: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        Form {
            Section(l.t("Lokale controle", "Local check")) {
                LabeledContent(l.t("Laatste controle", "Last check"), value: p.last_run.map { SmidviFormat.moment($0, timeZoneId: store.serverZone, locale: l.locale) } ?? l.t("Nog niet uitgevoerd", "Not run yet"))
                Button {
                    busy = true
                    Task {
                        defer { busy = false }
                        if case .proactive(let run) = await store.runAction(.runProactivity) {
                            if run.ran && !run.chat.isEmpty {
                                onOpenChat(run.chat)
                            } else {
                                store.showToast(run.reason.isEmpty ? l.t("Niet gestart", "Did not start") : run.reason, isError: !run.ran)
                            }
                        }
                    }
                } label: {
                    Label(l.t("Nu controleren", "Check now"), systemImage: "play.fill")
                        .foregroundStyle(SmidviPalette.accent)
                }
                .disabled(busy || !p.enabled)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Controle instellen", "Configure checks")) {
                Toggle(l.t("Proactiviteit inschakelen", "Enable proactive suggestions"), isOn: $p.enabled).tint(SmidviPalette.accentFill)
                Picker(l.t("Hoofdagent", "Primary agent"), selection: $p.primary_agent) {
                    Text(l.t("Automatisch", "Automatic")).tag("")
                    ForEach(store.agents) { a in Text(a.name).tag(a.id) }
                }
                Toggle(l.t("Deadlines", "Deadlines"), isOn: $p.deadlines).tint(SmidviPalette.accentFill)
                Toggle(l.t("Antwoorden", "Answers"), isOn: $p.answers).tint(SmidviPalette.accentFill)
                Toggle(l.t("Volgende stappen", "Next steps"), isOn: $p.next_steps).tint(SmidviPalette.accentFill)
                Toggle(l.t("Ideeën", "Ideas"), isOn: $p.ideas).tint(SmidviPalette.accentFill)
                Toggle(l.t("Lopende zaken", "Ongoing matters"), isOn: $p.ongoing).tint(SmidviPalette.accentFill)
                Toggle(l.t("Meldingen", "Notifications"), isOn: $p.notifications).tint(SmidviPalette.accentFill)
                Stepper(l.t("Interval: {0} min", "Interval: {0} min", "\(p.interval_minutes)"),
                        value: $p.interval_minutes, in: 0...10080, step: 15)

                VStack(alignment: .leading, spacing: 4) {
                    Text(l.t("Bronnen (één per regel)", "Sources (one per line)")).font(.caption).foregroundStyle(SmidviPalette.faint)
                    TextEditor(text: $sourcesText).frame(minHeight: 68)
                }
                VStack(alignment: .leading, spacing: 4) {
                    Text(l.t("Servers (één per regel)", "Servers (one per line)")).font(.caption).foregroundStyle(SmidviPalette.faint)
                    TextEditor(text: $serversText).frame(minHeight: 68)
                }

                Button(l.t("Bewaar", "Save")) {
                    busy = true
                    var toSave = p
                    toSave.sources = sourcesText.components(separatedBy: .newlines).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
                    toSave.servers = serversText.components(separatedBy: .newlines).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
                    Task {
                        defer { busy = false }
                        _ = await store.runAction(.saveProactivity(toSave), successToast: l.t("Bewaard", "Saved"))
                    }
                }
                .fontWeight(.semibold)
                .foregroundStyle(SmidviPalette.accent)
                .disabled(busy)
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Proactiviteit", "Proactivity"))
        .task {
            await store.loadSettings()
            p = store.settings.proactivity
            sourcesText = p.sources.joined(separator: "\n")
            serversText = p.servers.joined(separator: "\n")
        }
    }
}

// MARK: - 5. Keyboard Shortcuts

struct KeyboardSettingsView: View {
    @EnvironmentObject private var store: AppStore
    @State private var shortcuts: [Shortcut] = []
    @State private var saving: Bool = false

    private var l: L10n { store.l10n }
    private let defaults: [(action: String, nl: String, en: String, keys: String)] = [
        ("search", "Zoeken", "Search", "Ctrl+K"),
        ("new_room", "Nieuw kanaal", "New channel", "Ctrl+Shift+N"),
        ("settings", "Instellingen", "Settings", "Ctrl+,"),
        ("focus_input", "Naar invoerveld", "Focus message box", "Ctrl+L")
    ]

    var body: some View {
        Form {
            Section(l.t("Sneltoetsen (voor desktop en extern toetsenbord)", "Shortcuts (for desktop and external keyboard)")) {
                ForEach($shortcuts) { $item in
                    HStack {
                        Text(label(for: item.action))
                        Spacer()
                        TextField("Ctrl+K", text: $item.keys)
                            .multilineTextAlignment(.trailing)
                            .font(.system(.subheadline, design: .monospaced))
                            .frame(maxWidth: 140)
                    }
                }
                Button(l.t("Bewaar", "Save")) {
                    saving = true
                    Task {
                        defer { saving = false }
                        _ = await store.runAction(.saveShortcuts(shortcuts: shortcuts), successToast: l.t("Sneltoetsen bewaard", "Shortcuts saved"))
                    }
                }
                .fontWeight(.semibold)
                .foregroundStyle(SmidviPalette.accent)
                .disabled(saving)

                Button(l.t("Standaardtoetsen herstellen", "Restore defaults")) {
                    shortcuts = defaults.map { Shortcut(action: $0.action, keys: $0.keys) }
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Toetsenbord", "Keyboard"))
        .task {
            await store.loadSettings()
            if store.settings.shortcuts.isEmpty {
                shortcuts = defaults.map { Shortcut(action: $0.action, keys: $0.keys) }
            } else {
                shortcuts = store.settings.shortcuts
            }
        }
    }

    private func label(for action: String) -> String {
        if let found = defaults.first(where: { $0.action == action }) {
            return l.t(found.nl, found.en)
        }
        return action
    }
}

// MARK: - 6. Invitations

struct InvitationsSettingsView: View {
    @EnvironmentObject private var store: AppStore

    @State private var label: String = ""
    @State private var role: String = "viewer"
    @State private var hours: UInt32 = 24
    @State private var maxUses: UInt32 = 1
    @State private var busy: Bool = false
    @State private var issuedInvite: InviteMade?
    @State private var revealCode: Bool = false
    @State private var confirmRevoke: Invite?

    private var l: L10n { store.l10n }

    var body: some View {
        Form {
            Section(l.t("Uitnodiging maken", "Create invitation")) {
                Text(l.t("Een code geeft toegang tot een nieuw account zonder agents. Wijs daarna agents toe onder Leden.",
                         "A code creates an account without agents. Grant agent access under Members afterwards."))
                    .font(.caption)
                    .foregroundStyle(SmidviPalette.faint)
                TextField(l.t("Omschrijving", "Label"), text: $label)
                Picker(l.t("Rol", "Role"), selection: $role) {
                    Text(l.t("Alleen lezen", "Read only")).tag("viewer")
                    Text(l.t("Chatten", "Chat")).tag("member")
                }
                Stepper(l.t("Geldig: {0} uur", "Valid: {0} hours", "\(hours)"), value: $hours, in: 1...720)
                Stepper(l.t("Max. gebruik: {0}", "Max uses: {0}", "\(maxUses)"), value: $maxUses, in: 1...100)
                Button(l.t("Code maken", "Create code")) {
                    busy = true
                    Task {
                        defer { busy = false }
                        if case .inviteMade(let made) = await store.runAction(.createInvite(label: label.trimmingCharacters(in: .whitespaces), role: role, hours: hours, max_uses: maxUses)) {
                            label = ""
                            revealCode = false
                            issuedInvite = made
                            await store.loadSettings()
                        }
                    }
                }
                .fontWeight(.semibold)
                .foregroundStyle(SmidviPalette.accent)
                .disabled(busy || label.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Uitnodigingen", "Invitations")) {
                if store.settings.invites.isEmpty {
                    Text(l.t("Nog geen uitnodigingen.", "No invitations yet."))
                        .foregroundStyle(SmidviPalette.faint)
                } else {
                    ForEach(store.settings.invites) { inv in
                        let nowMs = Int64(Date().timeIntervalSince1970 * 1000)
                        let status: String? = inv.revoked
                            ? l.t("Ingetrokken", "Revoked")
                            : (inv.uses >= inv.max_uses ? l.t("Opgebruikt", "Used up") : (inv.until <= nowMs ? l.t("Verlopen", "Expired") : nil))
                        HStack {
                            VStack(alignment: .leading, spacing: 4) {
                                Text(inv.label).font(.body.weight(.medium))
                                Text("\(inv.role == "member" ? l.t("Chatten", "Chat") : l.t("Alleen lezen", "Read only")) · \(inv.uses)/\(inv.max_uses) · \(SmidviFormat.moment(inv.until, locale: l.locale))")
                                    .font(.caption)
                                    .foregroundStyle(SmidviPalette.faint)
                            }
                            Spacer()
                            if let status {
                                Text(status).font(.caption).foregroundStyle(SmidviPalette.faint)
                            } else {
                                Button(l.t("Intrekken", "Revoke"), role: .destructive) {
                                    confirmRevoke = inv
                                }
                                .font(.caption.weight(.semibold))
                            }
                        }
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Vrienden uitnodigen", "Invite friends"))
        .task { await store.loadSettings() }
        .sheet(item: Binding(
            get: { issuedInvite.map { InviteBox(made: $0) } },
            set: { if $0 == nil { issuedInvite = nil } }
        )) { box in
            NavigationStack {
                VStack(spacing: 16) {
                    Text(box.made.invite.label).font(.headline)
                    Text(l.t("Alleen nu zichtbaar. Deel de code privé. De ontvanger kiest op het inlogscherm Uitnodiging.",
                             "Visible once. Share privately. The recipient selects Invite on the sign-in screen."))
                        .font(.caption)
                        .foregroundStyle(SmidviPalette.soft)
                        .multilineTextAlignment(.center)
                    Text(revealCode ? box.made.code : String(repeating: "•", count: max(8, box.made.code.count)))
                        .font(.system(.title3, design: .monospaced).weight(.bold))
                        .padding(16)
                        .frame(maxWidth: .infinity)
                        .background(SmidviPalette.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                    HStack(spacing: 12) {
                        Button(revealCode ? l.t("Verbergen", "Hide") : l.t("Tonen", "Show")) {
                            revealCode.toggle()
                        }
                        .buttonStyle(.bordered)
                        Button(l.t("Code kopiëren", "Copy code")) {
                            UIPasteboard.general.string = box.made.code
                            store.showToast(l.t("Gekopieerd. Deel de code privé.", "Copied. Share privately."))
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(SmidviPalette.accentFill)
                    }
                    Spacer()
                }
                .padding(24)
                .background(SmidviPalette.bg.ignoresSafeArea())
                .navigationTitle(l.t("Uitnodigingscode", "Invitation code"))
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(l.t("Sluiten", "Close")) { issuedInvite = nil }
                    }
                }
            }
        }
        .confirmationDialog(
            l.t("Uitnodiging intrekken?", "Revoke this invitation?"),
            isPresented: Binding(get: { confirmRevoke != nil }, set: { if !$0 { confirmRevoke = nil } }),
            titleVisibility: .visible
        ) {
            if let inv = confirmRevoke {
                Button(l.t("Intrekken", "Revoke"), role: .destructive) {
                    Task {
                        if await store.runAction(.revokeInvite(id: inv.id), successToast: l.t("Ingetrokken", "Revoked")) != nil {
                            await store.loadSettings()
                        }
                    }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }
}

private struct InviteBox: Identifiable {
    let id = UUID()
    let made: InviteMade
}

// MARK: - 7. Billing & Local Usage

struct BillingSettingsView: View {
    @EnvironmentObject private var store: AppStore
    @State private var b: BillingSettings = BillingSettings()
    @State private var saving: Bool = false
    private var l: L10n { store.l10n }

    var body: some View {
        Form {
            Section(l.t("Lokaal verbruik", "Local usage")) {
                Text(l.t("Geen betaalverbinding of facturen.", "No payment connection or invoices."))
                    .font(.caption).foregroundStyle(SmidviPalette.faint)
                LabeledContent(l.t("Berichten", "Messages"), value: SmidviFormat.number(store.settings.stats.messages_total, locale: l.locale))
                LabeledContent(l.t("Tokens (schatting)", "Tokens (estimate)"), value: SmidviFormat.number(store.settings.stats.tokens_total, locale: l.locale))
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Lokale credits", "Local credits")) {
                Toggle(l.t("Credits gebruiken", "Use credits"), isOn: $b.credits_enabled).tint(SmidviPalette.accentFill)
                HStack {
                    Text(l.t("Tegoed", "Credit balance"))
                    Spacer()
                    TextField("0", value: $b.balance, format: .number)
                        .keyboardType(.numberPad)
                        .multilineTextAlignment(.trailing)
                        .frame(width: 100)
                }
                HStack {
                    Text(l.t("Eerst vragen boven", "Ask first above"))
                    Spacer()
                    TextField("50", value: $b.ask_above, format: .number)
                        .keyboardType(.numberPad)
                        .multilineTextAlignment(.trailing)
                        .frame(width: 100)
                }
                Button(l.t("Bewaar", "Save")) {
                    saving = true
                    Task {
                        defer { saving = false }
                        _ = await store.runAction(.saveBilling(b), successToast: l.t("Bewaard", "Saved"))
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
        .navigationTitle(l.t("Facturering", "Billing"))
        .task {
            await store.loadSettings()
            b = store.settings.billing.settings
        }
    }
}

// MARK: - 8. Devices & Security (Rights, Brains check, Sudo, Pair Device QR, Password, Push, Sign Out)

struct DevicesSecuritySettingsView: View {
    @EnvironmentObject private var store: AppStore

    @State private var confirmFullRights: Bool = false
    @State private var checkingBrains: Set<String> = []
    @State private var sudoPassword: String = ""
    @State private var oldPassword: String = ""
    @State private var newPassword: String = ""
    @State private var showPairSheet: Bool = false
    @State private var confirmSignOut: Bool = false
    @State private var busy: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        Form {
            Section(l.t("Systeemrechten", "System rights")) {
                Text(store.serverRights == .shielded
                     ? l.t("Afgeschermd: elke AI draait in een eigen computer.", "Shielded: each AI runs in its own computer.")
                     : (store.serverContainer
                        ? l.t("Volledige rechten in Docker: AI-programma's gebruiken bestanden en programma's binnen de container.",
                              "Full rights in Docker: AI programs use files and programs inside the container.")
                        : l.t("Volledige rechten: AI-programma's draaien met jouw rechten op de server.",
                              "Full rights: AI programs run with your rights on the server.")))
                    .font(.caption)
                    .foregroundStyle(SmidviPalette.soft)

                HStack(spacing: 12) {
                    Button(l.t("Afgeschermd", "Shielded")) {
                        Task { _ = await store.runAction(.setRights(mode: .shielded), successToast: l.t("Rechten veranderd.", "Rights changed.")) }
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(store.serverRights == .shielded ? SmidviPalette.accent : SmidviPalette.surface2)
                    .disabled(store.serverRights == .shielded)

                    Button(l.t("Volledige rechten", "Full rights")) {
                        confirmFullRights = true
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(store.serverRights == .full ? SmidviPalette.accent : SmidviPalette.surface2)
                    .disabled(store.serverRights == .full)
                }

                if store.serverRights == .full {
                    Toggle(isOn: Binding(
                        get: { store.serverPerAgent },
                        set: { on in Task { _ = await store.runAction(.setPerAgent(on: on), successToast: l.t("Rechten veranderd.", "Rights changed.")) } }
                    )) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(l.t("Elke agent een eigen computer", "A computer of its own for each agent"))
                            Text(l.t("Aan: elke agent werkt apart, met internet. Volledige rechten zet je daarna per agent aan. Hiervoor zijn Docker en smidvi boxes nodig.",
                                     "On: each agent works apart, with internet. You then turn on full rights per agent. This needs Docker and smidvi boxes."))
                                .font(.caption)
                                .foregroundStyle(SmidviPalette.faint)
                        }
                    }
                    .tint(SmidviPalette.accentFill)
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("AI-modellen controleren", "Check AI models")) {
                ForEach(store.brains) { brain in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(brain.name).font(.body.weight(.medium))
                            if !brain.problem.isEmpty {
                                Text(ServerWords.plain(brain.problem, l)).font(.caption).foregroundStyle(SmidviPalette.bad)
                            }
                        }
                        Spacer()
                        Button {
                            checkingBrains.insert(brain.id)
                            Task {
                                defer { checkingBrains.remove(brain.id) }
                                if let b = await store.probeBrain(id: brain.id, options: [:]) {
                                    store.showToast(b.problem.isEmpty ? "\(b.name): OK" : ServerWords.plain(b.problem, l), isError: !b.problem.isEmpty)
                                }
                            }
                        } label: {
                            if checkingBrains.contains(brain.id) {
                                ProgressView().controlSize(.small)
                            } else {
                                Text(l.t("Controleer", "Check"))
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(SmidviPalette.accent)
                            }
                        }
                        .disabled(checkingBrains.contains(brain.id))
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Sudo-wachtwoord", "Sudo password")) {
                Text(store.sudoSet
                     ? l.t("Er is een sudo-wachtwoord bewaard. Agents zien het nooit.", "A sudo password is stored. Agents never see it.")
                     : l.t("Nog geen sudo-wachtwoord bewaard.", "No sudo password stored yet."))
                    .font(.caption)
                    .foregroundStyle(SmidviPalette.faint)
                SecureField(l.t("Sudo-wachtwoord (wordt nooit meer getoond)", "Sudo password (never shown again)"), text: $sudoPassword)
                Button(l.t("Sudo-wachtwoord bewaren", "Save sudo password")) {
                    busy = true
                    Task {
                        defer { busy = false }
                        if await store.runAction(.setSudoPassword(password: sudoPassword), successToast: l.t("Sudo-wachtwoord bewaard.", "Sudo password saved.")) != nil {
                            sudoPassword = ""
                            store.sudoSet = true
                        }
                    }
                }
                .foregroundStyle(SmidviPalette.accent)
                .disabled(busy || sudoPassword.isEmpty)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Gekoppelde apparaten", "Paired devices")) {
                Button {
                    showPairSheet = true
                } label: {
                    Label(l.t("Ander apparaat koppelen (QR / code)", "Pair another device (QR / code)"), systemImage: "qrcode")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(SmidviPalette.accent)
                }

                ForEach(store.devices) { device in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(device.name).foregroundStyle(SmidviPalette.ink)
                            Text(device.this
                                 ? l.t("Dit apparaat", "This device")
                                 : "\(l.t("Laatst gebruikt", "Last used")) \(SmidviFormat.moment(device.seen, locale: l.locale))")
                                .font(.caption)
                                .foregroundStyle(device.this ? SmidviPalette.ok : SmidviPalette.faint)
                        }
                        Spacer()
                        if !device.this {
                            Button(l.t("Log uit", "Sign out"), role: .destructive) {
                                Task { await store.dropDevice(device.id) }
                            }
                            .font(.caption.weight(.semibold))
                        }
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Pushmeldingen (serverstatus)", "Push notifications (server state)")) {
                Text(l.t("Web Push-abonnementen werken via de webbrowser (Safari PWA). Serverinstellingen kun je hier bekijken en testen.",
                         "Web Push subscriptions run via the browser (Safari PWA). You can view and test server push settings here."))
                    .font(.caption)
                    .foregroundStyle(SmidviPalette.faint)
                Toggle(l.t("Pushmeldingen aan", "Push enabled"), isOn: Binding(
                    get: { store.pushState.enabled },
                    set: { on in
                        Task {
                            if case .pushState(let st) = await store.runAction(.setPushEnabled(on: on)) {
                                store.pushState = st
                            }
                        }
                    }
                ))
                .tint(SmidviPalette.accentFill)
                Toggle(l.t("Antwoordtekst in meldingen", "Reply text in notifications"), isOn: Binding(
                    get: { store.pushState.notify_text },
                    set: { on in
                        Task {
                            if case .pushState(let st) = await store.runAction(.setNotifyText(on: on)) {
                                store.pushState = st
                            }
                        }
                    }
                ))
                .tint(SmidviPalette.accentFill)
                if store.pushState.subscribed {
                    Button(l.t("Testmelding sturen", "Send test notification")) {
                        Task {
                            if case .pushResult(let r) = await store.runAction(.testPush) {
                                store.showToast(r.ok ? l.t("Testmelding verstuurd", "Test notification sent") : ServerWords.plain(r.problem, l), isError: !r.ok)
                            }
                        }
                    }
                    .foregroundStyle(SmidviPalette.accent)
                }
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Wachtwoord wijzigen", "Change password")) {
                Text(l.t("Minstens 10 tekens. Andere apparaten worden uitgelogd.", "At least 10 characters. Other devices will be signed out."))
                    .font(.caption)
                    .foregroundStyle(SmidviPalette.faint)
                SecureField(l.t("Huidig wachtwoord", "Current password"), text: $oldPassword)
                SecureField(l.t("Nieuw wachtwoord", "New password"), text: $newPassword)
                Button(l.t("Verander wachtwoord", "Change password")) {
                    busy = true
                    Task {
                        defer { busy = false }
                        if await store.runAction(.password(old: oldPassword, new: newPassword), successToast: l.t("Wachtwoord veranderd. Andere apparaten zijn uitgelogd.", "Password changed. Other devices were signed out.")) != nil {
                            oldPassword = ""
                            newPassword = ""
                            await store.loadDevices()
                        }
                    }
                }
                .foregroundStyle(SmidviPalette.accent)
                .disabled(busy || oldPassword.isEmpty || newPassword.count < 10)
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
        .navigationTitle(l.t("Apparaten en beveiliging", "Devices and security"))
        .task { await store.loadDevices() }
        .sheet(isPresented: $showPairSheet) {
            PairDeviceSheet()
        }
        .confirmationDialog(
            l.t("Zeker? AI-programma's krijgen dan jouw rechten op deze server.", "Sure? AI programs will get your rights on this server."),
            isPresented: $confirmFullRights,
            titleVisibility: .visible
        ) {
            Button(l.t("Volledige rechten aanzetten", "Enable full rights"), role: .destructive) {
                Task { _ = await store.runAction(.setRights(mode: .full), successToast: l.t("Rechten veranderd.", "Rights changed.")) }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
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

private struct PairDeviceSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    @State private var pairing: PairingInfo?
    @State private var joinedName: String = ""
    @State private var busy: Bool = false
    @State private var pollTask: Task<Void, Never>?

    private var l: L10n { store.l10n }
    private var origin: String { store.nearAddress.isEmpty ? store.baseURL : store.nearAddress }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 16) {
                    Text(l.t("Log in op een telefoon of computer zonder je wachtwoord te typen.",
                             "Sign in on a phone or computer without typing your password."))
                        .font(.subheadline)
                        .foregroundStyle(SmidviPalette.soft)
                        .multilineTextAlignment(.center)

                    if !joinedName.isEmpty {
                        Label("\(l.t("Gekoppeld:", "Paired:")) \(joinedName)", systemImage: "checkmark.circle.fill")
                            .font(.headline)
                            .foregroundStyle(SmidviPalette.ok)
                    }

                    if let p = pairing {
                        let link = "\(origin)/#pair=\(p.code)"
                        QRCodeImageView(text: link, size: 220)

                        VStack(spacing: 8) {
                            Text(origin)
                                .font(.caption)
                                .foregroundStyle(SmidviPalette.soft)
                            Text(p.code)
                                .font(.system(.title2, design: .monospaced).weight(.bold))
                                .foregroundStyle(SmidviPalette.ink)
                            Text("\(l.t("Werkt één keer, tot", "Works once, until")) \(SmidviFormat.clock(p.until))")
                                .font(.caption)
                                .foregroundStyle(SmidviPalette.faint)
                        }

                        HStack(spacing: 12) {
                            Button(l.t("Kopieer code", "Copy code")) {
                                UIPasteboard.general.string = p.code
                                store.showToast(l.t("Code gekopieerd", "Code copied"))
                            }
                            .buttonStyle(.bordered)

                            Button(l.t("Kopieer link", "Copy link")) {
                                UIPasteboard.general.string = link
                                store.showToast(l.t("Koppellink gekopieerd", "Pairing link copied"))
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(SmidviPalette.accentFill)
                        }
                    }

                    Button {
                        generateCode()
                    } label: {
                        HStack {
                            if busy { ProgressView() }
                            Text(pairing == nil ? l.t("Maak een koppelcode", "Make a pairing code") : l.t("Nieuwe code", "New code"))
                                .fontWeight(.semibold)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 12)
                        .background(pairing == nil ? SmidviPalette.main : SmidviPalette.surface2)
                        .foregroundStyle(pairing == nil ? SmidviPalette.onMain : SmidviPalette.ink)
                        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                    }
                    .disabled(busy)
                }
                .padding(24)
            }
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(l.t("Apparaat koppelen", "Pair a device"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Sluiten", "Close")) { dismiss() }
                }
            }
            .onDisappear { pollTask?.cancel() }
        }
    }

    private func generateCode() {
        busy = true
        joinedName = ""
        pollTask?.cancel()
        Task {
            defer { busy = false }
            await store.loadDevices()
            let knownIds = Set(store.devices.map(\.id))
            guard let info = await store.createPairingCode() else { return }
            pairing = info
            pollTask = Task {
                while !Task.isCancelled {
                    try? await Task.sleep(nanoseconds: 2_500_000_000)
                    guard !Task.isCancelled else { return }
                    await store.loadDevices()
                    if let newDev = store.devices.first(where: { !knownIds.contains($0.id) }) {
                        joinedName = newDev.name
                        pairing = nil
                        return
                    }
                    let nowMs = Int64(Date().timeIntervalSince1970 * 1000)
                    if nowMs >= info.until {
                        pairing = nil
                        store.showToast(l.t("De koppelcode is verlopen.", "The pairing code has expired."))
                        return
                    }
                }
            }
        }
    }
}
