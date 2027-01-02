// Complete AI Accounts management: Claude, Codex, Antigravity, OpenCode and Qwen (OAuth login & API key).

import SwiftUI
import UIKit

struct AccountsView: View {
    @EnvironmentObject private var store: AppStore
    let onOpenNewAgent: () -> Void

    @State private var addingService: AIService?
    @State private var editingAccount: Account?
    @State private var showServiceChooser: Bool = false
    @State private var confirmDelete: Account?

    private var l: L10n { store.l10n }

    var body: some View {
        List {
            Section {
                Text(l.t(
                    "Hier koppel je de AI's die je agents gebruiken, zoals Claude of Codex. Koppel je er meer van één dienst, dan kunnen agents ze samen als pool gebruiken.",
                    "Here you connect the AIs that your agents use, such as Claude or Codex. Connect more than one of a service and agents can use them together as a pool."
                ))
                .font(.footnote)
                .foregroundStyle(SmidviPalette.soft)

                Button {
                    showServiceChooser = true
                } label: {
                    Label(l.t("AI koppelen", "Connect an AI"), systemImage: "plus.circle.fill")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(SmidviPalette.accent)
                }
            }
            .listRowBackground(SmidviPalette.raised)

            if store.accounts.isEmpty {
                Section(l.t("Welke AI wil je koppelen?", "Which AI do you want to connect?")) {
                    ForEach(AIService.allCases) { service in
                        Button {
                            addingService = service
                        } label: {
                            HStack {
                                Text(service.title).foregroundStyle(SmidviPalette.ink)
                                Spacer()
                                Image(systemName: "chevron.right").font(.caption).foregroundStyle(SmidviPalette.faint)
                            }
                        }
                        .listRowBackground(SmidviPalette.raised)
                    }
                }
            } else {
                Section(l.t("Gekoppelde accounts", "Connected accounts")) {
                    ForEach(store.accounts) { account in
                        AccountRowView(
                            account: account,
                            onMakeAgent: {
                                store.preferredAccountForNewAgent = account.id
                                onOpenNewAgent()
                            },
                            onEdit: {
                                editingAccount = account
                            },
                            onDisconnect: {
                                confirmDelete = account
                            }
                        )
                        .listRowBackground(SmidviPalette.raised)
                    }
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("AI-accounts", "AI accounts"))
        .task { await store.loadAccounts() }
        .refreshable { await store.loadAccounts() }
        .confirmationDialog(
            l.t("Welke AI wil je koppelen?", "Which AI do you want to connect?"),
            isPresented: $showServiceChooser,
            titleVisibility: .visible
        ) {
            ForEach(AIService.allCases) { service in
                Button(service.title) { addingService = service }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
        .sheet(item: $addingService) { service in
            AddAccountSheet(service: service) {
                addingService = nil
            }
        }
        .sheet(item: $editingAccount) { acc in
            EditAccountSheet(account: acc) {
                editingAccount = nil
            }
        }
        .confirmationDialog(
            l.t("Account loskoppelen?", "Disconnect this account?"),
            isPresented: Binding(get: { confirmDelete != nil }, set: { if !$0 { confirmDelete = nil } }),
            titleVisibility: .visible
        ) {
            if let acc = confirmDelete {
                Button(l.t("Loskoppelen", "Disconnect"), role: .destructive) {
                    Task {
                        _ = await store.runAction(.deleteAccount(id: acc.id), successToast: l.t("Losgekoppeld", "Disconnected"))
                    }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }
}

private struct AccountRowView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.openURL) private var openURL

    let account: Account
    let onMakeAgent: () -> Void
    let onEdit: () -> Void
    let onDisconnect: () -> Void

    @State private var codeInput: String = ""
    @State private var renaming: Bool = false
    @State private var newName: String = ""
    @State private var busy: Bool = false

    private var l: L10n { store.l10n }
    private var isPendingLogin: Bool { account.status == .pending && account.kind == .login }
    private var isLoginProblem: Bool { account.status == .problem && account.kind == .login }
    private var usedByAgents: [String] {
        store.agents.filter { $0.account == account.id || ($0.account == AIChoice.poolToken && !account.paused && AIService.ofBrain($0.brain) == account.service) }.map(\.name)
    }

    /// The AI itself refused this login, so the word "connected" would be wrong.
    private var isRefused: Bool { account.status == .connected && account.isResting() && account.rest_why == "sign_in" }

    private var statusColor: Color {
        if isRefused { return SmidviPalette.warn }
        switch account.status {
        case .connected: return SmidviPalette.ok
        case .pending: return SmidviPalette.warn
        case .problem: return SmidviPalette.bad
        }
    }

    private var statusLabel: String {
        if isRefused { return l.t("Opnieuw inloggen nodig", "Needs to sign in again") }
        switch account.status {
        case .connected: return l.t("Verbonden", "Connected")
        case .pending: return l.t("Bezig met inloggen", "Logging in")
        case .problem: return l.t("Er is een probleem", "There is a problem")
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                if renaming {
                    TextField(l.t("Naam", "Name"), text: $newName)
                        .textFieldStyle(.roundedBorder)
                    Button(l.t("Bewaar", "Save")) {
                        Task {
                            busy = true
                            defer { busy = false }
                            let trimmed = newName.trimmingCharacters(in: .whitespacesAndNewlines)
                            if !trimmed.isEmpty,
                               await store.runAction(.renameAccount(id: account.id, name: trimmed), successToast: l.t("Naam aangepast", "Name changed")) != nil {
                                renaming = false
                            }
                        }
                    }
                    .disabled(busy)
                    Button(l.t("Annuleer", "Cancel")) { renaming = false }
                        .foregroundStyle(SmidviPalette.faint)
                } else {
                    Text(account.name).font(.headline)
                    Spacer()
                    HStack(spacing: 4) {
                        Circle().fill(statusColor).frame(width: 8, height: 8)
                        Text(statusLabel).font(.caption.weight(.medium)).foregroundStyle(statusColor)
                    }
                }
            }

            if account.name != account.service.title {
                Text(account.service.title).font(.caption).foregroundStyle(SmidviPalette.faint)
            }
            if account.kind == .key {
                Text(l.t("Sleutel bewaard in de kluis", "Key kept in the vault"))
                    .font(.caption).foregroundStyle(SmidviPalette.faint)
                if !account.provider.isEmpty { Text("\(l.t("Aanbieder", "Provider")): \(account.provider)").font(.caption2).foregroundStyle(SmidviPalette.faint) }
                if !account.base_url.isEmpty { Text("\(l.t("Eindpunt", "Endpoint")): \(account.base_url)").font(.caption2).foregroundStyle(SmidviPalette.faint) }
                if !account.model.isEmpty { Text("\(l.t("Standaardmodel", "Default model")): \(account.model)").font(.caption2).foregroundStyle(SmidviPalette.faint) }
                if !account.models.isEmpty {
                    let preview = account.models.prefix(4).joined(separator: ", ")
                    let extra = account.models.count > 4 ? " +\(account.models.count - 4)" : ""
                    Text("\(l.t("Modellen", "Models")) (\(account.models.count)): \(preview)\(extra)")
                        .font(.caption2).foregroundStyle(SmidviPalette.faint)
                }
            }
            if !account.problem.isEmpty {
                Text(ServerWords.plain(account.problem, l)).font(.caption).foregroundStyle(SmidviPalette.bad)
            }
            if !account.note.isEmpty {
                Text(SmidviHelpers.accountNote(account.note, l: l)).font(.caption).foregroundStyle(SmidviPalette.soft)
            }
            if account.status == .connected {
                Text(usedByAgents.isEmpty
                     ? l.t("Nog geen agent gebruikt dit account.", "No agent uses this account yet.")
                     : "\(l.t("Gebruikt door", "Used by")) \(usedByAgents.joined(separator: ", "))")
                    .font(.caption)
                    .foregroundStyle(SmidviPalette.faint)
                if account.paused { Text(l.t("Gepauzeerd in de pool", "Paused in the pool")).font(.caption).foregroundStyle(SmidviPalette.warn) }
                else if account.isResting(), let until = account.resting {
                    Text((account.rest_why == "limit" ? l.t("Limiet bereikt, weer te gebruiken vanaf ", "Limit reached, available again from ") : l.t("De pool slaat dit account over tot ", "The pool skips this account until ")) + SmidviFormat.moment(until, timeZoneId: store.serverZone, locale: l.locale))
                        .font(.caption).foregroundStyle(SmidviPalette.warn)
                }
                if !account.meters.isEmpty { MetersView(account: account) }
            }

            if !account.detail.isEmpty {
                if let url = SmidviHelpers.loginLink(in: account.detail) {
                    Button {
                        openURL(url)
                    } label: {
                        Label(l.t("Inlogpagina openen", "Open sign-in page"), systemImage: "safari")
                            .font(.subheadline.weight(.semibold))
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(SmidviPalette.accentFill)
                }
                if let code = SmidviHelpers.loginCode(in: account.detail) {
                    HStack {
                        Text(code)
                            .font(.system(.title3, design: .monospaced).weight(.bold))
                            .foregroundStyle(SmidviPalette.ink)
                        Spacer()
                        Button(l.t("Kopieer", "Copy")) {
                            UIPasteboard.general.string = code
                            store.showToast(l.t("Gekopieerd", "Copied"))
                        }
                        .buttonStyle(.bordered)
                    }
                    .padding(12)
                    .background(SmidviPalette.surface2)
                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                }
                if isPendingLogin && account.service.wantsCode {
                    VStack(alignment: .leading, spacing: 8) {
                        Text(l.t("Log in op de inlogpagina en plak daarna hier de code:",
                                 "Sign in on the sign-in page, then paste the code here:"))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.soft)
                        HStack {
                            TextField(l.t("Code uit de browser", "Code from browser"), text: $codeInput)
                                .textFieldStyle(.roundedBorder)
                                .autocorrectionDisabled()
                                .textInputAutocapitalization(.never)
                            Button(l.t("Verstuur", "Send")) {
                                Task {
                                    busy = true
                                    defer { busy = false }
                                    let val = codeInput.trimmingCharacters(in: .whitespacesAndNewlines)
                                    if !val.isEmpty, await store.runAction(.accountCode(id: account.id, code: val)) != nil {
                                        codeInput = ""
                                    }
                                }
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(SmidviPalette.accentFill)
                            .disabled(busy || codeInput.trimmingCharacters(in: .whitespaces).isEmpty)
                        }
                    }
                }
                DisclosureGroup(l.t("Ruwe uitvoer", "Raw output")) {
                    Text(account.detail)
                        .font(.system(.caption2, design: .monospaced))
                        .foregroundStyle(SmidviPalette.faint)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .font(.caption)
            }

            HStack(spacing: 12) {
                if isPendingLogin || isLoginProblem {
                    Button(l.t("Opnieuw", "Retry")) {
                        Task {
                            busy = true
                            defer { busy = false }
                            _ = await store.runAction(.retryAccount(id: account.id))
                        }
                    }
                    .disabled(busy)
                }
                if isPendingLogin {
                    Button(l.t("Annuleren", "Cancel"), role: .destructive) {
                        Task {
                            busy = true
                            defer { busy = false }
                            if await store.runAction(.cancelAccount(id: account.id)) != nil {
                                await store.loadAccounts()
                            }
                        }
                    }
                    .disabled(busy)
                } else {
                    if account.status == .connected && usedByAgents.isEmpty {
                        Button(l.t("Maak agent", "Make agent")) { onMakeAgent() }
                            .foregroundStyle(SmidviPalette.accent)
                    }
                    Button(l.t("Controleer", "Check")) { act(.checkAccount(id: account.id), l.t("Gecontroleerd", "Checked")) }
                        .disabled(busy)
                    if account.isResting() {
                        Button(l.t("Nu weer gebruiken", "Use it again now")) { act(.named("wake_account", Asks.Id(id: account.id))) }
                            .disabled(busy)
                    }
                    Spacer(minLength: 0)
                    if busy { ProgressView().controlSize(.small) }
                    Menu {
                        if account.status == .connected {
                            Button(l.t("Limieten lezen", "Read limits"), systemImage: "gauge") { act(.named("account_limits", Asks.Id(id: account.id))) }
                        }
                        if account.kind == .key { Button(l.t("Bewerken", "Edit"), systemImage: "slider.horizontal.3") { onEdit() } }
                        Button(l.t("Naam wijzigen", "Rename"), systemImage: "pencil") {
                            newName = account.name
                            renaming = true
                        }
                        Button(l.t("Loskoppelen", "Disconnect"), systemImage: "trash", role: .destructive) { onDisconnect() }
                    } label: {
                        Image(systemName: "ellipsis").font(.body).foregroundStyle(SmidviPalette.soft).frame(width: 44, height: 36).contentShape(Rectangle())
                    }
                    .accessibilityLabel(l.t("Meer voor ", "More for ") + account.name)
                }
            }
            .buttonStyle(.borderless)
            .font(.subheadline.weight(.medium))
        }
        .padding(.vertical, 8)
    }

    private func act(_ ask: AskPayload, _ done: String? = nil) {
        busy = true
        Task {
            _ = await store.runAction(ask, successToast: done)
            await store.loadAccounts()
            busy = false
        }
    }
}

private struct EndpointModelsSection: View {
    @EnvironmentObject private var store: AppStore

    let service: AIService
    let accountId: String?
    @Binding var apiKey: String
    @Binding var baseUrl: String
    @Binding var model: String
    @Binding var selectedModels: [String]
    @Binding var availableModels: [String]

    @State private var fetching: Bool = false
    @State private var fetchMessage: String = ""
    @State private var fetchError: Bool = false
    @State private var customModel: String = ""

    private var l: L10n { store.l10n }

    private var allModels: [String] {
        var pool: [String] = []
        for item in availableModels + selectedModels + (model.isEmpty ? [] : [model]) {
            let trimmed = item.trimmingCharacters(in: .whitespacesAndNewlines)
            if !trimmed.isEmpty && !pool.contains(trimmed) {
                pool.append(trimmed)
            }
        }
        return pool
    }

    var body: some View {
        Section(l.t("Endpoint en modellen", "Endpoint and models")) {
            TextField(service.endpointPlaceholder, text: $baseUrl)
                .keyboardType(.URL)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()

            Button {
                fetchModels()
            } label: {
                HStack {
                    if fetching { ProgressView().controlSize(.small) }
                    Text(fetching ? l.t("Modellen ophalen...", "Fetching models...") : l.t("Modellen ophalen", "Fetch models"))
                }
            }
            .foregroundStyle(SmidviPalette.accent)
            .disabled(fetching || baseUrl.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)

            if !fetchMessage.isEmpty {
                Text(fetchMessage)
                    .font(.caption)
                    .foregroundStyle(fetchError ? SmidviPalette.bad : SmidviPalette.soft)
            }

            if !allModels.isEmpty {
                HStack {
                    Button(l.t("Alles selecteren", "Select all")) {
                        selectedModels = Account.modelSelection(allModels, preferred: model, limit: 100)
                        if model.isEmpty, let first = selectedModels.first {
                            model = first
                        }
                    }
                    .font(.caption)
                    Spacer()
                    Button(l.t("Niets", "Clear")) {
                        selectedModels = []
                        model = ""
                    }
                    .font(.caption)
                    .foregroundStyle(SmidviPalette.faint)
                }
                .buttonStyle(.borderless)

                ForEach(allModels, id: \.self) { name in
                    let isSelected = selectedModels.contains(name)
                    Button {
                        toggleModel(name)
                    } label: {
                        HStack {
                            Image(systemName: isSelected ? "checkmark.circle.fill" : "circle")
                                .foregroundStyle(isSelected ? SmidviPalette.accent : SmidviPalette.faint)
                            Text(name).foregroundStyle(SmidviPalette.ink)
                            Spacer()
                        }
                    }
                    .disabled(!isSelected && selectedModels.count >= 100)
                }
            }

            HStack {
                TextField(l.t("Model handmatig toevoegen", "Add model manually"), text: $customModel)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                Button(l.t("Toevoegen", "Add")) {
                    addCustomModels()
                }
                .foregroundStyle(SmidviPalette.accent)
                .disabled(customModel.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }

            if !selectedModels.isEmpty {
                Picker(l.t("Standaardmodel", "Default model"), selection: $model) {
                    ForEach(selectedModels, id: \.self) { name in
                        Text(name).tag(name)
                    }
                }
            } else {
                TextField(l.t("Standaardmodel (bijv. qwen3-coder-plus)", "Default model (e.g. qwen3-coder-plus)"), text: $model)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
            }
        }
        .listRowBackground(SmidviPalette.raised)
    }

    private func toggleModel(_ name: String) {
        if let idx = selectedModels.firstIndex(of: name) {
            selectedModels.remove(at: idx)
        } else {
            selectedModels.append(name)
        }
        if !selectedModels.contains(model) {
            model = selectedModels.first ?? ""
        }
    }

    private func addCustomModels() {
        let parts = customModel
            .split(whereSeparator: { $0 == "," || $0 == "\n" })
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
        let preferred = model.trimmingCharacters(in: .whitespacesAndNewlines)
        let additions = (preferred.isEmpty ? [] : [preferred]) + parts
        guard Set(selectedModels + additions).count <= 100 else {
            store.showToast(l.t("Kies maximaal 100 modellen.", "Choose at most 100 models."), isError: true)
            return
        }
        for p in additions {
            if !availableModels.contains(p) { availableModels.append(p) }
            if !selectedModels.contains(p) { selectedModels.append(p) }
        }
        if preferred.isEmpty, let first = parts.first {
            model = first
        }
        customModel = ""
    }

    private func fetchModels() {
        let trimmedUrl = baseUrl.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedKey = apiKey.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmedKey.isEmpty && accountId == nil {
            fetchError = true
            fetchMessage = l.t("Vul eerst de API-sleutel in.", "Enter the API key first.")
            return
        }
        fetching = true
        fetchError = false
        fetchMessage = l.t("Modellen ophalen...", "Fetching models...")
        Task {
            defer { fetching = false }
            do {
                let found = try await store.fetchAccountModels(service: service, baseUrl: trimmedUrl, key: trimmedKey, accountId: accountId)
                if found.isEmpty {
                    fetchError = false
                    fetchMessage = l.t("Endpoint bereikbaar, maar er kwamen geen modellen terug. Voeg modellen handmatig toe.",
                                       "Endpoint reached, but no models were returned. Add models manually.")
                } else {
                    for m in found where !availableModels.contains(m) {
                        availableModels.append(m)
                    }
                    if selectedModels.isEmpty {
                        selectedModels = Account.modelSelection(found, preferred: model, limit: 12)
                    }
                    if model.isEmpty, let first = selectedModels.first {
                        model = first
                    }
                    fetchError = false
                    fetchMessage = l.t("{0} modellen opgehaald.", "Fetched {0} models.", "\(found.count)")
                }
            } catch {
                fetchError = true
                fetchMessage = error.localizedDescription
            }
        }
    }
}

private struct AddAccountSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    let service: AIService
    let onDone: () -> Void

    @State private var apiKey: String = ""
    @State private var baseUrl: String = ""
    @State private var model: String = ""
    @State private var selectedModels: [String] = []
    @State private var availableModels: [String] = []
    @State private var provider: String = "openai"
    @State private var busy: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            Form {
                if service.canLogin {
                    Section(l.t("Inloggen met account", "Sign in with account")) {
                        Text(l.t("Je logt in met je eigen account bij deze AI. Smidvi laat direct de inloglink en code zien.",
                                 "Sign in with your own account for this AI. Smidvi shows the sign-in link and code right away."))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.soft)
                        Button {
                            startLogin()
                        } label: {
                            HStack {
                                Spacer()
                                if busy { ProgressView().tint(SmidviPalette.onMain) }
                                Text(l.t("Inloggen starten", "Start sign-in")).fontWeight(.semibold)
                                Spacer()
                            }
                            .padding(.vertical, 8)
                        }
                        .listRowBackground(SmidviPalette.main)
                        .foregroundStyle(SmidviPalette.onMain)
                        .disabled(busy)
                    }
                }

                Section(service.canLogin ? l.t("Of gebruik een API-sleutel", "Or use an API key") : l.t("Koppelen met API-sleutel", "Connect with API key")) {
                    SecureField(l.t("Sleutel (wordt nooit meer getoond)", "Key (never shown again)"), text: $apiKey)
                    if service == .opencode {
                        Picker(l.t("Aanbieder", "Provider"), selection: $provider) {
                            ForEach(SmidviHelpers.openCodeProviders, id: \.id) { item in
                                Text(item.name).tag(item.id)
                            }
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                if service.hasEndpointConfig {
                    EndpointModelsSection(
                        service: service,
                        accountId: nil,
                        apiKey: $apiKey,
                        baseUrl: $baseUrl,
                        model: $model,
                        selectedModels: $selectedModels,
                        availableModels: $availableModels
                    )
                }

                Section {
                    Button(l.t("Sleutel bewaren", "Save key")) {
                        saveKey()
                    }
                    .foregroundStyle(SmidviPalette.accent)
                    .disabled(busy || apiKey.trimmingCharacters(in: .whitespaces).isEmpty)
                }
                .listRowBackground(SmidviPalette.raised)
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle("\(service.title) \(l.t("koppelen", "connect"))")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Annuleer", "Cancel")) { dismiss() }
                }
            }
        }
    }

    private func startLogin() {
        busy = true
        let name = SmidviHelpers.freeAccountName(existing: store.accounts, service: service)
        Task {
            defer { busy = false }
            if await store.runAction(.startAccountLogin(service: service, name: name), successToast: l.t("Login gestart", "Login started")) != nil {
                await store.loadAccounts()
                onDone()
            }
        }
    }

    private func saveKey() {
        let trimmedKey = apiKey.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedUrl = baseUrl.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedModel = model.trimmingCharacters(in: .whitespacesAndNewlines)
        if service == .qwen && (trimmedUrl.isEmpty || (trimmedModel.isEmpty && selectedModels.isEmpty)) {
            store.showToast(l.t("Vul voor Qwen een endpoint-URL en minstens een model in.", "Enter an endpoint URL and at least one model for Qwen."), isError: true)
            return
        }
        busy = true
        let name = SmidviHelpers.freeAccountName(existing: store.accounts, service: service)
        Task {
            defer { busy = false }
            if await store.runAction(.accountKey(service: service, name: name, key: trimmedKey, base_url: trimmedUrl, model: trimmedModel, models: selectedModels, provider: provider), successToast: l.t("Sleutel bewaard in de kluis", "Key kept in the vault")) != nil {
                await store.loadAccounts()
                onDone()
            }
        }
    }
}

private struct EditAccountSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    let account: Account
    let onDone: () -> Void

    @State private var apiKey: String = ""
    @State private var baseUrl: String = ""
    @State private var model: String = ""
    @State private var selectedModels: [String] = []
    @State private var availableModels: [String] = []
    @State private var provider: String = "openai"
    @State private var busy: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            Form {
                Section(l.t("API-sleutel", "API key")) {
                    SecureField(l.t("Nieuwe sleutel (leeg laten om huidige te bewaren)", "New key (leave blank to keep current)"), text: $apiKey)
                    if account.service == .opencode {
                        Picker(l.t("Aanbieder", "Provider"), selection: $provider) {
                            ForEach(SmidviHelpers.openCodeProviders, id: \.id) { item in
                                Text(item.name).tag(item.id)
                            }
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                if account.service.hasEndpointConfig {
                    EndpointModelsSection(
                        service: account.service,
                        accountId: account.id,
                        apiKey: $apiKey,
                        baseUrl: $baseUrl,
                        model: $model,
                        selectedModels: $selectedModels,
                        availableModels: $availableModels
                    )
                }

                Section {
                    Button(l.t("Bewaar wijzigingen", "Save changes")) {
                        saveChanges()
                    }
                    .foregroundStyle(SmidviPalette.accent)
                    .disabled(busy)
                }
                .listRowBackground(SmidviPalette.raised)
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(account.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Annuleer", "Cancel")) { dismiss() }
                }
            }
            .onAppear {
                baseUrl = account.base_url
                model = account.model
                selectedModels = account.models
                availableModels = account.models
                provider = account.provider.isEmpty ? "openai" : account.provider
            }
        }
    }

    private func saveChanges() {
        let trimmedKey = apiKey.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedUrl = baseUrl.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedModel = model.trimmingCharacters(in: .whitespacesAndNewlines)
        if account.service == .qwen && (trimmedUrl.isEmpty || (trimmedModel.isEmpty && selectedModels.isEmpty)) {
            store.showToast(l.t("Vul voor Qwen een endpoint-URL en minstens een model in.", "Enter an endpoint URL and at least one model for Qwen."), isError: true)
            return
        }
        busy = true
        Task {
            defer { busy = false }
            if await store.runAction(
                .updateAccountKey(id: account.id, key: trimmedKey, base_url: trimmedUrl, model: trimmedModel, models: selectedModels, provider: provider),
                successToast: l.t("Account bijgewerkt", "Account updated")
            ) != nil {
                await store.loadAccounts()
                onDone()
            }
        }
    }
}
