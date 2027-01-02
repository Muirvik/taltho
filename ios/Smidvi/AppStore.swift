// Main application state coordinating Smidvi auth, live WebSocket events, chats, workspace tools and all settings.

import Foundation
import SwiftUI
import UIKit

enum ConnectionStatus: Equatable {
    case signedOut
    case connecting
    case connected
    case reconnecting
}

/// Something that was written, but not taken by the server yet.
struct Letter: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let chat: String
    let text: String
    let files: [SmidviFile]
    /// Why the server did not want it. It then waits for the person.
    var problem: String?
}

/// Keeps what waits when the app closes. Only for the server it was written for.
struct OutboxFile {
    private struct Kept: Codable {
        let server: String
        let letters: [Letter]
    }
    var url = URL.applicationSupportDirectory.appending(path: "outbox.json")

    func load(server: String) -> [Letter] {
        guard let data = try? Data(contentsOf: url), let kept = try? JSONDecoder().decode(Kept.self, from: data), kept.server == server else { return [] }
        return kept.letters
    }

    func save(_ letters: [Letter], server: String) {
        guard !letters.isEmpty, let data = try? JSONEncoder().encode(Kept(server: server, letters: letters)) else {
            try? FileManager.default.removeItem(at: url)
            return
        }
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        // Closed while the phone was never unlocked, and never in a backup.
        try? data.write(to: url, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
        var place = url
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? place.setResourceValues(values)
    }
}

@MainActor
final class AppStore: ObservableObject {
    @Published var connection: ConnectionStatus = .signedOut
    @Published var baseURL: String = ""
    @Published var ownerName: String = ""
    @Published var serverVersion: String = ""
    @Published var serverZone: String = ""
    @Published var serverRights: RightsMode = .shielded
    @Published var serverPerAgent = false
    @Published var serverWorkspaceLimits = false
    @Published var serverContainer: Bool = false
    @Published var sudoSet: Bool = false
    @Published var nearAddress: String = ""
    @Published var maxUploadMB: UInt64 = 64
    @Published var currentMember: Member? = nil
    @Published var costs: [CostSlice] = []
    @Published var sidebar = SidebarMenu()
    @Published var people: UInt32 = 0
    /// Messages that wait for a connection, oldest first.
    @Published var outbox: [Letter] = [] {
        didSet { if outbox != oldValue { outboxFile.save(outbox, server: baseURL) } }
    }

    @Published var agents: [Agent] = []
    @Published var chats: [Chat] = []
    @Published var brains: [Brain] = []
    @Published var routines: [Routine] = []
    @Published var skills: [SkillInfo] = []
    @Published var skillProposals: [SkillProposal] = []
    @Published var accounts: [Account] = []
    @Published var sshServers: [SshServer] = []
    @Published var messagesByChat: [String: [ChatMessage]] = [:]
    @Published var hasMoreByChat: [String: Bool] = [:]
    @Published var questions: [Question] = []
    @Published var workingByChat: [String: Set<String>] = [:]
    @Published var waitingByChat: [String: Set<String>] = [:]
    @Published var devices: [DeviceInfo] = []
    @Published var pushState: PushState = PushState()
    @Published var settings: SettingsSnapshot = SettingsSnapshot()
    @Published var settingsLoaded: Bool = false

    @Published var errorMessage: String?
    @Published var toastMessage: String?
    @Published var toastIsError: Bool = false
    @Published var activeChatId: String?
    @Published var pendingPairingLink: String?
    @Published var requestedChatId: String?
    @Published var jumpTargetMessageId: String?
    @Published var preferredAccountForNewAgent: String = ""

    @Published var language: AppLanguage {
        didSet { UserDefaults.standard.set(language.rawValue, forKey: "smidvi.lang") }
    }
    @Published var theme: AppTheme {
        didSet { UserDefaults.standard.set(theme.rawValue, forKey: "smidvi.theme") }
    }
    @Published var manualChatOrder: [String] {
        didSet { UserDefaults.standard.set(manualChatOrder, forKey: "smidvi.chatOrder") }
    }

    var l10n: L10n { L10n(lang: language) }
    var isMember: Bool { currentMember != nil }
    var isViewer: Bool { currentMember?.role == "viewer" }
    var serverDisplayName: String {
        let n = settings.server.server_name.trimmingCharacters(in: .whitespacesAndNewlines)
        return n.isEmpty ? "Smidvi" : n
    }

    private let keychain = KeychainStore()
    private let outboxFile = OutboxFile()
    private var sending = false
    private let http = SmidviHTTPClient()
    private let socket = SmidviSocket()
    private var deviceKey: String = ""
    private var reconnectTask: Task<Void, Never>?
    private var toastTask: Task<Void, Never>?
    private var reconnectAttempt: Int = 0
    private var fileCache: [String: Data] = [:]
    private var loadedChats: Set<String> = []

    init() {
        let savedLang = UserDefaults.standard.string(forKey: "smidvi.lang").flatMap(AppLanguage.init(rawValue:))
        let defaultLang = AppLanguage.system
        self.language = savedLang ?? defaultLang
        let savedTheme = UserDefaults.standard.string(forKey: "smidvi.theme").flatMap(AppTheme.init(rawValue:))
        self.theme = savedTheme ?? .system
        self.manualChatOrder = UserDefaults.standard.stringArray(forKey: "smidvi.chatOrder") ?? []

        if let session = keychain.load() {
            self.baseURL = session.baseURL
            self.deviceKey = session.key
            self.outbox = outboxFile.load(server: session.baseURL)
            Task { await self.connectSocket() }
        }
    }

    var deviceLabel: String {
        let model = UIDevice.current.name.trimmingCharacters(in: .whitespacesAndNewlines)
        return model.isEmpty ? "Smidvi iPhone" : model
    }

    // MARK: - Toast & Helpers

    func showToast(_ message: String, isError: Bool = false) {
        toastTask?.cancel()
        toastMessage = message
        toastIsError = isError
        toastTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 3_200_000_000)
            guard !Task.isCancelled else { return }
            self?.toastMessage = nil
        }
    }

    func dismissToast() {
        toastTask?.cancel()
        toastMessage = nil
    }

    func agent(for id: String) -> Agent? {
        agents.first { $0.id == id }
    }

    func chat(for id: String) -> Chat? {
        chats.first { $0.id == id }
    }

    func brain(for id: String) -> Brain? {
        brains.first { $0.id == id }
    }

    func chatTitle(_ chat: Chat) -> String {
        let trimmed = chat.title.trimmingCharacters(in: .whitespacesAndNewlines)
        if !trimmed.isEmpty { return trimmed }
        if chat.kind == .thread { return l10n.t("Nieuwe thread", "New thread") }
        if let firstId = chat.members.first, let agent = agent(for: firstId) {
            return agent.name
        }
        return l10n.t("Gesprek", "Chat")
    }

    func isWorking(chatId: String) -> Bool {
        !(workingByChat[chatId]?.isEmpty ?? true)
    }

    func isAgentWorking(_ agentId: String) -> Bool {
        workingByChat.values.contains { $0.contains(agentId) }
    }

    func waitingAgents(for chatId: String) -> [Agent] {
        let ids = waitingByChat[chatId] ?? []
        return agents.filter { ids.contains($0.id) }
    }

    func reassignWaiting(chatId: String, from: String, to: String) async -> Chat? {
        do {
            let answer = try await askRaw(.reassign(chat: chatId, from: from, to: to))
            if case .chat(let target) = answer {
                upsertChat(target)
                return target
            }
            return nil
        } catch let err as SmidviError {
            showToast(err.localized(l10n), isError: true)
            return nil
        } catch {
            showToast(error.localizedDescription, isError: true)
            return nil
        }
    }

    func questions(for chatId: String) -> [Question] {
        questions.filter { $0.chat == chatId }
    }

    func delegationChat(for agent: Agent) -> Chat? {
        if let parent = agent.parent {
            guard let lead = self.agent(for: parent) else { return nil }
            return directChat(for: lead)
        }
        return directChat(for: agent)
    }

    func directChat(for agent: Agent) -> Chat? {
        chats.first { $0.kind == .direct && $0.members.first == agent.id && !$0.archived }
            ?? chats.first { $0.kind == .direct && $0.members.contains(agent.id) && !$0.archived }
    }

    func sortedChats(kind: ChatKind, archived: Bool, filter: String = "") -> [Chat] {
        let q = filter.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let sortMode = settings.preferences.chat_sort
        let rankMap = Dictionary(uniqueKeysWithValues: manualChatOrder.enumerated().map { ($1, $0) })

        return chats
            .filter { $0.kind == kind && $0.archived == archived }
            .filter { chat in
                guard !q.isEmpty else { return true }
                let memberNames = chat.members.compactMap { agent(for: $0)?.name.lowercased() }.joined(separator: " ")
                return chatTitle(chat).lowercased().contains(q)
                    || chat.last.lowercased().contains(q)
                    || memberNames.contains(q)
            }
            .sorted { lhs, rhs in
                switch sortMode {
                case .unreadFirst:
                    if (lhs.unread > 0) != (rhs.unread > 0) { return lhs.unread > 0 }
                    return lhs.at > rhs.at
                case .recent:
                    return lhs.at > rhs.at
                case .manual:
                    let li = rankMap[lhs.id] ?? Int.max
                    let ri = rankMap[rhs.id] ?? Int.max
                    if li != ri { return li < ri }
                    return lhs.at > rhs.at
                }
            }
    }

    func jumpToChat(_ chatId: String, messageId: String? = nil) {
        jumpTargetMessageId = messageId
        requestedChatId = chatId
    }

    // MARK: - Auth

    func checkServerHello(address: String) async throws -> HelloResponse {
        let cleanURL = PairingInput.normalizeAddress(address)
        guard !cleanURL.isEmpty else { throw SmidviError.invalidAddress }
        return try await http.hello(baseURL: cleanURL)
    }

    func signInWithPairing(address: String, code: String) async throws {
        errorMessage = nil
        let parsed = PairingInput.parse(address: address, code: code)
        guard !parsed.baseURL.isEmpty else { throw SmidviError.invalidAddress }
        guard !parsed.code.isEmpty else { throw SmidviError.serverFault(.badCode) }
        _ = try await http.hello(baseURL: parsed.baseURL)
        let key = try await http.pair(baseURL: parsed.baseURL, code: parsed.code, deviceName: deviceLabel)
        try persistSession(baseURL: parsed.baseURL, key: key)
        await connectSocket()
    }

    func signInWithPassword(address: String, username: String, password: String) async throws {
        errorMessage = nil
        let cleanURL = PairingInput.normalizeAddress(address)
        guard !cleanURL.isEmpty else { throw SmidviError.invalidAddress }
        _ = try await http.hello(baseURL: cleanURL)
        let key = try await http.login(
            baseURL: cleanURL,
            name: username.trimmingCharacters(in: .whitespacesAndNewlines),
            password: password,
            deviceName: deviceLabel
        )
        try persistSession(baseURL: cleanURL, key: key)
        await connectSocket()
    }

    func joinWithInvite(address: String, username: String, password: String, code: String) async throws {
        errorMessage = nil
        let cleanURL = PairingInput.normalizeAddress(address)
        guard !cleanURL.isEmpty else { throw SmidviError.invalidAddress }
        _ = try await http.hello(baseURL: cleanURL)
        let key = try await http.join(
            baseURL: cleanURL,
            name: username.trimmingCharacters(in: .whitespacesAndNewlines),
            password: password,
            code: code.trimmingCharacters(in: .whitespacesAndNewlines),
            deviceName: deviceLabel
        )
        try persistSession(baseURL: cleanURL, key: key)
        await connectSocket()
    }

    func setupServer(address: String, username: String, password: String, setupCode: String, rights: RightsMode) async throws {
        errorMessage = nil
        let cleanURL = PairingInput.normalizeAddress(address)
        guard !cleanURL.isEmpty else { throw SmidviError.invalidAddress }
        let key = try await http.setup(
            baseURL: cleanURL,
            name: username.trimmingCharacters(in: .whitespacesAndNewlines),
            password: password,
            code: setupCode.trimmingCharacters(in: .whitespacesAndNewlines),
            mode: rights,
            deviceName: deviceLabel
        )
        try persistSession(baseURL: cleanURL, key: key)
        await connectSocket()
    }

    func signOut() async {
        reconnectTask?.cancel()
        reconnectTask = nil
        let url = baseURL
        let key = deviceKey
        await socket.disconnect(notify: false)
        if !url.isEmpty && !key.isEmpty {
            await http.logout(baseURL: url, key: key)
        }
        clearLocalState()
    }

    private func persistSession(baseURL: String, key: String) throws {
        let session = SavedSession(baseURL: baseURL, key: key)
        try keychain.save(session)
        self.baseURL = baseURL
        self.deviceKey = key
    }

    private func clearLocalState() {
        costs = []
        sidebar = SidebarMenu()
        people = 0
        outbox = []
        keychain.clear()
        deviceKey = ""
        ownerName = ""
        serverVersion = ""
        serverZone = ""
        serverRights = .shielded
        serverPerAgent = false
        serverWorkspaceLimits = false
        serverContainer = false
        sudoSet = false
        nearAddress = ""
        currentMember = nil
        agents = []
        chats = []
        brains = []
        routines = []
        skills = []
        skillProposals = []
        accounts = []
        sshServers = []
        messagesByChat = [:]
        hasMoreByChat = [:]
        loadedChats.removeAll()
        questions = []
        workingByChat = [:]
        waitingByChat = [:]
        devices = []
        pushState = PushState()
        settings = SettingsSnapshot()
        settingsLoaded = false
        activeChatId = nil
        requestedChatId = nil
        jumpTargetMessageId = nil
        fileCache.removeAll()
        connection = .signedOut
    }

    // MARK: - Socket Lifecycle

    func connectSocket() async {
        guard !baseURL.isEmpty, !deviceKey.isEmpty else {
            connection = .signedOut
            return
        }
        reconnectTask?.cancel()
        connection = reconnectAttempt == 0 ? .connecting : .reconnecting
        do {
            try await socket.connect(
                baseURL: baseURL,
                key: deviceKey,
                onEvent: { [weak self] event in
                    await self?.applyEvent(event)
                },
                onDisconnect: { [weak self] revoked in
                    await self?.handleDisconnect(revoked: revoked)
                }
            )
            let answer = try await socket.ask(.start)
            if case .start(let start) = answer {
                applyStart(start)
                reconnectAttempt = 0
                connection = .connected
                errorMessage = nil
                if let openId = activeChatId {
                    await loadMessages(chatId: openId, before: nil)
                    _ = try? await socket.ask(.viewing(chat: openId))
                }
                Task { await self.loadInitialOwnerData() }
                Task { await self.sendWaiting() }
            } else {
                throw SmidviError.invalidResponse
            }
        } catch let err as SmidviError {
            if case .unauthorized = err {
                clearLocalState()
                errorMessage = err.localized(l10n)
                return
            }
            errorMessage = err.localized(l10n)
            scheduleReconnect()
        } catch {
            errorMessage = error.localizedDescription
            scheduleReconnect()
        }
    }

    private func loadInitialOwnerData() async {
        if let p = try? await askRaw(.pushState), case .pushState(let st) = p {
            pushState = st
        }
        guard !isMember else { return }
        async let sRes = try? askRaw(.settings)
        async let aRes = try? askRaw(.accounts)
        async let sshRes = try? askRaw(.sshServers)
        if case .settings(let s) = await sRes {
            applyServerSettings(s)
        }
        if case .accounts(let list) = await aRes {
            accounts = list
        }
        if case .sshServers(let list) = await sshRes {
            sshServers = list
        }
    }

    func refreshStart() async {
        guard connection == .connected else {
            await connectSocket()
            return
        }
        do {
            let answer = try await socket.ask(.start)
            if case .start(let start) = answer {
                applyStart(start)
            }
        } catch {
            await connectSocket()
        }
    }

    private func handleDisconnect(revoked: Bool) {
        if revoked {
            clearLocalState()
            errorMessage = SmidviError.unauthorized.localized(l10n)
            return
        }
        guard !deviceKey.isEmpty else {
            connection = .signedOut
            return
        }
        scheduleReconnect()
    }

    private func scheduleReconnect() {
        guard !deviceKey.isEmpty else { return }
        connection = .reconnecting
        reconnectAttempt = min(reconnectAttempt + 1, 6)
        let delaySeconds = min(Double(1 << (reconnectAttempt - 1)), 20.0)
        reconnectTask?.cancel()
        reconnectTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: UInt64(delaySeconds * 1_000_000_000))
            guard !Task.isCancelled else { return }
            await self?.connectSocket()
        }
    }

    private func applyStart(_ start: StartPayload) {
        ownerName = start.owner
        serverVersion = start.version
        serverZone = start.zone
        serverRights = start.rights
        serverPerAgent = start.per_agent
        serverWorkspaceLimits = start.workspace_limits
        serverContainer = start.container
        sudoSet = start.sudo_set
        nearAddress = start.near
        maxUploadMB = start.max_upload_mb
        currentMember = start.member
        costs = start.costs
        sidebar = start.menu
        people = start.people
        agents = start.agents
        chats = start.chats
        brains = start.brains
        routines = start.routines
        skills = start.skills
        skillProposals = start.skill_proposals
        questions = start.questions
        var working: [String: Set<String>] = [:]
        for pair in start.working where pair.count == 2 {
            working[pair[0], default: []].insert(pair[1])
        }
        workingByChat = working
        var waiting: [String: Set<String>] = [:]
        for pair in start.waiting where pair.count == 2 {
            waiting[pair[0], default: []].insert(pair[1])
        }
        waitingByChat = waiting
    }

    var selectedLanguage: LanguageChoice {
        if UserDefaults.standard.string(forKey: "smidvi.lang") == "system" { return .system }
        return LanguageChoice(rawValue: language.rawValue) ?? .en
    }

    func useLanguage(_ choice: LanguageChoice) {
        language = AppLanguage(rawValue: choice.rawValue) ?? .system
        UserDefaults.standard.set(choice.rawValue, forKey: "smidvi.lang")
    }

    func applyServerSettings(_ newSettings: SettingsSnapshot) {
        if !settingsLoaded && UserDefaults.standard.string(forKey: "smidvi.lang") == nil {
            useLanguage(newSettings.preferences.language)
        }
        settings = newSettings
        settingsLoaded = true
    }

    // MARK: - Generic WebSocket Ask

    func askRaw(_ payload: AskPayload) async throws -> AnswerPayload {
        try await socket.ask(payload)
    }

    func runAction(_ payload: AskPayload, successToast: String? = nil) async -> AnswerPayload? {
        do {
            let answer = try await socket.ask(payload)
            if case .settings(let s) = answer {
                applyServerSettings(s)
            }
            if let successToast {
                showToast(successToast)
            }
            return answer
        } catch let err as SmidviError {
            showToast(err.localized(l10n), isError: true)
            return nil
        } catch {
            showToast(error.localizedDescription, isError: true)
            return nil
        }
    }

    // MARK: - Chats & Messages

    func openChat(_ chatId: String) async {
        activeChatId = chatId
        if !loadedChats.contains(chatId) {
            await loadMessages(chatId: chatId, before: nil)
        }
        _ = try? await socket.ask(.viewing(chat: chatId))
        _ = try? await socket.ask(.read(chat: chatId))
    }

    func closeChat(_ chatId: String) async {
        if activeChatId == chatId {
            activeChatId = nil
            _ = try? await socket.ask(.viewing(chat: nil))
        }
    }

    func loadMessages(chatId: String, before: Int64?) async {
        do {
            let answer = try await socket.ask(.messages(chat: chatId, before: before))
            if case .messages(let page) = answer {
                hasMoreByChat[chatId] = page.more
                if before == nil {
                    messagesByChat[chatId] = page.list.sorted { $0.seq < $1.seq }
                    loadedChats.insert(chatId)
                } else {
                    var existing = messagesByChat[chatId] ?? []
                    let seenIds = Set(existing.map(\.id))
                    let older = page.list.filter { !seenIds.contains($0.id) }
                    existing.insert(contentsOf: older, at: 0)
                    messagesByChat[chatId] = existing.sorted { $0.seq < $1.seq }
                }
            }
        } catch let err as SmidviError {
            showToast(err.localized(l10n), isError: true)
        } catch {
            showToast(error.localizedDescription, isError: true)
        }
    }

    func sendMessage(chatId: String, text: String, files: [SmidviFile]) async -> Bool {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty || !files.isEmpty else { return false }
        let letter = Letter(id: UUID().uuidString.lowercased(), chat: chatId, text: trimmed, files: files)
        // Without a line it waits here. The id stays the same, so it never arrives twice.
        // Nothing overtakes what was written before it.
        guard connection == .connected, !outbox.contains(where: { $0.chat == chatId && $0.problem == nil }) else {
            outbox.append(letter)
            Task { await sendWaiting() }
            return true
        }
        do {
            _ = try await socket.ask(.send(id: letter.id, chat: chatId, text: trimmed, files: files))
            return true
        } catch SmidviError.serverFault(let fault) {
            showToast(SmidviError.serverFault(fault).localized(l10n), isError: true)
            return false
        } catch {
            outbox.append(letter)
            waitAndSend()
            return true
        }
    }

    private func sendWaiting() async {
        guard !sending, connection == .connected else { return }
        sending = true
        defer { sending = false }
        while let letter = outbox.first(where: { $0.problem == nil }) {
            do {
                _ = try await socket.ask(.send(id: letter.id, chat: letter.chat, text: letter.text, files: letter.files))
                outbox.removeAll { $0.id == letter.id }
            } catch SmidviError.serverFault(let fault) {
                // It stays, with the reason, so that no text is lost.
                let why = SmidviError.serverFault(fault).localized(l10n)
                if let at = outbox.firstIndex(where: { $0.id == letter.id }) { outbox[at].problem = why }
                showToast(why, isError: true)
            } catch {
                waitAndSend()
                return
            }
        }
    }

    /// The line may look fine while an answer did not come. A new connection also tries.
    private func waitAndSend() {
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(10))
            await self?.sendWaiting()
        }
    }

    func retryLetter(_ id: String) {
        guard let at = outbox.firstIndex(where: { $0.id == id }) else { return }
        outbox[at].problem = nil
        Task { await sendWaiting() }
    }

    /// The next moment that a routine starts by itself.
    var nextRoutine: Int64? { routines.filter(\.on).compactMap(\.next).min() }

    func stopChat(_ chatId: String) async {
        _ = try? await socket.ask(.stop(chat: chatId))
    }

    func decide(question: Question, choiceId: String?) async {
        if await runAction(.decide(question: question.id, choice: choiceId, lang: language.rawValue)) != nil {
            questions.removeAll { $0.id == question.id }
        }
    }

    func saveChat(_ chat: Chat) async -> Chat? {
        if case .chat(let saved) = await runAction(.saveChat(chat)) {
            upsertChat(saved)
            return saved
        }
        return nil
    }

    func createThread(from parentChat: Chat) async -> Chat? {
        let thread = Chat(
            id: "",
            kind: .thread,
            title: "",
            members: parentChat.members,
            parent: parentChat.id,
            options: parentChat.options
        )
        return await saveChat(thread)
    }

    func deleteChat(_ id: String) async -> Bool {
        if await runAction(.deleteChat(id: id), successToast: l10n.t("Gesprek verwijderd", "Chat deleted")) != nil {
            chats.removeAll { $0.id == id }
            messagesByChat.removeValue(forKey: id)
            loadedChats.remove(id)
            return true
        }
        return false
    }

    func searchMessages(_ text: String) async -> [FoundMessage] {
        guard text.trimmingCharacters(in: .whitespacesAndNewlines).count >= 2 else { return [] }
        if case .found(let list) = try? await askRaw(.search(text: text)) {
            return list
        }
        return []
    }

    func toggleMuteChat(_ chatId: String) async {
        let currentlyMuted = pushState.muted.contains(chatId)
        if case .pushState(let st) = await runAction(.muteChat(chat: chatId, muted: !currentlyMuted)) {
            pushState = st
        }
    }

    // MARK: - Agents & Brains

    func saveAgent(_ agent: Agent) async -> Agent? {
        if case .agent(let saved) = await runAction(.saveAgent(agent)) {
            upsertAgent(saved)
            await refreshStart()
            if saved.parent != agent.parent || saved.fallbacks != agent.fallbacks {
                showToast(l10n.t("Agent bewaard, maar de server heeft de hoofdagent of reservemodellen niet overgenomen. Controleer de serverversie.",
                                 "Agent saved, but the server did not retain the parent or backup models. Check the server version."), isError: true)
            } else {
                showToast(l10n.t("Agent bewaard", "Agent saved"))
            }
            return saved
        }
        return nil
    }

    func deleteAgent(_ id: String) async -> Bool {
        if await runAction(.deleteAgent(id: id), successToast: l10n.t("Agent verwijderd", "Agent deleted")) != nil {
            agents.removeAll { $0.id == id }
            return true
        }
        return false
    }

    func probeBrain(id: String, options: BrainOptions, account: String? = nil) async -> Brain? {
        if case .brain(let b) = try? await askRaw(.brain(id: id, options: options, account: account)) {
            if options.isEmpty && account == nil {
                upsertBrain(b)
            }
            return b
        }
        return nil
    }

    func fetchAccountModels(service: AIService, baseUrl: String, key: String, accountId: String?) async throws -> [String] {
        let answer = try await askRaw(.accountModels(service: service, base_url: baseUrl, key: key, account_id: accountId))
        if case .accountModels(let list) = answer {
            return list
        }
        return []
    }

    func loadComputer(agentId: String) async -> ComputerStatus? {
        if case .computer(let c) = try? await askRaw(.computer(agent: agentId)) { return c }
        return nil
    }

    func restartBox(agentId: String) async -> ComputerStatus? {
        if case .computer(let c) = await runAction(.boxRestart(agent: agentId), successToast: l10n.t("Opnieuw gestart", "Restarted")) {
            return c
        }
        return nil
    }

    func clearBox(agentId: String) async -> ComputerStatus? {
        if case .computer(let c) = await runAction(.boxClear(agent: agentId), successToast: l10n.t("Leeggemaakt", "Emptied")) {
            return c
        }
        return nil
    }

    // MARK: - Routines, Memory, Skills, Accounts, SSH, Vault, Files

    func saveRoutine(_ routine: Routine) async -> Routine? {
        if case .routine(let saved) = await runAction(.saveRoutine(routine), successToast: l10n.t("Routine bewaard", "Routine saved")) {
            upsertRoutine(saved)
            return saved
        }
        return nil
    }

    func deleteRoutine(_ id: String) async -> Bool {
        if await runAction(.deleteRoutine(id: id), successToast: l10n.t("Routine verwijderd", "Routine deleted")) != nil {
            routines.removeAll { $0.id == id }
            return true
        }
        return false
    }

    func runRoutine(_ id: String) async -> String? {
        if await runAction(.runRoutine(id: id), successToast: l10n.t("Routine gestart", "Routine started")) != nil {
            await refreshStart()
            return routines.first(where: { $0.id == id })?.chat
        }
        return nil
    }

    func renewRoutineHook(_ id: String) async -> Routine? {
        if await runAction(.renewHook(id: id), successToast: l10n.t("Nieuw adres aangemaakt", "New address created")) != nil {
            await refreshStart()
            return routines.first(where: { $0.id == id })
        }
        return nil
    }

    func loadMemories() async -> [MemoryItem] {
        if case .memories(let list) = try? await askRaw(.memories) {
            return list.sorted { $0.at > $1.at }
        }
        return []
    }

    func loadAccounts() async {
        if case .accounts(let list) = try? await askRaw(.accounts) {
            accounts = list
        }
    }

    func loadSkills() async {
        if case .skills(let list) = try? await askRaw(.skills) {
            skills = list
        }
    }

    func loadSshServers() async {
        if case .sshServers(let list) = try? await askRaw(.sshServers) {
            sshServers = list
        }
    }

    func loadSettings() async {
        guard !isMember else { return }
        if case .settings(let s) = try? await askRaw(.settings) {
            applyServerSettings(s)
        }
    }

    func loadDevices() async {
        if case .devices(let list) = try? await askRaw(.devices) {
            devices = list.sorted { lhs, rhs in
                if lhs.this != rhs.this { return lhs.this }
                return lhs.seen > rhs.seen
            }
        }
    }

    func dropDevice(_ id: String) async {
        if await runAction(.dropDevice(id: id), successToast: l10n.t("Apparaat uitgelogd", "Device signed out")) != nil {
            devices.removeAll { $0.id == id }
        }
    }

    func createPairingCode() async -> PairingInfo? {
        if case .pairing(let info) = await runAction(.pair) { return info }
        return nil
    }

    // MARK: - Files & Skill Import HTTP

    func uploadAttachment(fileName: String, data: Data, chatId: String? = nil) async throws -> SmidviFile {
        try await http.uploadFile(baseURL: baseURL, key: deviceKey, fileName: fileName, data: data, chatId: isMember ? chatId : nil)
    }

    func exportAttachment(_ file: SmidviFile, preview: Data?) async throws -> FileExport {
        let key = deviceKey
        guard !key.isEmpty else { throw SmidviError.unauthorized }
        let result = try await http.exportFile(baseURL: baseURL, key: key, file: file, preview: preview)
        guard key == deviceKey, !Task.isCancelled else {
            result.cleanup()
            throw CancellationError()
        }
        return result
    }

    func downloadAttachment(_ file: SmidviFile, maxBytes: Int? = nil) async throws -> Data {
        if maxBytes == nil, let cached = fileCache[file.id] { return cached }
        let data = try await http.downloadFile(baseURL: baseURL, key: deviceKey, file: file, maxBytes: maxBytes)
        if maxBytes == nil && data.count <= 8 * 1024 * 1024 {
            fileCache[file.id] = data
        }
        return data
    }

    func downloadImageById(_ fileId: String) async -> Data? {
        guard !fileId.isEmpty else { return nil }
        if let cached = fileCache[fileId] { return cached }
        if let data = try? await http.downloadFileById(baseURL: baseURL, key: deviceKey, fileId: fileId) {
            if data.count <= 8 * 1024 * 1024 { fileCache[fileId] = data }
            return data
        }
        return nil
    }

    func importSkillFile(kind: String, data: Data) async throws -> SkillPreview {
        try await http.importSkill(baseURL: baseURL, key: deviceKey, kind: kind, data: data)
    }

    // MARK: - Event Handling

    private func upsertAgent(_ agent: Agent) {
        if let idx = agents.firstIndex(where: { $0.id == agent.id }) { agents[idx] = agent }
        else { agents.append(agent) }
    }

    private func upsertChat(_ chat: Chat) {
        if let idx = chats.firstIndex(where: { $0.id == chat.id }) { chats[idx] = chat }
        else { chats.append(chat) }
    }

    private func upsertBrain(_ brain: Brain) {
        if let idx = brains.firstIndex(where: { $0.id == brain.id }) { brains[idx] = brain }
        else { brains.append(brain) }
    }

    private func upsertRoutine(_ routine: Routine) {
        if let idx = routines.firstIndex(where: { $0.id == routine.id }) { routines[idx] = routine }
        else { routines.append(routine) }
    }

    private func applyEvent(_ event: ServerEvent) {
        switch event {
        case .agent(let agent):
            upsertAgent(agent)
        case .agentGone(let id):
            agents.removeAll { $0.id == id }
        case .chat(let chat):
            upsertChat(chat)
        case .chatGone(let id):
            chats.removeAll { $0.id == id }
            messagesByChat.removeValue(forKey: id)
            loadedChats.remove(id)
        case .message(let msg):
            var list = messagesByChat[msg.chat] ?? []
            if let idx = list.firstIndex(where: { $0.id == msg.id }) {
                list[idx] = msg
            } else {
                list.append(msg)
                list.sort { $0.seq < $1.seq }
            }
            messagesByChat[msg.chat] = list
            if activeChatId == msg.chat {
                Task { _ = try? await socket.ask(.read(chat: msg.chat)) }
            }
        case .part(let chatId, let msgId, let at, let part):
            guard var list = messagesByChat[chatId],
                  let idx = list.firstIndex(where: { $0.id == msgId }) else { return }
            while list[idx].parts.count <= at {
                list[idx].parts.append(.text(""))
            }
            list[idx].parts[at] = part
            messagesByChat[chatId] = list
        case .more(let chatId, let msgId, let at, let from, let text):
            guard var list = messagesByChat[chatId],
                  let idx = list.firstIndex(where: { $0.id == msgId }),
                  at < list[idx].parts.count else {
                Task { await loadMessages(chatId: chatId, before: nil) }
                return
            }
            switch list[idx].parts[at] {
            case .text(let current):
                if let merged = StreamMerge.append(existing: current, from: from, chunk: text) {
                    list[idx].parts[at] = .text(merged)
                    messagesByChat[chatId] = list
                } else {
                    Task { await loadMessages(chatId: chatId, before: nil) }
                }
            case .thought(let current):
                if let merged = StreamMerge.append(existing: current, from: from, chunk: text) {
                    list[idx].parts[at] = .thought(merged)
                    messagesByChat[chatId] = list
                } else {
                    Task { await loadMessages(chatId: chatId, before: nil) }
                }
            default:
                break
            }
        case .working(let chatId, let agentId, let on):
            var set = workingByChat[chatId] ?? []
            if on { set.insert(agentId) } else { set.remove(agentId) }
            workingByChat[chatId] = set
        case .waiting(let chatId, let agentId, let on):
            var set = waitingByChat[chatId] ?? []
            if on { set.insert(agentId) } else { set.remove(agentId) }
            waitingByChat[chatId] = set
        case .question(let q):
            if let idx = questions.firstIndex(where: { $0.id == q.id }) { questions[idx] = q }
            else { questions.append(q) }
        case .questionGone(let id):
            questions.removeAll { $0.id == id }
        case .routine(let r):
            upsertRoutine(r)
        case .routineGone(let id):
            routines.removeAll { $0.id == id }
        case .brain(let b):
            upsertBrain(b)
        case .menu(let menu): sidebar = menu
        case .rights(let mode):
            serverRights = mode
        case .perAgent(let on):
            serverPerAgent = on
        case .account(let a):
            if let idx = accounts.firstIndex(where: { $0.id == a.id }) { accounts[idx] = a }
            else { accounts.append(a) }
        case .accountGone(let id):
            accounts.removeAll { $0.id == id }
        case .fileGone(let id):
            fileCache.removeValue(forKey: id)
        case .sshServer(let s):
            if let idx = sshServers.firstIndex(where: { $0.id == s.id }) { sshServers[idx] = s }
            else { sshServers.append(s) }
        case .sshServerGone(let id):
            sshServers.removeAll { $0.id == id }
        case .skill(let s):
            if let idx = skills.firstIndex(where: { $0.id == s.id }) { skills[idx] = s }
            else { skills.append(s) }
        case .skillGone(let id):
            skills.removeAll { $0.id == id }
        case .skillProposal(let p):
            if let idx = skillProposals.firstIndex(where: { $0.id == p.id }) { skillProposals[idx] = p }
            else { skillProposals.append(p) }
        case .skillProposalGone(let id):
            skillProposals.removeAll { $0.id == id }
        case .secret, .secretGone, .unknown:
            break
        }
    }
}
