// Complete WebSocket Ask/Answer/Event/Fault frames and shared domain helpers matching shared/src/lib.rs & web/src/*.

import Foundation

// MARK: - Fault

enum Fault: Codable, Equatable, Sendable {
    case gone
    case empty
    case tooLong
    case most(Int)
    case noBrain
    case wrongPassword
    case weakPassword
    case badCode
    case badTime
    case lastMember
    case tooMany
    case other(String)

    private enum CodingKeys: String, CodingKey { case most, other }

    init(from decoder: Decoder) throws {
        if let single = try? decoder.singleValueContainer(),
           let raw = try? single.decode(String.self) {
            switch raw {
            case "gone": self = .gone
            case "empty": self = .empty
            case "too_long": self = .tooLong
            case "no_brain": self = .noBrain
            case "wrong_password": self = .wrongPassword
            case "weak_password": self = .weakPassword
            case "bad_code": self = .badCode
            case "bad_time": self = .badTime
            case "last_member": self = .lastMember
            case "too_many": self = .tooMany
            default: self = .other(raw)
            }
            return
        }
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if let m = try c.decodeIfPresent(Int.self, forKey: .most) {
            self = .most(m)
        } else if let text = try c.decodeIfPresent(String.self, forKey: .other) {
            self = .other(text)
        } else {
            self = .other("unknown error")
        }
    }

    func encode(to encoder: Encoder) throws {
        switch self {
        case .gone: var s = encoder.singleValueContainer(); try s.encode("gone")
        case .empty: var s = encoder.singleValueContainer(); try s.encode("empty")
        case .tooLong: var s = encoder.singleValueContainer(); try s.encode("too_long")
        case .noBrain: var s = encoder.singleValueContainer(); try s.encode("no_brain")
        case .wrongPassword: var s = encoder.singleValueContainer(); try s.encode("wrong_password")
        case .weakPassword: var s = encoder.singleValueContainer(); try s.encode("weak_password")
        case .badCode: var s = encoder.singleValueContainer(); try s.encode("bad_code")
        case .badTime: var s = encoder.singleValueContainer(); try s.encode("bad_time")
        case .lastMember: var s = encoder.singleValueContainer(); try s.encode("last_member")
        case .tooMany: var s = encoder.singleValueContainer(); try s.encode("too_many")
        case .most(let n): var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(n, forKey: .most)
        case .other(let text): var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(text, forKey: .other)
        }
    }

    func message(_ l: L10n) -> String {
        switch self {
        case .gone: return l.t("Niet meer gevonden.", "No longer found.")
        case .empty: return l.t("Vul eerst iets in.", "Enter something first.")
        case .tooLong: return l.t("Te groot of te lang.", "Too large or too long.")
        case .most(let n): return l.t("Maximaal {0} tekens.", "At most {0} characters.", "\(n)")
        case .noBrain: return l.t("Deze agent heeft nog geen gekoppelde AI.", "This agent has no AI connected yet.")
        case .wrongPassword: return l.t("Naam of wachtwoord klopt niet.", "Name or password is not correct.")
        case .weakPassword: return l.t("Kies een sterker wachtwoord (minstens 10 tekens).", "Choose a stronger password (at least 10 characters).")
        case .badCode: return l.t("Code is ongeldig of verlopen.", "Code is invalid or expired.")
        case .badTime: return l.t("Ongeldige tijd.", "Invalid time.")
        case .lastMember: return l.t("Een gesprek heeft minstens één agent nodig.", "A chat needs at least one agent.")
        case .tooMany: return l.t("Te veel pogingen. Wacht even.", "Too many attempts. Wait a moment.")
        case .other(let text):
            return ServerWords.plain(text, l)
        }
    }
}

// MARK: - AnswerPayload

enum AnswerPayload: Decodable, Equatable, Sendable {
    case done
    case start(StartPayload)
    case messages(MessagesPage)
    case agent(Agent)
    case chat(Chat)
    case brain(Brain)
    case memories([MemoryItem])
    case routine(Routine)
    case found([FoundMessage])
    case devices([DeviceInfo])
    case pairing(PairingInfo)
    case computer(ComputerStatus)
    case accounts([Account])
    case account(Account)
    case accountModels([String])
    case files([FileEntry])
    case sshServers([SshServer])
    case sshServer(SshServer)
    case sshHostKey(SshHostKey)
    case sshAgentKey(SshAgentKey)
    case sshTest(String)
    case secrets([SecretInfo])
    case skills([SkillInfo])
    case skill(Skill)
    case library(LibraryResult)
    case skillPreview(SkillPreview)
    case agentLibrary([AgentOffer])
    case pushState(PushState)
    case pushResult(PushResult)
    case settings(SettingsSnapshot)
    case vaultItems([VaultItem])
    case vaultItem(VaultItem)
    case vaultImport(VaultImport)
    case totp(TotpCode)
    case roles([Role])
    case role(Role)
    case members([Member])
    case inviteMade(InviteMade)
    case audit(AuditPage)
    case storagePreview(StorageCleanupPreview)
    case storageCleanup(StorageCleanupResult)
    case providerCheck(ProviderCheck)
    case member(Member)
    case memoryReview(MemoryReview)
    case proactive(ProactiveRun)
    case speechStatus(SpeechStatus)
    case connections(ConnectionsView)
    case workflows(WorkflowsPage)
    case workflow(Workflow)
    case workflowRun(WorkflowRun)
    case mailAccounts([MailAccount])
    case mail(MailPage)
    case mailMessage(MailLetter)
    case unknown

    private enum CodingKeys: String, CodingKey {
        case start, messages, agent, chat, brain, memories, routine, found, devices, pairing
        case computer, accounts, account, files
        case accountModels = "account_models"
        case sshServers = "ssh_servers"
        case sshServer = "ssh_server"
        case sshHostKey = "ssh_host_key"
        case sshAgentKey = "ssh_agent_key"
        case sshTest = "ssh_test"
        case secrets, skills, skill, library
        case skillPreview = "skill_preview"
        case agentLibrary = "agent_library"
        case pushState = "push_state"
        case pushResult = "push_result"
        case settings
        case vaultItems = "vault_items"
        case vaultItem = "vault_item"
        case vaultImport = "vault_import"
        case totp, roles, role, members
        case inviteMade = "invite_made"
        case audit
        case storagePreview = "storage_preview"
        case storageCleanup = "storage_cleanup"
        case providerCheck = "provider_check"
        case member
        case memoryReview = "memory_review"
        case proactive
        case speechStatus = "speech_status"
        case connections, workflows, workflow, mail
        case workflowRun = "workflow_run"
        case mailAccounts = "mail_accounts"
        case mailMessage = "mail_message"
    }

    init(from decoder: Decoder) throws {
        if let single = try? decoder.singleValueContainer(),
           let raw = try? single.decode(String.self),
           raw == "done" {
            self = .done
            return
        }
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if let v = try c.decodeIfPresent(StartPayload.self, forKey: .start) { self = .start(v) }
        else if let v = try c.decodeIfPresent(MessagesPage.self, forKey: .messages) { self = .messages(v) }
        else if let v = try c.decodeIfPresent(Agent.self, forKey: .agent) { self = .agent(v) }
        else if let v = try c.decodeIfPresent(Chat.self, forKey: .chat) { self = .chat(v) }
        else if let v = try c.decodeIfPresent(Brain.self, forKey: .brain) { self = .brain(v) }
        else if let v = try c.decodeIfPresent([MemoryItem].self, forKey: .memories) { self = .memories(v) }
        else if let v = try c.decodeIfPresent(Routine.self, forKey: .routine) { self = .routine(v) }
        else if let v = try c.decodeIfPresent([FoundMessage].self, forKey: .found) { self = .found(v) }
        else if let v = try c.decodeIfPresent([DeviceInfo].self, forKey: .devices) { self = .devices(v) }
        else if let v = try c.decodeIfPresent(PairingInfo.self, forKey: .pairing) { self = .pairing(v) }
        else if let v = try c.decodeIfPresent(ComputerStatus.self, forKey: .computer) { self = .computer(v) }
        else if let v = try c.decodeIfPresent([Account].self, forKey: .accounts) { self = .accounts(v) }
        else if let v = try c.decodeIfPresent(Account.self, forKey: .account) { self = .account(v) }
        else if let v = try c.decodeIfPresent([String].self, forKey: .accountModels) { self = .accountModels(v) }
        else if let v = try c.decodeIfPresent([FileEntry].self, forKey: .files) { self = .files(v) }
        else if let v = try c.decodeIfPresent([SshServer].self, forKey: .sshServers) { self = .sshServers(v) }
        else if let v = try c.decodeIfPresent(SshServer.self, forKey: .sshServer) { self = .sshServer(v) }
        else if let v = try c.decodeIfPresent(SshHostKey.self, forKey: .sshHostKey) { self = .sshHostKey(v) }
        else if let v = try c.decodeIfPresent(SshAgentKey.self, forKey: .sshAgentKey) { self = .sshAgentKey(v) }
        else if let v = try c.decodeIfPresent(String.self, forKey: .sshTest) { self = .sshTest(v) }
        else if let v = try c.decodeIfPresent([SecretInfo].self, forKey: .secrets) { self = .secrets(v) }
        else if let v = try c.decodeIfPresent([SkillInfo].self, forKey: .skills) { self = .skills(v) }
        else if let v = try c.decodeIfPresent(Skill.self, forKey: .skill) { self = .skill(v) }
        else if let v = try c.decodeIfPresent(LibraryResult.self, forKey: .library) { self = .library(v) }
        else if let v = try c.decodeIfPresent(SkillPreview.self, forKey: .skillPreview) { self = .skillPreview(v) }
        else if let v = try c.decodeIfPresent([AgentOffer].self, forKey: .agentLibrary) { self = .agentLibrary(v) }
        else if let v = try c.decodeIfPresent(PushState.self, forKey: .pushState) { self = .pushState(v) }
        else if let v = try c.decodeIfPresent(PushResult.self, forKey: .pushResult) { self = .pushResult(v) }
        else if let v = try c.decodeIfPresent(SettingsSnapshot.self, forKey: .settings) { self = .settings(v) }
        else if let v = try c.decodeIfPresent([VaultItem].self, forKey: .vaultItems) { self = .vaultItems(v) }
        else if let v = try c.decodeIfPresent(VaultItem.self, forKey: .vaultItem) { self = .vaultItem(v) }
        else if let v = try c.decodeIfPresent(VaultImport.self, forKey: .vaultImport) { self = .vaultImport(v) }
        else if let v = try c.decodeIfPresent(TotpCode.self, forKey: .totp) { self = .totp(v) }
        else if let v = try c.decodeIfPresent([Role].self, forKey: .roles) { self = .roles(v) }
        else if let v = try c.decodeIfPresent(Role.self, forKey: .role) { self = .role(v) }
        else if let v = try c.decodeIfPresent([Member].self, forKey: .members) { self = .members(v) }
        else if let v = try c.decodeIfPresent(InviteMade.self, forKey: .inviteMade) { self = .inviteMade(v) }
        else if let v = try c.decodeIfPresent(AuditPage.self, forKey: .audit) { self = .audit(v) }
        else if let v = try c.decodeIfPresent(StorageCleanupPreview.self, forKey: .storagePreview) { self = .storagePreview(v) }
        else if let v = try c.decodeIfPresent(StorageCleanupResult.self, forKey: .storageCleanup) { self = .storageCleanup(v) }
        else if let v = try c.decodeIfPresent(ProviderCheck.self, forKey: .providerCheck) { self = .providerCheck(v) }
        else if let v = try c.decodeIfPresent(Member.self, forKey: .member) { self = .member(v) }
        else if let v = try c.decodeIfPresent(MemoryReview.self, forKey: .memoryReview) { self = .memoryReview(v) }
        else if let v = try c.decodeIfPresent(ProactiveRun.self, forKey: .proactive) { self = .proactive(v) }
        else if let v = try c.decodeIfPresent(SpeechStatus.self, forKey: .speechStatus) { self = .speechStatus(v) }
        else if let v = try c.decodeIfPresent(ConnectionsView.self, forKey: .connections) { self = .connections(v) }
        else if let v = try c.decodeIfPresent(WorkflowsPage.self, forKey: .workflows) { self = .workflows(v) }
        else if let v = try c.decodeIfPresent(Workflow.self, forKey: .workflow) { self = .workflow(v) }
        else if let v = try c.decodeIfPresent(WorkflowRun.self, forKey: .workflowRun) { self = .workflowRun(v) }
        else if let v = try c.decodeIfPresent([MailAccount].self, forKey: .mailAccounts) { self = .mailAccounts(v) }
        else if let v = try c.decodeIfPresent(MailPage.self, forKey: .mail) { self = .mail(v) }
        else if let v = try c.decodeIfPresent(MailLetter.self, forKey: .mailMessage) { self = .mailMessage(v) }
        else { self = .unknown }
    }
}

// MARK: - ServerEvent

enum ServerEvent: Decodable, Equatable, Sendable {
    case agent(Agent)
    case agentGone(id: String)
    case chat(Chat)
    case chatGone(id: String)
    case message(ChatMessage)
    case part(chat: String, message: String, at: Int, part: Part)
    case more(chat: String, message: String, at: Int, from: Int, text: String)
    case working(chat: String, agent: String, on: Bool)
    case waiting(chat: String, agent: String, on: Bool)
    case question(Question)
    case questionGone(id: String)
    case routine(Routine)
    case routineGone(id: String)
    case brain(Brain)
    case menu(SidebarMenu)
    case rights(mode: RightsMode)
    case perAgent(on: Bool)
    case account(Account)
    case accountGone(id: String)
    case fileGone(id: String)
    case sshServer(SshServer)
    case sshServerGone(id: String)
    case secret(SecretInfo)
    case secretGone(id: String)
    case skill(SkillInfo)
    case skillGone(id: String)
    case skillProposal(SkillProposal)
    case skillProposalGone(id: String)
    case unknown

    private enum CodingKeys: String, CodingKey {
        case agent, chat, message, part, more, working, waiting, question, routine, brain, menu, rights, account, secret, skill
        case agentGone = "agent_gone"
        case perAgent = "per_agent"
        case chatGone = "chat_gone"
        case questionGone = "question_gone"
        case routineGone = "routine_gone"
        case accountGone = "account_gone"
        case fileGone = "file_gone"
        case sshServer = "ssh_server"
        case sshServerGone = "ssh_server_gone"
        case secretGone = "secret_gone"
        case skillGone = "skill_gone"
        case skillProposal = "skill_proposal"
        case skillProposalGone = "skill_proposal_gone"
    }

    private struct IdOnly: Decodable { let id: String }
    private struct PartBody: Decodable { let chat: String; let message: String; let at: Int; let part: Part }
    private struct MoreBody: Decodable { let chat: String; let message: String; let at: Int; let from: Int; let text: String }
    private struct WorkingBody: Decodable { let chat: String; let agent: String; let on: Bool }
    private struct RightsBody: Decodable { let mode: RightsMode }
    private struct PerAgentEvent: Decodable { let on: Bool }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if let v = try c.decodeIfPresent(Agent.self, forKey: .agent) { self = .agent(v) }
        else if let v = try c.decodeIfPresent(IdOnly.self, forKey: .agentGone) { self = .agentGone(id: v.id) }
        else if let v = try c.decodeIfPresent(Chat.self, forKey: .chat) { self = .chat(v) }
        else if let v = try c.decodeIfPresent(IdOnly.self, forKey: .chatGone) { self = .chatGone(id: v.id) }
        else if let v = try c.decodeIfPresent(ChatMessage.self, forKey: .message) { self = .message(v) }
        else if let v = try c.decodeIfPresent(PartBody.self, forKey: .part) { self = .part(chat: v.chat, message: v.message, at: v.at, part: v.part) }
        else if let v = try c.decodeIfPresent(MoreBody.self, forKey: .more) { self = .more(chat: v.chat, message: v.message, at: v.at, from: v.from, text: v.text) }
        else if let v = try c.decodeIfPresent(WorkingBody.self, forKey: .working) { self = .working(chat: v.chat, agent: v.agent, on: v.on) }
        else if let v = try c.decodeIfPresent(WorkingBody.self, forKey: .waiting) { self = .waiting(chat: v.chat, agent: v.agent, on: v.on) }
        else if let v = try c.decodeIfPresent(Question.self, forKey: .question) { self = .question(v) }
        else if let v = try c.decodeIfPresent(IdOnly.self, forKey: .questionGone) { self = .questionGone(id: v.id) }
        else if let v = try c.decodeIfPresent(Routine.self, forKey: .routine) { self = .routine(v) }
        else if let v = try c.decodeIfPresent(IdOnly.self, forKey: .routineGone) { self = .routineGone(id: v.id) }
        else if let v = try c.decodeIfPresent(Brain.self, forKey: .brain) { self = .brain(v) }
        else if let v = try c.decodeIfPresent(SidebarMenu.self, forKey: .menu) { self = .menu(v) }
        else if let v = try c.decodeIfPresent(RightsBody.self, forKey: .rights) { self = .rights(mode: v.mode) }
        else if let v = try c.decodeIfPresent(PerAgentEvent.self, forKey: .perAgent) { self = .perAgent(on: v.on) }
        else if let v = try c.decodeIfPresent(Account.self, forKey: .account) { self = .account(v) }
        else if let v = try c.decodeIfPresent(IdOnly.self, forKey: .accountGone) { self = .accountGone(id: v.id) }
        else if let v = try c.decodeIfPresent(IdOnly.self, forKey: .fileGone) { self = .fileGone(id: v.id) }
        else if let v = try c.decodeIfPresent(SshServer.self, forKey: .sshServer) { self = .sshServer(v) }
        else if let v = try c.decodeIfPresent(IdOnly.self, forKey: .sshServerGone) { self = .sshServerGone(id: v.id) }
        else if let v = try c.decodeIfPresent(SecretInfo.self, forKey: .secret) { self = .secret(v) }
        else if let v = try c.decodeIfPresent(IdOnly.self, forKey: .secretGone) { self = .secretGone(id: v.id) }
        else if let v = try c.decodeIfPresent(SkillInfo.self, forKey: .skill) { self = .skill(v) }
        else if let v = try c.decodeIfPresent(IdOnly.self, forKey: .skillGone) { self = .skillGone(id: v.id) }
        else if let v = try c.decodeIfPresent(SkillProposal.self, forKey: .skillProposal) { self = .skillProposal(v) }
        else if let v = try c.decodeIfPresent(IdOnly.self, forKey: .skillProposalGone) { self = .skillProposalGone(id: v.id) }
        else { self = .unknown }
    }
}

enum SaidFrame: Decodable, Equatable, Sendable {
    case answer(id: UInt32, answer: AnswerPayload)
    case refused(id: UInt32, why: Fault)
    case event(ServerEvent)

    case invalidReply(id: UInt32)

    private enum CodingKeys: String, CodingKey { case answer, refused, event }
    private enum ReplyKeys: String, CodingKey { case id, answer, why }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        // Keep the request ID even when a newer server sends an incompatible payload.
        if c.contains(.answer) {
            let reply = try c.nestedContainer(keyedBy: ReplyKeys.self, forKey: .answer)
            let id = try reply.decode(UInt32.self, forKey: .id)
            guard let value = try? reply.decode(AnswerPayload.self, forKey: .answer), value != .unknown else {
                self = .invalidReply(id: id)
                return
            }
            self = .answer(id: id, answer: value)
        } else if c.contains(.refused) {
            let reply = try c.nestedContainer(keyedBy: ReplyKeys.self, forKey: .refused)
            let id = try reply.decode(UInt32.self, forKey: .id)
            guard let why = try? reply.decode(Fault.self, forKey: .why) else {
                self = .invalidReply(id: id)
                return
            }
            self = .refused(id: id, why: why)
        } else if let v = try c.decodeIfPresent(ServerEvent.self, forKey: .event) {
            self = .event(v)
        } else {
            self = .event(.unknown)
        }
    }
}

// MARK: - Complete AskPayload (All ~95 Ask variants from shared/src/lib.rs)

enum AskPayload: Encodable, Sendable {
    /// An ask by its name, with the fields it carries.
    case named(String, any Encodable & Sendable)
    case word(String)
    case start
    case messages(chat: String, before: Int64?)
    case send(id: String, chat: String, text: String, files: [SmidviFile])
    case stop(chat: String)
    case reassign(chat: String, from: String, to: String)
    case read(chat: String)
    case decide(question: String, choice: String?, lang: String)
    case saveAgent(Agent)
    case deleteAgent(id: String)
    case saveChat(Chat)
    case deleteChat(id: String)
    case brain(id: String, options: BrainOptions, account: String? = nil)
    case memories
    case saveMemory(MemoryItem)
    case deleteMemory(id: String)
    case saveRoutine(Routine)
    case deleteRoutine(id: String)
    case renewHook(id: String)
    case runRoutine(id: String)
    case search(text: String)
    case devices
    case pair
    case dropDevice(id: String)
    case password(old: String, new: String)
    case setRights(mode: RightsMode)
    case setPerAgent(on: Bool)
    case computer(agent: String)
    case boxRestart(agent: String)
    case boxClear(agent: String)
    case accounts
    case startAccountLogin(service: AIService, name: String)
    case accountKey(service: AIService, name: String, key: String, base_url: String, model: String, models: [String], provider: String)
    case updateAccountKey(id: String, key: String, base_url: String, model: String, models: [String], provider: String)
    case accountModels(service: AIService, base_url: String, key: String, account_id: String?)
    case retryAccount(id: String)
    case accountCode(id: String, code: String)
    case cancelAccount(id: String)
    case deleteAccount(id: String)
    case checkAccount(id: String)
    case renameAccount(id: String, name: String)
    case setSudoPassword(password: String)
    case files
    case deleteFile(id: String)
    case sshServers
    case saveSshServer(SshServer)
    case deleteSshServer(id: String)
    case sshHostKey(host: String, port: UInt16)
    case sshAgentKey(agent: String)
    case sshTest(id: String, agent: String)
    case secrets
    case saveSecret(id: String, name: String, value: String?, agents: [String])
    case deleteSecret(id: String)
    case skills
    case skill(id: String)
    case saveSkill(Skill)
    case deleteSkill(id: String)
    case skillLibrary(query: String, source: Int?)
    case skillLibraryPreview(index: Int)
    case agentLibrary
    case addLibraryAgent(id: String, brain: String)
    case keepProposal(id: String, accept: Bool)
    case pushState
    case setPushEnabled(on: Bool)
    case setNotifyText(on: Bool)
    case testPush
    case muteChat(chat: String, muted: Bool)
    case viewing(chat: String?)
    case settings
    case saveProfile(ProfileEdit)
    case saveMenu(SidebarMenu)
    case savePreferences(PersonalSettings)
    case saveShortcuts(shortcuts: [Shortcut])
    case saveNotificationPrefs(NotificationPrefs)
    case saveProactivity(ProactivitySettings)
    case saveServerGeneral(ServerGeneral)
    case saveProviderSettings(default_provider: String, default_model: String, default_effort: String, auto_discover_local: Bool, scan_hosts: [String])
    case refreshProviders
    case saveAcpAgent(AcpAgent)
    case deleteAcpAgent(id: String, confirm: Bool)
    case savePersonality(PersonalitySettings)
    case saveAgentDefaults(AgentDefaults)
    case setGeminiLiveKey(key: String)
    case clearGeminiLiveKey
    case saveMemorySettings(MemorySettings)
    case saveStorageSettings(StorageSettings)
    case remeasureStorage
    case saveUpdateSettings(UpdateSettings)
    case checkUpdates
    case saveExternalDesktop(ExternalDesktopSettings)
    case saveGoogleApps(GoogleAppsSettings)
    case saveBrowserProfile(BrowserProfile)
    case deleteBrowserProfile(id: String, confirm: Bool)
    case saveSite(Site)
    case deleteSite(id: String, confirm: Bool)
    case saveMcpAccess(McpAccessSettings)
    case saveExperimental(ExperimentalSettings)
    case createInvite(label: String, role: String, hours: UInt32, max_uses: UInt32)
    case revokeInvite(id: String)
    case saveBilling(BillingSettings)
    case vaultItems
    case vaultItem(id: String)
    case saveVaultItem(VaultItemInput)
    case deleteVaultItem(id: String, confirm: Bool)
    case importVaultCsv(csv: String, confirm: Bool)
    case vaultTotp(id: String)
    case roles
    case saveRole(Role)
    case deleteRole(id: String, confirm: Bool)
    case members
    case audit(query: String, action: String, before: Int64?, limit: UInt32)
    case previewStorageCleanup
    case applyStorageCleanup(preview_id: String, confirm: Bool)
    case checkProviderUpdates(id: String)
    case saveMember(MemberEdit)
    case deleteMember(id: String, confirm: Bool)
    case runProactivity
    case reviewMemories(agent: String)
    case speechStatus
    case connectionStatus

    private enum CodingKeys: String, CodingKey {
        case messages, send, stop, reassign, read, decide, brain, search, password, computer, skill, viewing, audit
        case saveAgent = "save_agent"
        case deleteAgent = "delete_agent"
        case saveChat = "save_chat"
        case deleteChat = "delete_chat"
        case saveMemory = "save_memory"
        case deleteMemory = "delete_memory"
        case saveRoutine = "save_routine"
        case deleteRoutine = "delete_routine"
        case renewHook = "renew_hook"
        case runRoutine = "run_routine"
        case dropDevice = "drop_device"
        case setRights = "set_rights"
        case setPerAgent = "set_per_agent"
        case boxRestart = "box_restart"
        case boxClear = "box_clear"
        case startAccountLogin = "start_account_login"
        case accountKey = "account_key"
        case updateAccountKey = "update_account_key"
        case accountModels = "account_models"
        case retryAccount = "retry_account"
        case accountCode = "account_code"
        case cancelAccount = "cancel_account"
        case deleteAccount = "delete_account"
        case checkAccount = "check_account"
        case renameAccount = "rename_account"
        case setSudoPassword = "set_sudo_password"
        case deleteFile = "delete_file"
        case saveSshServer = "save_ssh_server"
        case deleteSshServer = "delete_ssh_server"
        case sshHostKey = "ssh_host_key"
        case sshAgentKey = "ssh_agent_key"
        case sshTest = "ssh_test"
        case saveSecret = "save_secret"
        case deleteSecret = "delete_secret"
        case saveSkill = "save_skill"
        case deleteSkill = "delete_skill"
        case skillLibrary = "skill_library"
        case skillLibraryPreview = "skill_library_preview"
        case addLibraryAgent = "add_library_agent"
        case keepProposal = "keep_proposal"
        case setPushEnabled = "set_push_enabled"
        case setNotifyText = "set_notify_text"
        case muteChat = "mute_chat"
        case saveProfile = "save_profile"
        case saveMenu = "save_menu"
        case savePreferences = "save_preferences"
        case saveShortcuts = "save_shortcuts"
        case saveNotificationPrefs = "save_notification_prefs"
        case saveProactivity = "save_proactivity"
        case saveServerGeneral = "save_server_general"
        case saveProviderSettings = "save_provider_settings"
        case saveAcpAgent = "save_acp_agent"
        case deleteAcpAgent = "delete_acp_agent"
        case savePersonality = "save_personality"
        case saveAgentDefaults = "save_agent_defaults"
        case setGeminiLiveKey = "set_gemini_live_key"
        case saveMemorySettings = "save_memory_settings"
        case saveStorageSettings = "save_storage_settings"
        case saveUpdateSettings = "save_update_settings"
        case saveExternalDesktop = "save_external_desktop"
        case saveGoogleApps = "save_google_apps"
        case saveBrowserProfile = "save_browser_profile"
        case deleteBrowserProfile = "delete_browser_profile"
        case saveSite = "save_site"
        case deleteSite = "delete_site"
        case saveMcpAccess = "save_mcp_access"
        case saveExperimental = "save_experimental"
        case createInvite = "create_invite"
        case revokeInvite = "revoke_invite"
        case saveBilling = "save_billing"
        case vaultItem = "vault_item"
        case saveVaultItem = "save_vault_item"
        case deleteVaultItem = "delete_vault_item"
        case importVaultCsv = "import_vault_csv"
        case vaultTotp = "vault_totp"
        case saveRole = "save_role"
        case deleteRole = "delete_role"
        case applyStorageCleanup = "apply_storage_cleanup"
        case checkProviderUpdates = "check_provider_updates"
        case saveMember = "save_member"
        case deleteMember = "delete_member"
        case reviewMemories = "review_memories"
    }

    private struct MessagesBody: Encodable {
        let chat: String; let before: Int64?
        func encode(to encoder: Encoder) throws {
            var c = encoder.container(keyedBy: K.self)
            try c.encode(chat, forKey: .chat)
            try c.encode(before, forKey: .before)
        }
        enum K: String, CodingKey { case chat, before }
    }
    private struct SendBody: Encodable { let id: String; let chat: String; let text: String; let files: [SmidviFile] }
    private struct ChatBody: Encodable { let chat: String }
    private struct ReassignBody: Encodable { let chat: String; let from: String; let to: String }
    private struct DecideBody: Encodable {
        let question: String; let choice: String?; let lang: String
        func encode(to encoder: Encoder) throws {
            var c = encoder.container(keyedBy: K.self)
            try c.encode(question, forKey: .question)
            try c.encode(choice, forKey: .choice)
            try c.encode(lang, forKey: .lang)
        }
        enum K: String, CodingKey { case question, choice, lang }
    }
    private struct IdBody: Encodable { let id: String }
    private struct IdConfirmBody: Encodable { let id: String; let confirm: Bool }
    private struct BrainBody: Encodable { let id: String; let options: BrainOptions; let account: String? }
    private struct TextBody: Encodable { let text: String }
    private struct PasswordBody: Encodable { let old: String; let new: String }
    private struct RightsBody: Encodable { let mode: RightsMode }
    private struct OnBody: Encodable { let on: Bool }
    private struct AgentBody: Encodable { let agent: String }
    private struct StartLoginBody: Encodable { let service: AIService; let name: String }
    private struct AccountKeyBody: Encodable { let service: AIService; let name: String; let key: String; let base_url: String; let model: String; let models: [String]; let provider: String }
    private struct UpdateAccountKeyBody: Encodable { let id: String; let key: String; let base_url: String; let model: String; let models: [String]; let provider: String }
    private struct AccountModelsBody: Encodable { let service: AIService; let base_url: String; let key: String; let account_id: String? }
    private struct AccountCodeBody: Encodable { let id: String; let code: String }
    private struct RenameBody: Encodable { let id: String; let name: String }
    private struct SudoBody: Encodable { let password: String }
    private struct HostPortBody: Encodable { let host: String; let port: UInt16 }
    private struct SshTestBody: Encodable { let id: String; let agent: String }
    private struct SaveSecretBody: Encodable { let id: String; let name: String; let value: String?; let agents: [String] }
    private struct LibraryAgentBody: Encodable {
        let id: String; let brain: String
    }
    private struct SkillLibraryBody: Encodable {
        let query: String; let source: Int?
        func encode(to encoder: Encoder) throws {
            var c = encoder.container(keyedBy: K.self)
            try c.encode(query, forKey: .query)
            try c.encode(source, forKey: .source)
        }
        enum K: String, CodingKey { case query, source }
    }
    private struct IndexBody: Encodable { let index: Int }
    private struct KeepProposalBody: Encodable { let id: String; let accept: Bool }
    private struct MuteChatBody: Encodable { let chat: String; let muted: Bool }
    private struct ViewingBody: Encodable {
        let chat: String?
        func encode(to encoder: Encoder) throws {
            var c = encoder.container(keyedBy: K.self)
            try c.encode(chat, forKey: .chat)
        }
        enum K: String, CodingKey { case chat }
    }
    private struct ShortcutsBody: Encodable { let shortcuts: [Shortcut] }
    private struct ProviderSettingsBody: Encodable {
        let default_provider: String; let default_model: String; let default_effort: String
        let auto_discover_local: Bool; let scan_hosts: [String]
    }
    private struct KeyBody: Encodable { let key: String }
    private struct CreateInviteBody: Encodable { let label: String; let role: String; let hours: UInt32; let max_uses: UInt32 }
    private struct CsvBody: Encodable { let csv: String; let confirm: Bool }
    private struct AuditBody: Encodable {
        let query: String; let action: String; let before: Int64?; let limit: UInt32
        func encode(to encoder: Encoder) throws {
            var c = encoder.container(keyedBy: K.self)
            try c.encode(query, forKey: .query)
            try c.encode(action, forKey: .action)
            try c.encode(before, forKey: .before)
            try c.encode(limit, forKey: .limit)
        }
        enum K: String, CodingKey { case query, action, before, limit }
    }
    private struct ApplyCleanupBody: Encodable { let preview_id: String; let confirm: Bool }

    func encode(to encoder: Encoder) throws {
        func unit(_ s: String) throws { var c = encoder.singleValueContainer(); try c.encode(s) }
        switch self {
        case .word(let name): try unit(name)
        case .named(let name, let body):
            var c = encoder.container(keyedBy: AnyKey.self)
            try body.encode(to: c.superEncoder(forKey: AnyKey(name)))
        case .start: try unit("start")
        case .memories: try unit("memories")
        case .devices: try unit("devices")
        case .pair: try unit("pair")
        case .accounts: try unit("accounts")
        case .files: try unit("files")
        case .sshServers: try unit("ssh_servers")
        case .secrets: try unit("secrets")
        case .skills: try unit("skills")
        case .pushState: try unit("push_state")
        case .testPush: try unit("test_push")
        case .agentLibrary: try unit("agent_library")
        case .addLibraryAgent(let id, let brain):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(LibraryAgentBody(id: id, brain: brain), forKey: .addLibraryAgent)
        case .settings: try unit("settings")
        case .refreshProviders: try unit("refresh_providers")
        case .clearGeminiLiveKey: try unit("clear_gemini_live_key")
        case .remeasureStorage: try unit("remeasure_storage")
        case .checkUpdates: try unit("check_updates")
        case .vaultItems: try unit("vault_items")
        case .roles: try unit("roles")
        case .members: try unit("members")
        case .previewStorageCleanup: try unit("preview_storage_cleanup")
        case .runProactivity: try unit("run_proactivity")
        case .speechStatus: try unit("speech_status")
        case .connectionStatus: try unit("connection_status")

        case .messages(let chat, let before):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(MessagesBody(chat: chat, before: before), forKey: .messages)
        case .send(let id, let chat, let text, let files):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(SendBody(id: id, chat: chat, text: text, files: files), forKey: .send)
        case .stop(let chat):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(ChatBody(chat: chat), forKey: .stop)
        case .reassign(let chat, let from, let to):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(ReassignBody(chat: chat, from: from, to: to), forKey: .reassign)
        case .read(let chat):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(ChatBody(chat: chat), forKey: .read)
        case .decide(let q, let ch, let lang):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(DecideBody(question: q, choice: ch, lang: lang), forKey: .decide)
        case .saveAgent(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveAgent)
        case .deleteAgent(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .deleteAgent)
        case .saveChat(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveChat)
        case .deleteChat(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .deleteChat)
        case .brain(let id, let options, let account):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(BrainBody(id: id, options: options, account: account), forKey: .brain)
        case .saveMemory(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveMemory)
        case .deleteMemory(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .deleteMemory)
        case .saveRoutine(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveRoutine)
        case .deleteRoutine(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .deleteRoutine)
        case .renewHook(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .renewHook)
        case .runRoutine(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .runRoutine)
        case .search(let text):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(TextBody(text: text), forKey: .search)
        case .dropDevice(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .dropDevice)
        case .password(let old, let new):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(PasswordBody(old: old, new: new), forKey: .password)
        case .setRights(let mode):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(RightsBody(mode: mode), forKey: .setRights)
        case .setPerAgent(let on):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(OnBody(on: on), forKey: .setPerAgent)
        case .computer(let agent):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(AgentBody(agent: agent), forKey: .computer)
        case .boxRestart(let agent):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(AgentBody(agent: agent), forKey: .boxRestart)
        case .boxClear(let agent):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(AgentBody(agent: agent), forKey: .boxClear)
        case .startAccountLogin(let service, let name):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(StartLoginBody(service: service, name: name), forKey: .startAccountLogin)
        case .accountKey(let service, let name, let key, let base_url, let model, let models, let provider):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(AccountKeyBody(service: service, name: name, key: key, base_url: base_url, model: model, models: models, provider: provider), forKey: .accountKey)
        case .updateAccountKey(let id, let key, let base_url, let model, let models, let provider):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(UpdateAccountKeyBody(id: id, key: key, base_url: base_url, model: model, models: models, provider: provider), forKey: .updateAccountKey)
        case .accountModels(let service, let base_url, let key, let account_id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(AccountModelsBody(service: service, base_url: base_url, key: key, account_id: account_id), forKey: .accountModels)
        case .retryAccount(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .retryAccount)
        case .accountCode(let id, let code):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(AccountCodeBody(id: id, code: code), forKey: .accountCode)
        case .cancelAccount(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .cancelAccount)
        case .deleteAccount(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .deleteAccount)
        case .checkAccount(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .checkAccount)
        case .renameAccount(let id, let name):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(RenameBody(id: id, name: name), forKey: .renameAccount)
        case .setSudoPassword(let password):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(SudoBody(password: password), forKey: .setSudoPassword)
        case .deleteFile(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .deleteFile)
        case .saveSshServer(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveSshServer)
        case .deleteSshServer(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .deleteSshServer)
        case .sshHostKey(let host, let port):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(HostPortBody(host: host, port: port), forKey: .sshHostKey)
        case .sshAgentKey(let agent):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(AgentBody(agent: agent), forKey: .sshAgentKey)
        case .sshTest(let id, let agent):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(SshTestBody(id: id, agent: agent), forKey: .sshTest)
        case .saveSecret(let id, let name, let value, let agents):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(SaveSecretBody(id: id, name: name, value: value, agents: agents), forKey: .saveSecret)
        case .deleteSecret(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .deleteSecret)
        case .skill(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .skill)
        case .saveSkill(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveSkill)
        case .deleteSkill(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .deleteSkill)
        case .skillLibrary(let query, let source):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(SkillLibraryBody(query: query, source: source), forKey: .skillLibrary)
        case .skillLibraryPreview(let index):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IndexBody(index: index), forKey: .skillLibraryPreview)
        case .keepProposal(let id, let accept):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(KeepProposalBody(id: id, accept: accept), forKey: .keepProposal)
        case .setPushEnabled(let on):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(OnBody(on: on), forKey: .setPushEnabled)
        case .setNotifyText(let on):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(OnBody(on: on), forKey: .setNotifyText)
        case .muteChat(let chat, let muted):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(MuteChatBody(chat: chat, muted: muted), forKey: .muteChat)
        case .viewing(let chat):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(ViewingBody(chat: chat), forKey: .viewing)
        case .saveProfile(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveProfile)
        case .saveMenu(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveMenu)
        case .savePreferences(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .savePreferences)
        case .saveShortcuts(let shortcuts):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(ShortcutsBody(shortcuts: shortcuts), forKey: .saveShortcuts)
        case .saveNotificationPrefs(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveNotificationPrefs)
        case .saveProactivity(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveProactivity)
        case .saveServerGeneral(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveServerGeneral)
        case .saveProviderSettings(let dp, let dm, let de, let ad, let sh):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(ProviderSettingsBody(default_provider: dp, default_model: dm, default_effort: de, auto_discover_local: ad, scan_hosts: sh), forKey: .saveProviderSettings)
        case .saveAcpAgent(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveAcpAgent)
        case .deleteAcpAgent(let id, let confirm):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdConfirmBody(id: id, confirm: confirm), forKey: .deleteAcpAgent)
        case .savePersonality(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .savePersonality)
        case .saveAgentDefaults(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveAgentDefaults)
        case .setGeminiLiveKey(let key):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(KeyBody(key: key), forKey: .setGeminiLiveKey)
        case .saveMemorySettings(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveMemorySettings)
        case .saveStorageSettings(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveStorageSettings)
        case .saveUpdateSettings(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveUpdateSettings)
        case .saveExternalDesktop(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveExternalDesktop)
        case .saveGoogleApps(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveGoogleApps)
        case .saveBrowserProfile(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveBrowserProfile)
        case .deleteBrowserProfile(let id, let confirm):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdConfirmBody(id: id, confirm: confirm), forKey: .deleteBrowserProfile)
        case .saveSite(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveSite)
        case .deleteSite(let id, let confirm):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdConfirmBody(id: id, confirm: confirm), forKey: .deleteSite)
        case .saveMcpAccess(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveMcpAccess)
        case .saveExperimental(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveExperimental)
        case .createInvite(let label, let role, let hours, let max_uses):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(CreateInviteBody(label: label, role: role, hours: hours, max_uses: max_uses), forKey: .createInvite)
        case .revokeInvite(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .revokeInvite)
        case .saveBilling(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveBilling)
        case .vaultItem(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .vaultItem)
        case .saveVaultItem(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveVaultItem)
        case .deleteVaultItem(let id, let confirm):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdConfirmBody(id: id, confirm: confirm), forKey: .deleteVaultItem)
        case .importVaultCsv(let csv, let confirm):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(CsvBody(csv: csv, confirm: confirm), forKey: .importVaultCsv)
        case .vaultTotp(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .vaultTotp)
        case .saveRole(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveRole)
        case .deleteRole(let id, let confirm):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdConfirmBody(id: id, confirm: confirm), forKey: .deleteRole)
        case .audit(let query, let action, let before, let limit):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(AuditBody(query: query, action: action, before: before, limit: limit), forKey: .audit)
        case .applyStorageCleanup(let preview_id, let confirm):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(ApplyCleanupBody(preview_id: preview_id, confirm: confirm), forKey: .applyStorageCleanup)
        case .checkProviderUpdates(let id):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdBody(id: id), forKey: .checkProviderUpdates)
        case .saveMember(let v):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(v, forKey: .saveMember)
        case .deleteMember(let id, let confirm):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(IdConfirmBody(id: id, confirm: confirm), forKey: .deleteMember)
        case .reviewMemories(let agent):
            var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(AgentBody(agent: agent), forKey: .reviewMemories)
        }
    }
}

struct AnyKey: CodingKey {
    let stringValue: String
    var intValue: Int? { nil }
    init(_ name: String) { stringValue = name }
    init?(stringValue: String) { self.stringValue = stringValue }
    init?(intValue: Int) { nil }
}

struct CallFrame: Encodable, Sendable {
    let id: UInt32
    let ask: AskPayload
}

// MARK: - Pairing, StreamMerge & Domain Helpers

struct PairingInput: Equatable, Sendable {
    let baseURL: String
    let code: String

    static func parse(address rawAddress: String, code rawCode: String = "") -> PairingInput {
        let trimmed = rawAddress.trimmingCharacters(in: .whitespacesAndNewlines)
        var addressPart = trimmed
        var extractedCode = ""
        if let range = trimmed.range(of: "#pair=", options: .caseInsensitive) {
            addressPart = String(trimmed[..<range.lowerBound])
            let fragment = String(trimmed[range.upperBound...])
            extractedCode = fragment.split(separator: "&").first.map(String.init) ?? fragment
        }
        let chosenCode = cleanCode(extractedCode.isEmpty ? rawCode : extractedCode)
        let normalizedURL = normalizeAddress(addressPart)
        return PairingInput(baseURL: normalizedURL, code: chosenCode)
    }

    static func cleanCode(_ raw: String) -> String {
        raw.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
    }

    static func normalizeAddress(_ raw: String) -> String {
        var text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        while text.hasSuffix("/") { text.removeLast() }
        if text.isEmpty || text.contains("://") { return text }
        let host = URLComponents(string: "https://" + text)?.host?.lowercased() ?? ""
        let parts = host.split(separator: ".", omittingEmptySubsequences: false)
        let bytes = parts.compactMap { UInt8($0) }
        let privateIPv4 = parts.count == 4 && bytes.count == 4 && (
            bytes[0] == 127 || bytes[0] == 10 ||
            (bytes[0] == 192 && bytes[1] == 168) ||
            (bytes[0] == 172 && (16...31).contains(bytes[1]))
        )
        let isLocal = privateIPv4 || host == "localhost" || host == "[::1]" || host.hasSuffix(".local")
        return "\(isLocal ? "http" : "https")://\(text)"
    }
}

enum StreamMerge {
    static func append(existing: String, from byteOffset: Int, chunk: String) -> String? {
        let existingBytes = existing.utf8.count
        if byteOffset == existingBytes { return existing + chunk }
        if byteOffset < existingBytes {
            var bytes = Array(existing.utf8.prefix(byteOffset))
            bytes.append(contentsOf: chunk.utf8)
            return String(decoding: bytes, as: UTF8.self)
        }
        return nil
    }
}

enum FileKind: String, CaseIterable, Identifiable {
    case all, image, video, pdf, text, other
    var id: String { rawValue }
    func title(_ l: L10n) -> String {
        switch self {
        case .all: return l.t("Alle", "All")
        case .image: return l.t("Afbeeldingen", "Images")
        case .video: return l.t("Video's", "Videos")
        case .pdf: return "PDF"
        case .text: return l.t("Tekst", "Text")
        case .other: return l.t("Overig", "Other")
        }
    }
}

struct AIChoice: Identifiable, Equatable {
    let value: String
    let label: String
    let unlinked: Bool
    var id: String { value }

    static let localToken = "local"
    /// Any free account of the service.
    static let poolToken = "pool"

    static func encode(brain: String, account: String) -> String { "\(brain)|\(account)" }

    static func of(_ agent: Agent) -> String {
        if let acc = agent.account { return encode(brain: agent.brain, account: acc) }
        if agent.local_login { return encode(brain: agent.brain, account: localToken) }
        return encode(brain: agent.brain, account: "")
    }

    static func decode(_ value: String) -> (brain: String, account: String?, localLogin: Bool) {
        if let idx = value.lastIndex(of: "|") {
            let brain = String(value[..<idx])
            let acc = String(value[value.index(after: idx)...])
            let local = acc == localToken
            return (brain, (!local && !acc.isEmpty) ? acc : nil, local)
        }
        return (value, nil, false)
    }
}

enum SmidviHelpers {
    /// A note of the server that starts with #, in words. The same texts as notice() in web/src/words.rs.
    static func routingNotice(_ text: String, l: L10n) -> String {
        let fields = text.split(separator: " ", maxSplits: 1).map(String.init)
        let detail = fields.count > 1 ? fields[1] : ""
        let plain: String
        switch fields.first ?? "" {
        case "#failover": return failover(detail, l: l)
        case "#quota":
            let parts = detail.split(separator: "\t", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)
            var line = l.t("De limiet van dit AI-account is bereikt.", "This AI account reached its limit.")
            if let until = parts.first.flatMap({ Int64($0) }), until > 0 {
                line += " " + l.t("Weer vrij", "Free again") + " " + SmidviFormat.moment(until, locale: l.locale) + "."
            }
            return parts.count > 1 && !parts[1].isEmpty ? line + "\n" + parts[1] : line
        case "#workflow_wait":
            return l.t("Stap {0} wacht op je akkoord, bij Workflows.", "Step {0} waits for your approval, under Workflows.", "\(detail)")
        case "#pool_empty":
            plain = l.t("Deze agent gebruikt een pool, maar er is geen vrij account. Koppel er een onder AI-accounts.", "This agent uses a pool, but there is no free account. Connect one under AI accounts.")
        case "#stopped": plain = l.t("Gestopt", "Stopped")
        case "#reassigned": plain = l.t("Overgedragen aan een andere agent", "Handed over to another agent")
        case "#restarted": plain = l.t("Smidvi startte opnieuw tijdens dit antwoord. Vraag het gerust nog eens.", "Smidvi restarted during this answer. Just ask again.")
        case "#empty": plain = l.t("Er kwam geen antwoord. Probeer het nog eens.", "There was no answer. Try again.")
        case "#refused": plain = l.t("Het AI-model wil dit niet beantwoorden.", "The AI does not want to answer this.")
        case "#limit": plain = l.t("Het antwoord was te lang en is afgebroken. Zeg \"ga verder\" voor de rest.", "The answer was too long and got cut off. Say \"go on\" for the rest.")
        case "#not_saved": plain = l.t("Dit antwoord kon niet worden bewaard en is weg zodra je de app opnieuw opent.", "This answer could not be saved, and is gone once you open the app again.")
        case "#silent": plain = l.t("Het AI-model gaf geen teken van leven meer en is gestopt.", "The AI gave no sign of life any more and was stopped.")
        case "#hops": plain = l.t("De agents wachten op jou, zodat ze elkaar niet eindeloos blijven aanspreken.", "The agents wait for you, so that they do not keep calling each other.")
        case "#sign_in": plain = l.t("Deze AI is nog niet gekoppeld. Koppel hem onder AI-accounts en kies hem daarna bij Agent aanpassen.", "This AI is not connected yet. Connect it under AI accounts, then choose it under Edit agent.")
        case "#no_brain": plain = l.t("Deze agent heeft nog geen geldige AI. Open Agent aanpassen en kies een AI.", "This agent has no valid AI yet. Open Edit agent and choose an AI.")
        case "#brain": plain = l.t("Het AI-programma gaf een fout.", "The AI program gave an error.")
        case "#box": plain = l.t("De afgeschermde computer kon niet starten.", "The shielded computer could not start.")
        case "#rights": plain = l.t("De rechten zijn niet ingesteld of niet leesbaar. Er start niets tot de eigenaar dit in de instellingen kiest.", "The rights are not set or cannot be read. Nothing starts until the owner chooses in the settings.")
        case "#vault": plain = l.t("De kluis of het AI-account kon niet worden gebruikt.", "The vault or AI account could not be used.")
        case "#changed": plain = l.t("De agent is gewijzigd tijdens deze stap.", "The agent was changed during this step.")
        case "#workflow_agent": plain = l.t("De agent van deze stap bestaat niet meer.", "The agent of this step no longer exists.")
        default: return text
        }
        return detail.isEmpty ? plain : plain + "\n" + detail
    }

    /// The result of a check of an account. The same texts as plain_note() in web/src/accounts.rs.
    static func accountNote(_ note: String, l: L10n) -> String {
        if note.contains("confirmed the login") { return l.t("Inloggen werkt.", "Signing in works.") }
        if note.hasPrefix("Only the stored key was checked") { return l.t("De sleutel is bewaard. Of hij werkt, blijkt bij het eerste bericht.", "The key is kept. The first message shows whether it works.") }
        if note.hasPrefix("Settings saved.") { return l.t("Instellingen opgeslagen. Tik op Controleren om het adres en de modellen te testen.", "Settings saved. Press Check to verify the endpoint and models.") }
        if note.hasPrefix("Only the stored credential files") { return l.t("De login is bewaard. Of hij werkt, blijkt bij het eerste bericht.", "The login is kept. The first message shows whether it works.") }
        if note == "The stored login was checked." { return l.t("De login is gecontroleerd.", "The login was checked.") }
        return note
    }

    private static func failover(_ detail: String, l: L10n) -> String {
        let parts = detail.split(separator: "\t", omittingEmptySubsequences: false).map { String($0).trimmingCharacters(in: .whitespacesAndNewlines) }
        let title = parts.count > 4 && parts[4] == "pool"
            ? l.t("Een ander account uit de pool nam over", "Another account of the pool took over")
            : l.t("Reservemodel nam over", "Backup model took over")
        let who = parts.prefix(3).enumerated().filter { !$1.isEmpty && $1 != "-" && !($0 == 1 && $1 == "default") }.map(\.element)
        return ([title] + who).joined(separator: " · ")
    }

    static let openCodeProviders: [(id: String, name: String)] = [
        ("opencode", "OpenCode Zen"),
        ("openai", "OpenAI"), ("anthropic", "Anthropic"), ("google", "Google"),
        ("openrouter", "OpenRouter"), ("deepseek", "DeepSeek"), ("xai", "xAI"),
        ("groq", "Groq"), ("mistral", "Mistral"), ("together", "Together"),
        ("fireworks", "Fireworks"), ("cerebras", "Cerebras"), ("cohere", "Cohere")
    ]

    static func handle(_ name: String) -> String {
        String(name.filter { $0.isLetter || $0.isNumber || $0 == "_" || $0 == "-" }).lowercased()
    }

    static func fileKind(of file: SmidviFile) -> FileKind {
        let mime = file.mime.lowercased()
        let lower = file.name.lowercased()
        if mime.hasPrefix("image/") || [".png", ".jpg", ".jpeg", ".gif", ".webp", ".avif"].contains(where: { lower.hasSuffix($0) }) {
            return .image
        }
        if mime.hasPrefix("video/") || [".mp4", ".mov", ".m4v", ".webm", ".mkv", ".avi", ".ogv"].contains(where: { lower.hasSuffix($0) }) {
            return .video
        }
        if mime == "application/pdf" || lower.hasSuffix(".pdf") { return .pdf }
        if mime.hasPrefix("text/") || [".txt", ".md", ".csv", ".json", ".log", ".yml", ".yaml", ".rs", ".swift", ".js", ".ts", ".py"].contains(where: { lower.hasSuffix($0) }) {
            return .text
        }
        return .other
    }

    static func isGif(_ file: SmidviFile) -> Bool {
        let mime = file.mime.lowercased()
        let lower = file.name.lowercased()
        return mime == "image/gif" || lower.hasSuffix(".gif")
    }

    /// Formats that AVPlayer decodes natively on iOS and iPadOS.
    /// Containers such as WebM or MKV return false so the UI shows a clear fallback.
    static func isNativeVideo(_ file: SmidviFile) -> Bool {
        let mime = file.mime.lowercased()
        let lower = file.name.lowercased()
        if [".webm", ".mkv", ".avi", ".ogv"].contains(where: { lower.hasSuffix($0) }) {
            return false
        }
        if ["video/webm", "video/x-matroska", "video/x-msvideo", "video/ogg"].contains(mime) {
            return false
        }
        if ["video/mp4", "video/quicktime", "video/x-m4v"].contains(mime) {
            return true
        }
        return [".mp4", ".mov", ".m4v"].contains(where: { lower.hasSuffix($0) })
    }

    /// Extension used when staging a native video whose filename lacks one, so AVURLAsset recognizes the container.
    static func preferredVideoExtension(_ file: SmidviFile) -> String? {
        guard isNativeVideo(file) else { return nil }
        let lower = file.name.lowercased()
        if [".mp4", ".mov", ".m4v"].contains(where: { lower.hasSuffix($0) }) {
            return nil
        }
        switch file.mime.lowercased() {
        case "video/quicktime": return "mov"
        case "video/x-m4v": return "m4v"
        default: return "mp4"
        }
    }

    static func loginLink(in detail: String) -> URL? {
        guard let range = detail.range(of: "https://") else { return nil }
        let rest = detail[range.lowerBound...]
        let end = rest.firstIndex { $0.isWhitespace || "\"')]>".contains($0) } ?? rest.endIndex
        var link = String(rest[..<end])
        while let last = link.last, ".,;:".contains(last) { link.removeLast() }
        guard link.count > "https://".count else { return nil }
        return URL(string: link)
    }

    static func loginCode(in detail: String) -> String? {
        let trimChars = CharacterSet.alphanumerics.union(CharacterSet(charactersIn: "-")).inverted
        for line in detail.components(separatedBy: .newlines) {
            for raw in line.split(whereSeparator: \.isWhitespace) {
                let word = String(raw).trimmingCharacters(in: trimChars)
                guard word.count >= 4, word.count <= 64, !word.contains("://") else { continue }
                let allAllowed = word.allSatisfy { ($0.isASCII && ($0.isLetter || $0.isNumber)) || $0 == "-" }
                guard allAllowed else { continue }
                let hasDigit = word.contains { $0.isNumber }
                let hasLetter = word.contains { $0.isLetter }
                let hasDash = word.contains("-")
                let hasUpper = word.contains { $0.isUppercase }
                if hasDigit && hasLetter && (hasDash || (hasUpper && word.count >= 6)) {
                    return word
                }
            }
        }
        return nil
    }

    static func readablePermission(_ detail: String) -> (main: String, raw: String?) {
        guard let data = detail.data(using: .utf8),
              let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            return (detail, nil)
        }
        let keys = ["command", "cmd", "script", "path", "file_path", "filePath", "target_file", "target", "url", "query", "pattern"]
        for key in keys {
            if let s = obj[key] as? String, !s.isEmpty {
                let pretty = (try? JSONSerialization.data(withJSONObject: obj, options: [.prettyPrinted, .sortedKeys]))
                    .flatMap { String(data: $0, encoding: .utf8) } ?? detail
                return (s, pretty)
            }
        }
        return (detail, nil)
    }

    static func aiChoices(brains: [Brain], accounts: [Account], fullRights: Bool, current: String, l: L10n) -> [AIChoice] {
        var list: [AIChoice] = []
        let hasQwen = brains.contains { $0.id == "qwen" }
        for b in brains {
            // Older configurations kept Qwen Token Plan next to Qwen. They are one service now.
            if b.id == "qwen_token_plan" && hasQwen { continue }
            let service = AIService.ofBrain(b.id)
            let fits = accounts.filter { service != nil && $0.service == service }
            var linked = false
            for a in fits {
                let value = AIChoice.encode(brain: b.id, account: a.id)
                let label = a.name.lowercased().contains(b.name.lowercased()) ? a.name : "\(b.name) (\(a.name))"
                if a.status == .connected {
                    linked = true
                    list.append(AIChoice(value: value, label: label, unlinked: false))
                } else if value == current {
                    list.append(AIChoice(value: value, label: "\(label), \(l.t("werkt nu niet", "does not work now"))", unlinked: true))
                }
            }
            let pool = AIChoice.encode(brain: b.id, account: AIChoice.poolToken)
            if linked || pool == current {
                list.append(AIChoice(value: pool, label: "\(b.name) (\(l.t("pool: alle accounts", "pool: all accounts")))", unlinked: !linked))
            }
            let local = AIChoice.encode(brain: b.id, account: AIChoice.localToken)
            let showLocal = service != nil && (local == current || (fullRights && !linked))
            if showLocal {
                list.append(AIChoice(value: local, label: "\(b.name) (\(l.t("login op deze computer", "login on this computer")))", unlinked: false))
            }
            let none = AIChoice.encode(brain: b.id, account: "")
            if service == nil {
                list.append(AIChoice(value: none, label: b.name, unlinked: false))
            } else if (!linked && !showLocal) || none == current {
                list.append(AIChoice(value: none, label: "\(b.name) (\(l.t("nog niet gekoppeld", "not connected yet")))", unlinked: true))
            }
            if AIChoice.decode(current).brain == b.id && !list.contains(where: { $0.value == current }) {
                list.append(AIChoice(value: current, label: b.name, unlinked: false))
            }
        }
        return list
    }

    static func freeAccountName(existing: [Account], service: AIService) -> String {
        let base = service.title
        let taken: (String) -> Bool = { name in existing.contains { $0.name.caseInsensitiveCompare(name) == .orderedSame } }
        if !taken(base) { return base }
        for n in 2...999 {
            let candidate = "\(base) \(n)"
            if !taken(candidate) { return candidate }
        }
        return base
    }

    static func whenDescription(_ when: RoutineWhen, zone: String, l: L10n) -> String {
        let daysShort = [(l.t("ma", "Mon")), (l.t("di", "Tue")), (l.t("wo", "Wed")), (l.t("do", "Thu")), (l.t("vr", "Fri")), (l.t("za", "Sat")), (l.t("zo", "Sun"))]
        switch when {
        case .every(let minutes):
            if minutes % 1440 == 0 {
                let d = minutes / 1440
                return d == 1 ? l.t("Elke dag", "Every day") : l.t("Elke {0} dagen", "Every {0} days", "\(d)")
            }
            if minutes % 60 == 0 {
                let h = minutes / 60
                return h == 1 ? l.t("Elk uur", "Every hour") : l.t("Elke {0} uur", "Every {0} hours", "\(h)")
            }
            return l.t("Elke {0} minuten", "Every {0} minutes", "\(minutes)")
        case .daily(let hour, let minute, let rawDays):
            let sorted = rawDays.sorted()
            let dayText: String
            if sorted.isEmpty || sorted == [1, 2, 3, 4, 5, 6, 7] {
                dayText = l.t("Elke dag", "Every day")
            } else if sorted == [1, 2, 3, 4, 5] {
                dayText = l.t("Werkdagen", "Weekdays")
            } else {
                dayText = sorted.compactMap { d in
                    let idx = Int(d) - 1
                    return idx >= 0 && idx < daysShort.count ? daysShort[idx] : nil
                }.joined(separator: ", ")
            }
            let hh = String(format: "%02d", hour)
            let mm = String(format: "%02d", minute)
            return "\(dayText) \(l.t("om", "at")) \(hh):\(mm)"
        case .once(let at):
            return SmidviFormat.moment(at, timeZoneId: zone, locale: l.locale)
        case .called:
            return l.t("Als een ander programma het vraagt", "When another program asks")
        }
    }

    static func isSafeHTTPS(_ raw: String) -> URL? {
        guard let u = URL(string: raw.trimmingCharacters(in: .whitespacesAndNewlines)),
              u.scheme?.lowercased() == "https",
              u.host != nil,
              u.user == nil, u.password == nil, u.query == nil, u.fragment == nil else {
            return nil
        }
        return u
    }
}

// MARK: - ServerWords
// Generated from detail() in web/src/words.rs, so both apps say the same.
enum ServerWords {
    /// What the server says in English, in the language of the app. Other text stays as it is.
    static func plain(_ said: String, _ l: L10n) -> String {
        let text = said
        if text.hasPrefix("#") { return SmidviHelpers.routingNotice(text, l: l) }
        switch text {
        case "Attachments are disabled for this chat.": return l.t("Bijlagen staan uit voor deze chat.", "Attachments are disabled for this chat.")
        case "Could not stop the workspace.": return l.t("De werkruimte kon niet worden gestopt.", "Could not stop the workspace.")
        case "this task is no longer waiting": return l.t("Deze taak wacht niet meer.", "This task is no longer waiting.")
        case "choose another agent": return l.t("Kies een andere agent.", "Choose another agent.")
        case "the program stopped": return l.t("Het programma is gestopt.", text)
        case "the upload stopped halfway": return l.t("Het versturen van het bestand stopte halverwege.", text)
        case "the upload was too slow": return l.t("Het versturen van het bestand ging te langzaam.", text)
        case "the file could not be saved": return l.t("Het bestand kon niet worden bewaard.", text)
        case "Smidvi could not read or write its data": return l.t("Smidvi kon de gegevens niet lezen of bewaren.", text)
        case "it gave no session": return l.t("Het gesprek kon niet beginnen.", text)
        case "Authentication required": return l.t("Inloggen is nodig.", text)
        case "the rights of Smidvi are not set or cannot be read": return l.t("De rechten van Smidvi zijn niet ingesteld of niet leesbaar.", text)
        case "this AI account is not connected": return l.t("Dit AI-account is nog niet verbonden.", text)
        case "this account is not connected": return l.t("Dit AI-account is nog niet verbonden.", text)
        case "the account changed while it was being checked; check it again": return l.t("Het account veranderde tijdens de controle. Controleer het nog een keer.", text)
        case "the account kept changing while it was being checked; check it again": return l.t("Het account bleef veranderen tijdens de controle. Controleer het nog een keer.", text)
        case "this AI account does not fit this brain": return l.t("Dit account past niet bij dit AI-programma.", text)
        case "this AI account does not fit this brain.": return l.t("Dit account past niet bij dit AI-programma.", text)
        case "this service uses an API key in Smidvi; add a key instead of a browser login": return l.t("Deze dienst gebruikt in Smidvi een sleutel. Voeg een sleutel toe in plaats van een browserlogin.", text)
        case "this service uses an API key": return l.t("Deze dienst gebruikt een sleutel.", text)
        case "a secret is missing from the vault": return l.t("Een geheim ontbreekt in de kluis.", text)
        case "a secret is not text": return l.t("Een geheim in de kluis is geen tekst.", text)
        case "a secret could not be read": return l.t("Een geheim in de kluis kon niet worden gelezen.", text)
        case "a secret name is uppercase letters, numbers and underscores": return l.t("Een naam van een geheim gebruikt hoofdletters, cijfers en liggende streepjes.", text)
        case "a secret name is uppercase letters, numbers and underscores.": return l.t("Een naam van een geheim gebruikt hoofdletters, cijfers en liggende streepjes.", text)
        case "the login program is not waiting for a code": return l.t("Het inlogprogramma wacht niet op een code.", text)
        case "this login is still waiting": return l.t("Deze login is nog bezig.", text)
        case "the login is empty": return l.t("De login is leeg.", text)
        case "the login took too long; start it again": return l.t("Het inloggen duurde te lang. Start het opnieuw.", text)
        case "the login was stopped by a restart; start it again": return l.t("Smidvi startte opnieuw tijdens het inloggen. Start het opnieuw.", text)
        case "Qwen needs both a service address and a model": return l.t("Vul voor Qwen een adres van de dienst en een model in.", text)
        case "Enter an endpoint URL starting with https:// or http://": return l.t("Vul een endpoint-URL in die begint met https:// of http://.", text)
        case "only a key account can be edited": return l.t("Alleen een account met API-sleutel kan worden aangepast.", text)
        case "choose at most 100 models": return l.t("Kies hooguit 100 modellen.", text)
        case "this account does not match the selected service": return l.t("Dit account hoort niet bij de gekozen dienst.", text)
        case "choose one of the known providers": return l.t("Kies een van de bekende aanbieders.", text)
        case "the service address must start with https:// or http://": return l.t("Het adres van de dienst moet beginnen met https:// of http://.", text)
        case "only a login can be retried": return l.t("Alleen een login kan opnieuw worden gestart.", text)
        case "this agent may not use this SSH server": return l.t("Deze agent mag deze SSH-server niet gebruiken.", text)
        case "the server key is not checked yet; fetch the key of the server first": return l.t("De sleutel van de server is nog niet gecontroleerd. Haal eerst de sleutel van de server op.", text)
        case "the host key does not match what the server offers; check the fingerprint": return l.t("De sleutel wijkt af van wat de server aanbiedt. Controleer de vingerafdruk.", text)
        case "the vault key is missing while encrypted secrets or logins exist; restore keys/vault.key from a back-up": return l.t("De sleutel van de kluis ontbreekt terwijl er versleutelde gegevens zijn. Zet keys/vault.key terug uit een back-up.", text)
        case "the vault key is missing": return l.t("De sleutel van de kluis ontbreekt. Zet keys/vault.key terug uit een back-up.", text)
        case "the vault key is damaged": return l.t("De sleutel van de kluis is beschadigd.", text)
        case "the vault key is damaged; restore keys/vault.key from a back-up": return l.t("De sleutel van de kluis is beschadigd. Zet keys/vault.key terug uit een back-up.", text)
        case "the shielded computer is not available; start smidvi boxes": return l.t("De afgeschermde computer is niet beschikbaar. Start smidvi boxes.", text)
        case "the computer is full": return l.t("De schijf van de computer is vol.", text)
        case "its computer was not made yet": return l.t("De computer van deze agent bestaat nog niet.", text)
        case "its computer is not running": return l.t("De computer van deze agent staat niet aan.", text)
        case "the boxes part did not answer in time": return l.t("De computer reageerde niet op tijd.", text)
        case "the boxes part closed the connection": return l.t("De computer sloot de verbinding.", text)
        case "docker is not available: No such file or directory (os error 2)": return l.t("Docker is niet gevonden. Start smidvi boxes op een computer met Docker.", text)
        case "a skill name uses lowercase letters, digits and hyphens, up to 64": return l.t("Een naam van een skill gebruikt kleine letters, cijfers en streepjes, hooguit 64 tekens.", text)
        case "SKILL.md must start with ---, then name and description, then ---": return l.t("SKILL.md moet beginnen met ---, dan een naam en beschrijving, en dan ---.", text)
        case "SKILL.md is missing the closing --- after name and description": return l.t("In SKILL.md ontbreekt de afsluitende --- na naam en beschrijving.", text)
        case "SKILL.md is not valid UTF-8": return l.t("SKILL.md is geen geldige tekst.", text)
        case "the zip has an unsafe path": return l.t("De zip bevat een onveilig pad.", text)
        case "the zip has a path outside its folder": return l.t("De zip bevat een pad buiten de eigen map.", text)
        case "the zip contains a symbolic link": return l.t("De zip bevat een symbolische koppeling. Dat mag niet.", text)
        case "the zip contains a special file": return l.t("De zip bevat een bijzonder bestand. Dat mag niet.", text)
        case "a password protected zip is not supported": return l.t("Een zip met een wachtwoord wordt niet ondersteund.", text)
        case "the zip has more than one SKILL.md": return l.t("De zip bevat meer dan een SKILL.md.", text)
        case "the zip has no SKILL.md": return l.t("De zip bevat geen SKILL.md.", text)
        case "this is not a readable zip file": return l.t("Dit is geen leesbare zip.", text)
        case "this device has no push subscription": return l.t("Dit toestel heeft nog geen pushabonnement.", text)
        case "the push subscription has expired": return l.t("Dit toestel was niet meer aangemeld. Zet meldingen opnieuw aan.", text)
        case "the push subscription could not be read", "the push key is not available": return l.t("De sleutel in de kluis kon niet worden gelezen. Zet meldingen opnieuw aan.", text)
        case "address is not public", "address could not be resolved": return l.t("Het adres van de pushdienst is niet bereikbaar.", text)
        case "timeout", "connection failed", "secure connection failed": return l.t("De pushdienst was niet bereikbaar.", text)
        case "that library skill is too large": return l.t("Deze skill is te groot.", text)
        case "the zip has the same file twice": return l.t("De zip bevat twee keer hetzelfde bestand.", text)
        case "a file in the zip is damaged", "a file in the zip could not be read": return l.t("Een bestand in de zip is beschadigd.", text)
        case "notifications are off for this device": return l.t("Meldingen staan uit op dit toestel.", text)
        case "the SSH connection did not answer in time": return l.t("De SSH-verbinding antwoordde niet op tijd.", text)
        case "the SSH server refused the connection": return l.t("De SSH-server weigerde de verbinding.", text)
        case "an agent cannot be its own subagent": return l.t("Een agent kan geen sub-agent van zichzelf zijn.", text)
        case "subagents can only belong to a main agent": return l.t("Een sub-agent kan alleen onder een hoofdagent hangen.", text)
        case "an agent with subagents cannot become a subagent": return l.t("Een hoofdagent met sub-agents kan zelf geen sub-agent worden.", text)
        case "rights per agent need full rights for Smidvi first": return l.t("Rechten per agent kunnen pas als Smidvi volledige rechten heeft.", text)
        case "this agent has full rights. Tick full rights for this member too, or turn full rights off for the agent": return l.t("Deze agent heeft volledige rechten. Vink dat ook voor dit lid aan, of zet volledige rechten bij de agent uit.", text)
        case "local login is only available with full rights": return l.t("Lokale aanmelding is alleen beschikbaar bij volledige rechten.", text)
        case "that agent is a subagent of another agent": return l.t("Die agent is een sub-agent van een andere agent.", text)
        case "a subagent cannot start another thread": return l.t("Een sub-agent kan zelf geen nieuwe thread starten.", text)
        default: break
        }
        if l.lang == .en { return text }
        if text.hasPrefix("the server key changed;") {
            return l.t("De sleutel van de server is veranderd. Maak verbinding pas na controle van de nieuwe sleutel.", "The key of the server has changed. Connect only after checking the new key.")
        }
        if text.hasPrefix("the computer image ") {
            return l.t("De image voor afgeschermde computers is niet gevonden. Draai smidvi update, of installeer Smidvi opnieuw.", "The image for shielded computers was not found. Run smidvi update, or install Smidvi again.")
        }
        if text.hasPrefix("a skill description is") {
            return l.t("Een beschrijving is 1 tot 300 tekens.", "A description is 1 to 300 characters.")
        }
        if text.hasPrefix("a skill text is") {
            return l.t("De tekst van een skill is te lang of leeg.", "The text of a skill is too long or empty.")
        }
        if text.hasPrefix("a skill named ") {
            return l.t("Er bestaat al een skill met deze naam.", "A skill with this name already exists.")
        }
        if text.hasPrefix("a library path") || text.hasPrefix("the library has") {
            return l.t("De bibliotheek heeft een onveilig pad. Deze skill kan niet worden gelezen.", "The library has an unsafe path. This skill cannot be read.")
        }
        if text.hasPrefix("SKILL.md must be") {
            return l.t("SKILL.md is te groot of leeg.", "SKILL.md is too large or empty.")
        }
        if text.hasPrefix("the zip is larger than") || text.hasPrefix("the zip unpacks much larger") {
            return l.t("De zip is te groot of zou te ver uitpakken.", "The zip is too large, or would unpack too far.")
        }
        if text.hasPrefix("a file in the zip is larger") {
            return l.t("Een bestand in de zip is te groot.", "A file in the zip is too large.")
        }
        if text.hasPrefix("a zip may have at most") {
            return l.t("De zip bevat te veel bestanden.", "The zip contains too many files.")
        }
        if text.hasPrefix("a zip must be") {
            return l.t("De zip is te groot of leeg.", "The zip is too large or empty.")
        }
        if text.hasPrefix("the push service answered") {
            return l.t("De pushdienst weigerde de melding.", "The push service refused the notification.")
        }
        if text.hasPrefix("GitHub answered") || text == "the skill could not be read" {
            return l.t("Deze skill kon niet bij GitHub worden opgehaald.", "This skill could not be fetched from GitHub.")
        }
        if text.hasPrefix("a push address") || text.hasPrefix("the push host") || text.hasPrefix("the push address") {
            return l.t("Het adres van de pushdienst is ongeldig of niet openbaar.", "The address of the push service is not valid or not public.")
        }
        if text.hasPrefix("the push public key") || text.hasPrefix("the push auth secret") {
            return l.t("De sleutels van het pushabonnement zijn ongeldig.", "The keys of the push subscription are not valid.")
        }
        if text.hasPrefix("the skill could not be fetched from GitHub") {
            return l.t("Deze skill kon niet bij GitHub worden opgehaald.", "This skill could not be fetched from GitHub.")
        }
        if text.hasPrefix("no public address is set for Smidvi") {
            return l.t("Er is nog geen openbaar adres voor push ingesteld. Zet [push] public_url in smidvi.toml.", "No public address for push is set yet. Set [push] public_url in smidvi.toml.")
        }
        if text.hasPrefix("ssh is not available") || text.hasPrefix("ssh-keygen is not available") || text.hasPrefix("ssh-keyscan is not available") {
            return l.t("SSH-programma's zijn niet geïnstalleerd op deze computer.", "SSH programs are not installed on this computer.")
        }
        return text
    }
}
