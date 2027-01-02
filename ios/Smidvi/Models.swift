// Complete Swift Codable models matching every struct and enum in shared/src/lib.rs.

import Foundation

// MARK: - Choice Enums

enum RightsMode: String, Codable, CaseIterable, Equatable, Sendable {
    case shielded
    case full
}

enum AIService: String, Codable, CaseIterable, Identifiable, Equatable, Sendable {
    case claude
    case codex
    case antigravity
    case opencode
    case qwen

    var id: String { rawValue }

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        let raw = try container.decode(String.self)
        // Older servers and backups stored Qwen Token Plan as its own service.
        // It is now the single Qwen service; accept the legacy name transparently.
        if raw == "qwen_token_plan" || raw == "qwen-token-plan" {
            self = .qwen
            return
        }
        guard let value = AIService(rawValue: raw) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "Unknown AI service: \(raw)")
        }
        self = value
    }

    var title: String {
        switch self {
        case .claude: return "Claude"
        case .codex: return "Codex"
        case .antigravity: return "Antigravity"
        case .opencode: return "OpenCode"
        case .qwen: return "Qwen"
        }
    }

    var canLogin: Bool {
        self != .qwen
    }

    var hasEndpointConfig: Bool {
        self == .qwen
    }

    var endpointPlaceholder: String {
        switch self {
        case .qwen: return "https://coding-intl.dashscope.aliyuncs.com/v1"
        default: return "https://..."
        }
    }

    var wantsCode: Bool {
        self == .claude || self == .antigravity
    }

    static func ofBrain(_ id: String) -> AIService? {
        let lower = id.lowercased()
        if lower.contains("claude") { return .claude }
        if lower.contains("codex") { return .codex }
        if lower.contains("antigravity") { return .antigravity }
        if lower.contains("opencode") { return .opencode }
        if lower.contains("qwen") { return .qwen }
        return nil
    }
}

enum AccountKind: String, Codable, Equatable, Sendable {
    case login
    case key
}

enum AccountStatus: String, Codable, Equatable, Sendable {
    case connected
    case pending
    case problem
}

enum QuestionKind: String, Codable, Equatable, Sendable {
    case choice
    case confirm
}

enum SudoMode: String, Codable, CaseIterable, Equatable, Sendable {
    case never
    case ask
    case always
}

/// What the face of an agent wears. An unknown one from a newer server shows as none.
enum Accessory: String, Codable, CaseIterable, Equatable, Hashable, Sendable {
    case none, glasses, shades, headphones, cap, beanie
    case topHat = "top_hat"
    case crown, wizard
    case bowTie = "bow_tie"
    case flower

    init(from decoder: Decoder) throws {
        self = Accessory(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? Accessory.none
    }
}

/// Which figure the face is. Automatic follows from the id, as does one from a newer server.
enum Figure: String, Codable, CaseIterable, Equatable, Hashable, Sendable {
    case auto, bot, cloud, mushroom, sprout, jelly, crystal, cat, ghost, star, flame
    case iceCream = "ice_cream"
    case planet

    init(from decoder: Decoder) throws {
        self = Figure(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .auto
    }
}

/// Hats that came after the accessories. They replace the accessory.
enum Hat: String, Codable, CaseIterable, Equatable, Hashable, Sendable {
    case none, cowboy

    init(from decoder: Decoder) throws {
        self = Hat(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? Hat.none
    }
}

enum TrustMode: String, Codable, Equatable, Sendable {
    case ask
    case allow
}

enum ChatKind: String, Codable, Equatable, Sendable {
    case direct
    case room
    case thread
}

enum MessageState: String, Codable, Equatable, Sendable {
    case done
    case working
    case stopped
    case failed
}

enum ToolState: String, Codable, Equatable, Sendable {
    case pending
    case working
    case done
    case failed
}

enum NoticeLevel: String, Codable, Equatable, Sendable {
    case info
    case warning
    case error
}

enum RoleAccess: String, Codable, CaseIterable, Equatable, Sendable {
    case none
    case chat
    case manage
}

enum AnswerStyle: String, Codable, CaseIterable, Equatable, Sendable {
    case natural
    case classic
}

enum SkillLearning: String, Codable, CaseIterable, Equatable, Sendable {
    case ask
    case off
    case auto
}

enum SendKey: String, Codable, CaseIterable, Equatable, Sendable {
    case enter
    case ctrlEnter = "ctrl_enter"
}

enum ChatSort: String, Codable, CaseIterable, Equatable, Sendable {
    case unreadFirst = "unread_first"
    case recent
    case manual
}

enum BubbleStyle: String, Codable, CaseIterable, Equatable, Sendable {
    case full
    case tint
    case off
}

enum ThemeChoice: String, Codable, CaseIterable, Equatable, Sendable {
    case system
    case light
    case dark
}

enum SizeChoice: String, Codable, CaseIterable, Equatable, Sendable {
    case normal
    case small
    case large
}

enum SpacingChoice: String, Codable, CaseIterable, Equatable, Sendable {
    case normal
    case tight
    case wide
}

enum WidthChoice: String, Codable, CaseIterable, Equatable, Sendable {
    case standard
    case narrow
    case wide
}

enum ExternalDesktop: String, Codable, CaseIterable, Equatable, Sendable {
    case nobody
    case admins
    case all
}

enum VaultKind: String, Codable, CaseIterable, Identifiable, Equatable, Sendable {
    case apiKey = "api_key"
    case login
    case card
    case contact
    case crypto

    var id: String { rawValue }

    func title(_ l: L10n) -> String {
        switch self {
        case .login: return l.t("Login", "Login")
        case .card: return l.t("Kaart", "Card")
        case .contact: return l.t("Contactgegevens", "Contact")
        case .apiKey: return l.t("API-sleutel", "API key")
        case .crypto: return "Crypto"
        }
    }

    func secretFieldSpecs(_ l: L10n) -> [(key: String, label: String)] {
        switch self {
        case .login:
            return [("password", l.t("Wachtwoord", "Password")), ("two_step_key", l.t("Tweestapssleutel", "Two-step key"))]
        case .card:
            return [("number", l.t("Kaartnummer", "Card number")), ("holder", l.t("Kaarthouder", "Cardholder")), ("expiry", l.t("Vervaldatum", "Expiry date"))]
        case .contact:
            return [("name", l.t("Volledige naam", "Full name")), ("email", l.t("E-mail", "Email")), ("phone", l.t("Telefoon", "Phone")), ("address", l.t("Adres", "Address"))]
        case .apiKey:
            return [("value", l.t("Sleutel", "Key"))]
        case .crypto:
            return [("value", l.t("Geheime waarde", "Secret value"))]
        }
    }
}

enum LanguageChoice: String, Codable, CaseIterable, Equatable, Sendable {
    case system
    case nl, en, de, fr, es
}

enum SecretChange: Codable, Equatable, Sendable {
    case keep
    case replace(String)
    case remove

    private enum CodingKeys: String, CodingKey { case replace }

    init(from decoder: Decoder) throws {
        if let s = try? decoder.singleValueContainer(), let raw = try? s.decode(String.self) {
            if raw == "remove" { self = .remove; return }
            self = .keep
            return
        }
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if let v = try c.decodeIfPresent(String.self, forKey: .replace) {
            self = .replace(v)
        } else {
            self = .keep
        }
    }

    func encode(to encoder: Encoder) throws {
        switch self {
        case .keep:
            var s = encoder.singleValueContainer()
            try s.encode("keep")
        case .remove:
            var s = encoder.singleValueContainer()
            try s.encode("remove")
        case .replace(let val):
            var c = encoder.container(keyedBy: CodingKeys.self)
            try c.encode(val, forKey: .replace)
        }
    }
}

// MARK: - Auth & Hello

struct HelloResponse: Codable, Equatable, Sendable {
    let setup: Bool
    let signed_in: Bool
    let version: String
    let rights: RightsMode
    let container: Bool

    init(setup: Bool = false, signed_in: Bool = false, version: String = "", rights: RightsMode = .shielded, container: Bool = false) {
        self.setup = setup
        self.signed_in = signed_in
        self.version = version
        self.rights = rights
        self.container = container
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        setup = try c.decodeIfPresent(Bool.self, forKey: .setup) ?? false
        signed_in = try c.decodeIfPresent(Bool.self, forKey: .signed_in) ?? false
        version = try c.decodeIfPresent(String.self, forKey: .version) ?? ""
        rights = try c.decodeIfPresent(RightsMode.self, forKey: .rights) ?? .shielded
        container = try c.decodeIfPresent(Bool.self, forKey: .container) ?? false
    }
}

struct SignInPayload: Codable, Sendable {
    var name: String = ""
    var password: String = ""
    var device: String
    var code: String = ""
    var mode: RightsMode? = nil
    var key: Bool = true
}

struct DeviceKeyResponse: Codable, Equatable, Sendable {
    let key: String
}

struct PairingInfo: Codable, Equatable, Sendable {
    let code: String
    let until: Int64
}

struct DeviceInfo: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let name: String
    let at: Int64
    let seen: Int64
    let this: Bool
}

// MARK: - Core Chat, Agent, Brains & Files

struct AgentModel: Codable, Equatable, Sendable {
    var brain: String
    var options: BrainOptions = [:]
    var account: String?
    var local_login: Bool = false
}

struct AgentLimits: Codable, Equatable, Sendable {
    var no_files = false
    var offline = false
}
struct MemberLimits: Codable, Equatable, Sendable {
    var no_files = false
    var offline = false
    var lan = false
}

struct Agent: Codable, Identifiable, Equatable, Sendable {
    private enum CodingKeys: String, CodingKey {
        case id, name, color, glow, accessory, figure, hat, role, persona, instructions, brain, options, trust, network, limits
        case account, local_login, sudo_mode, full, parent, fallbacks, at
    }

    var id: String
    var name: String
    var color: String
    var glow: Bool
    var accessory: Accessory
    var figure: Figure
    var hat: Hat
    var role: String
    var persona: Persona
    var instructions: String
    var brain: String
    var options: BrainOptions
    var trust: TrustMode
    var limits: AgentLimits? = nil
    var network: Bool
    var account: String?
    var local_login: Bool
    var sudo_mode: SudoMode
    var full: Bool
    var parent: String?
    var fallbacks: [AgentModel]
    var at: Int64

    init(
        id: String = "",
        name: String = "",
        color: String = "",
        glow: Bool = false,
        accessory: Accessory = .none,
        figure: Figure = .auto,
        hat: Hat = .none,
        role: String = "",
        persona: Persona = Persona(),
        instructions: String = "",
        brain: String = "",
        options: BrainOptions = [:],
        trust: TrustMode = .ask,
        network: Bool = false,
        account: String? = nil,
        local_login: Bool = false,
        sudo_mode: SudoMode = .never,
        full: Bool = false,
        parent: String? = nil,
        fallbacks: [AgentModel] = [],
        at: Int64 = 0
    ) {
        self.id = id
        self.name = name
        self.color = color
        self.glow = glow
        self.accessory = accessory
        self.figure = figure
        self.hat = hat
        self.role = role
        self.persona = persona
        self.instructions = instructions
        self.brain = brain
        self.options = options
        self.trust = trust
        self.network = network
        self.account = account
        self.local_login = local_login
        self.sudo_mode = sudo_mode
        self.full = full
        self.parent = parent
        self.fallbacks = fallbacks
        self.at = at
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        color = try c.decodeIfPresent(String.self, forKey: .color) ?? ""
        glow = try c.decodeIfPresent(Bool.self, forKey: .glow) ?? false
        accessory = try c.decodeIfPresent(Accessory.self, forKey: .accessory) ?? Accessory.none
        figure = try c.decodeIfPresent(Figure.self, forKey: .figure) ?? .auto
        hat = try c.decodeIfPresent(Hat.self, forKey: .hat) ?? Hat.none
        role = try c.decodeIfPresent(String.self, forKey: .role) ?? ""
        persona = try c.decodeIfPresent(Persona.self, forKey: .persona) ?? Persona()
        instructions = try c.decodeIfPresent(String.self, forKey: .instructions) ?? ""
        brain = try c.decodeIfPresent(String.self, forKey: .brain) ?? ""
        options = try c.decodeIfPresent(BrainOptions.self, forKey: .options) ?? [:]
        trust = try c.decodeIfPresent(TrustMode.self, forKey: .trust) ?? .ask
        limits = try c.decodeIfPresent(AgentLimits.self, forKey: .limits)
        network = try c.decodeIfPresent(Bool.self, forKey: .network) ?? false
        account = try c.decodeIfPresent(String.self, forKey: .account)
        local_login = try c.decodeIfPresent(Bool.self, forKey: .local_login) ?? false
        sudo_mode = try c.decodeIfPresent(SudoMode.self, forKey: .sudo_mode) ?? .never
        full = try c.decodeIfPresent(Bool.self, forKey: .full) ?? false
        parent = try c.decodeIfPresent(String.self, forKey: .parent)
        fallbacks = try c.decodeIfPresent([AgentModel].self, forKey: .fallbacks) ?? []
        at = try c.decodeIfPresent(Int64.self, forKey: .at) ?? 0
    }

    // Send an explicit null when unlinking. An older client can omit this key entirely.
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(id, forKey: .id)
        try c.encode(name, forKey: .name)
        try c.encode(color, forKey: .color)
        try c.encode(glow, forKey: .glow)
        try c.encode(accessory, forKey: .accessory)
        try c.encode(figure, forKey: .figure)
        try c.encode(hat, forKey: .hat)
        try c.encode(role, forKey: .role)
        try c.encode(persona, forKey: .persona)
        try c.encode(instructions, forKey: .instructions)
        try c.encode(brain, forKey: .brain)
        try c.encode(options, forKey: .options)
        try c.encode(trust, forKey: .trust)
        try c.encodeIfPresent(limits, forKey: .limits)
        try c.encode(network, forKey: .network)
        try c.encode(account, forKey: .account)
        try c.encode(local_login, forKey: .local_login)
        try c.encode(sudo_mode, forKey: .sudo_mode)
        try c.encode(full, forKey: .full)
        try c.encode(parent, forKey: .parent)
        try c.encode(fallbacks, forKey: .fallbacks)
        try c.encode(at, forKey: .at)
    }

    var handle: String { SmidviHelpers.handle(name) }
}

struct Chat: Codable, Identifiable, Equatable, Sendable {
    var id: String
    var kind: ChatKind
    var title: String
    var members: [String]
    var parent: String?
    var options: BrainOptions
    var at: Int64
    var unread: UInt32
    var archived: Bool
    var last: String
    var people: [String]
    /// What the person may want to say next, as the AI guesses it.
    var suggestion = ""

    init(
        id: String = "",
        kind: ChatKind = .direct,
        title: String = "",
        members: [String] = [],
        parent: String? = nil,
        options: BrainOptions = [:],
        at: Int64 = 0,
        unread: UInt32 = 0,
        archived: Bool = false,
        last: String = "",
        people: [String] = []
    ) {
        self.id = id
        self.kind = kind
        self.title = title
        self.members = members
        self.parent = parent
        self.options = options
        self.at = at
        self.unread = unread
        self.archived = archived
        self.last = last
        self.people = people
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        kind = try c.decodeIfPresent(ChatKind.self, forKey: .kind) ?? .direct
        title = try c.decodeIfPresent(String.self, forKey: .title) ?? ""
        members = try c.decodeIfPresent([String].self, forKey: .members) ?? []
        parent = try c.decodeIfPresent(String.self, forKey: .parent)
        options = try c.decodeIfPresent(BrainOptions.self, forKey: .options) ?? [:]
        at = try c.decodeIfPresent(Int64.self, forKey: .at) ?? 0
        unread = try c.decodeIfPresent(UInt32.self, forKey: .unread) ?? 0
        archived = try c.decodeIfPresent(Bool.self, forKey: .archived) ?? false
        last = try c.decodeIfPresent(String.self, forKey: .last) ?? ""
        people = try c.decodeIfPresent([String].self, forKey: .people) ?? []
        suggestion = try c.decodeIfPresent(String.self, forKey: .suggestion) ?? ""
    }
}

enum Author: Codable, Equatable, Sendable {
    case owner
    case agent(String)
    case smidvi

    private enum CodingKeys: String, CodingKey { case agent }

    init(from decoder: Decoder) throws {
        if let single = try? decoder.singleValueContainer(),
           let raw = try? single.decode(String.self) {
            switch raw {
            case "owner": self = .owner
            case "smidvi": self = .smidvi
            default: self = .smidvi
            }
            return
        }
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if let agentId = try c.decodeIfPresent(String.self, forKey: .agent) {
            self = .agent(agentId)
            return
        }
        self = .smidvi
    }

    func encode(to encoder: Encoder) throws {
        switch self {
        case .owner:
            var single = encoder.singleValueContainer()
            try single.encode("owner")
        case .smidvi:
            var single = encoder.singleValueContainer()
            try single.encode("smidvi")
        case .agent(let id):
            var c = encoder.container(keyedBy: CodingKeys.self)
            try c.encode(id, forKey: .agent)
        }
    }
}

struct ToolPart: Codable, Equatable, Sendable {
    let id: String
    let title: String
    let kind: String
    let state: ToolState
    let input: String
    let output: String

    init(id: String = "", title: String = "", kind: String = "", state: ToolState = .pending, input: String = "", output: String = "") {
        self.id = id
        self.title = title
        self.kind = kind
        self.state = state
        self.input = input
        self.output = output
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        title = try c.decodeIfPresent(String.self, forKey: .title) ?? ""
        kind = try c.decodeIfPresent(String.self, forKey: .kind) ?? ""
        state = try c.decodeIfPresent(ToolState.self, forKey: .state) ?? .pending
        input = try c.decodeIfPresent(String.self, forKey: .input) ?? ""
        output = try c.decodeIfPresent(String.self, forKey: .output) ?? ""
    }
}

struct SmidviFile: Codable, Equatable, Identifiable, Sendable {
    let id: String
    let name: String
    let mime: String
    let size: UInt64

    init(id: String, name: String, mime: String, size: UInt64) {
        self.id = id
        self.name = name
        self.mime = mime
        self.size = size
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        mime = try c.decodeIfPresent(String.self, forKey: .mime) ?? "application/octet-stream"
        size = try c.decodeIfPresent(UInt64.self, forKey: .size) ?? 0
    }

    var isImage: Bool { SmidviHelpers.fileKind(of: self) == .image }
    var isVideo: Bool { SmidviHelpers.fileKind(of: self) == .video }
    var isGif: Bool { SmidviHelpers.isGif(self) }
    var isNativeVideo: Bool { SmidviHelpers.isNativeVideo(self) }
    var isPdf: Bool { SmidviHelpers.fileKind(of: self) == .pdf }
    var isText: Bool { SmidviHelpers.fileKind(of: self) == .text }
}

struct FileEntry: Codable, Identifiable, Equatable, Sendable {
    let file: SmidviFile
    let at: Int64
    let chat: String?
    let chat_title: String
    let agent: String?
    let message: String?

    var id: String { file.id }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        file = try c.decode(SmidviFile.self, forKey: .file)
        at = try c.decodeIfPresent(Int64.self, forKey: .at) ?? 0
        chat = try c.decodeIfPresent(String.self, forKey: .chat)
        chat_title = try c.decodeIfPresent(String.self, forKey: .chat_title) ?? ""
        agent = try c.decodeIfPresent(String.self, forKey: .agent)
        message = try c.decodeIfPresent(String.self, forKey: .message)
    }
}

struct PlanStep: Codable, Equatable, Sendable {
    let text: String
    let state: ToolState

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        text = try c.decodeIfPresent(String.self, forKey: .text) ?? ""
        state = try c.decodeIfPresent(ToolState.self, forKey: .state) ?? .pending
    }
}

enum Part: Codable, Equatable, Sendable {
    case text(String)
    case thought(String)
    case tool(ToolPart)
    case file(SmidviFile)
    case plan([PlanStep])
    case notice(level: NoticeLevel, text: String)

    private enum CodingKeys: String, CodingKey { case text, thought, tool, file, plan, notice }
    private struct NoticeBody: Codable { let level: NoticeLevel; let text: String }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if let v = try c.decodeIfPresent(String.self, forKey: .text) {
            self = .text(v)
        } else if let v = try c.decodeIfPresent(String.self, forKey: .thought) {
            self = .thought(v)
        } else if let v = try c.decodeIfPresent(ToolPart.self, forKey: .tool) {
            self = .tool(v)
        } else if let v = try c.decodeIfPresent(SmidviFile.self, forKey: .file) {
            self = .file(v)
        } else if let v = try c.decodeIfPresent([PlanStep].self, forKey: .plan) {
            self = .plan(v)
        } else if let v = try c.decodeIfPresent(NoticeBody.self, forKey: .notice) {
            self = .notice(level: v.level, text: v.text)
        } else {
            self = .text("")
        }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .text(let s): try c.encode(s, forKey: .text)
        case .thought(let s): try c.encode(s, forKey: .thought)
        case .tool(let t): try c.encode(t, forKey: .tool)
        case .file(let f): try c.encode(f, forKey: .file)
        case .plan(let p): try c.encode(p, forKey: .plan)
        case .notice(let level, let text):
            try c.encode(NoticeBody(level: level, text: text), forKey: .notice)
        }
    }

    var isStep: Bool {
        switch self {
        case .tool, .thought: return true
        default: return false
        }
    }
}

struct ChatMessage: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let seq: Int64
    let chat: String
    let author: Author
    let at: Int64
    var state: MessageState
    var parts: [Part]

    init(id: String, seq: Int64 = 0, chat: String, author: Author, at: Int64 = 0, state: MessageState = .done, parts: [Part]) {
        self.id = id
        self.seq = seq
        self.chat = chat
        self.author = author
        self.at = at
        self.state = state
        self.parts = parts
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        seq = try c.decodeIfPresent(Int64.self, forKey: .seq) ?? 0
        chat = try c.decodeIfPresent(String.self, forKey: .chat) ?? ""
        author = try c.decodeIfPresent(Author.self, forKey: .author) ?? .smidvi
        at = try c.decodeIfPresent(Int64.self, forKey: .at) ?? 0
        state = try c.decodeIfPresent(MessageState.self, forKey: .state) ?? .done
        parts = try c.decodeIfPresent([Part].self, forKey: .parts) ?? []
    }

    var plainText: String {
        parts.compactMap { part -> String? in
            if case .text(let s) = part {
                let t = s.trimmingCharacters(in: .whitespacesAndNewlines)
                return t.isEmpty ? nil : t
            }
            return nil
        }.joined(separator: "\n\n")
    }
}

struct QuestionChoice: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let name: String
    let kind: String

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        kind = try c.decodeIfPresent(String.self, forKey: .kind) ?? ""
    }
}

struct Question: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let chat: String
    let agent: String
    let title: String
    let detail: String
    let choices: [QuestionChoice]
    let kind: QuestionKind

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        chat = try c.decodeIfPresent(String.self, forKey: .chat) ?? ""
        agent = try c.decodeIfPresent(String.self, forKey: .agent) ?? ""
        title = try c.decodeIfPresent(String.self, forKey: .title) ?? ""
        detail = try c.decodeIfPresent(String.self, forKey: .detail) ?? ""
        choices = try c.decodeIfPresent([QuestionChoice].self, forKey: .choices) ?? []
        kind = try c.decodeIfPresent(QuestionKind.self, forKey: .kind) ?? .choice
    }
}

struct BrainSettingChoice: Codable, Equatable, Identifiable, Sendable {
    let value: String
    let name: String
    let description: String
    let group: String
    var id: String { value }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        value = try c.decodeIfPresent(String.self, forKey: .value) ?? ""
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        description = try c.decodeIfPresent(String.self, forKey: .description) ?? ""
        group = try c.decodeIfPresent(String.self, forKey: .group) ?? ""
    }
}

struct BrainSetting: Codable, Equatable, Identifiable, Sendable {
    let id: String
    let name: String
    let description: String
    let category: String
    let value: JSONValue
    let choices: [BrainSettingChoice]

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        description = try c.decodeIfPresent(String.self, forKey: .description) ?? ""
        category = try c.decodeIfPresent(String.self, forKey: .category) ?? ""
        value = try c.decodeIfPresent(JSONValue.self, forKey: .value) ?? .null
        choices = try c.decodeIfPresent([BrainSettingChoice].self, forKey: .choices) ?? []
    }
}

struct Brain: Codable, Equatable, Identifiable, Sendable {
    let id: String
    let name: String
    let settings: [BrainSetting]
    let problem: String

    init(id: String = "", name: String = "", settings: [BrainSetting] = [], problem: String = "") {
        self.id = id
        self.name = name
        self.settings = settings
        self.problem = problem
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        settings = try c.decodeIfPresent([BrainSetting].self, forKey: .settings) ?? []
        problem = try c.decodeIfPresent(String.self, forKey: .problem) ?? ""
    }
}

struct ComputerStatus: Codable, Equatable, Sendable {
    let mode: RightsMode
    let exists: Bool
    let running: Bool
    let used_bytes: UInt64
    let limit_bytes: UInt64
    let problem: String

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        mode = try c.decodeIfPresent(RightsMode.self, forKey: .mode) ?? .shielded
        exists = try c.decodeIfPresent(Bool.self, forKey: .exists) ?? false
        running = try c.decodeIfPresent(Bool.self, forKey: .running) ?? false
        used_bytes = try c.decodeIfPresent(UInt64.self, forKey: .used_bytes) ?? 0
        limit_bytes = try c.decodeIfPresent(UInt64.self, forKey: .limit_bytes) ?? 0
        problem = try c.decodeIfPresent(String.self, forKey: .problem) ?? ""
    }
}

struct FoundMessage: Codable, Identifiable, Equatable, Sendable {
    let chat: String
    let message: String
    let author: Author
    let at: Int64
    let text: String
    var id: String { "\(chat):\(message)" }
}

// MARK: - Workspace: Memories, Routines, Skills, Accounts, SSH, Push, Secrets

struct MemoryItem: Codable, Identifiable, Equatable, Sendable {
    var id: String
    var agent: String?
    var text: String
    var at: Int64

    init(id: String = "", agent: String? = nil, text: String = "", at: Int64 = 0) {
        self.id = id
        self.agent = agent
        self.text = text
        self.at = at
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        agent = try c.decodeIfPresent(String.self, forKey: .agent)
        text = try c.decodeIfPresent(String.self, forKey: .text) ?? ""
        at = try c.decodeIfPresent(Int64.self, forKey: .at) ?? 0
    }
}

enum RoutineWhen: Codable, Equatable, Sendable {
    case every(minutes: UInt32)
    case daily(hour: UInt8, minute: UInt8, days: [UInt8])
    case once(at: Int64)
    case called

    private enum CodingKeys: String, CodingKey { case every, daily, once }
    private struct EveryBody: Codable { let minutes: UInt32 }
    private struct DailyBody: Codable { let hour: UInt8; let minute: UInt8; let days: [UInt8] }
    private struct OnceBody: Codable { let at: Int64 }

    init(from decoder: Decoder) throws {
        if let s = try? decoder.singleValueContainer(), let raw = try? s.decode(String.self), raw == "called" {
            self = .called
            return
        }
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if let v = try c.decodeIfPresent(EveryBody.self, forKey: .every) {
            self = .every(minutes: v.minutes)
        } else if let v = try c.decodeIfPresent(DailyBody.self, forKey: .daily) {
            self = .daily(hour: v.hour, minute: v.minute, days: v.days)
        } else if let v = try c.decodeIfPresent(OnceBody.self, forKey: .once) {
            self = .once(at: v.at)
        } else {
            self = .daily(hour: 9, minute: 0, days: [])
        }
    }

    func encode(to encoder: Encoder) throws {
        switch self {
        case .called:
            var s = encoder.singleValueContainer()
            try s.encode("called")
        case .every(let minutes):
            var c = encoder.container(keyedBy: CodingKeys.self)
            try c.encode(EveryBody(minutes: minutes), forKey: .every)
        case .daily(let hour, let minute, let days):
            var c = encoder.container(keyedBy: CodingKeys.self)
            try c.encode(DailyBody(hour: hour, minute: minute, days: days), forKey: .daily)
        case .once(let at):
            var c = encoder.container(keyedBy: CodingKeys.self)
            try c.encode(OnceBody(at: at), forKey: .once)
        }
    }
}

struct Routine: Codable, Identifiable, Equatable, Sendable {
    var id: String
    var name: String
    var agent: String
    var prompt: String
    var when: RoutineWhen
    var on: Bool
    var next: Int64?
    var last: Int64?
    var chat: String?
    var hook: String?

    init(
        id: String = "",
        name: String = "",
        agent: String = "",
        prompt: String = "",
        when: RoutineWhen = .daily(hour: 9, minute: 0, days: []),
        on: Bool = true,
        next: Int64? = nil,
        last: Int64? = nil,
        chat: String? = nil,
        hook: String? = nil
    ) {
        self.id = id
        self.name = name
        self.agent = agent
        self.prompt = prompt
        self.when = when
        self.on = on
        self.next = next
        self.last = last
        self.chat = chat
        self.hook = hook
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        agent = try c.decodeIfPresent(String.self, forKey: .agent) ?? ""
        prompt = try c.decodeIfPresent(String.self, forKey: .prompt) ?? ""
        when = try c.decodeIfPresent(RoutineWhen.self, forKey: .when) ?? .daily(hour: 9, minute: 0, days: [])
        on = try c.decodeIfPresent(Bool.self, forKey: .on) ?? false
        next = try c.decodeIfPresent(Int64.self, forKey: .next)
        last = try c.decodeIfPresent(Int64.self, forKey: .last)
        chat = try c.decodeIfPresent(String.self, forKey: .chat)
        hook = try c.decodeIfPresent(String.self, forKey: .hook)
    }
}

struct SkillInfo: Codable, Identifiable, Equatable, Sendable {
    var id: String
    var name: String
    var description: String
    var on: Bool
    var all_agents: Bool
    var agents: [String]
    var at: Int64
    var updated: Int64

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        description = try c.decodeIfPresent(String.self, forKey: .description) ?? ""
        on = try c.decodeIfPresent(Bool.self, forKey: .on) ?? false
        all_agents = try c.decodeIfPresent(Bool.self, forKey: .all_agents) ?? true
        agents = try c.decodeIfPresent([String].self, forKey: .agents) ?? []
        at = try c.decodeIfPresent(Int64.self, forKey: .at) ?? 0
        updated = try c.decodeIfPresent(Int64.self, forKey: .updated) ?? 0
    }
}

struct Skill: Codable, Identifiable, Equatable, Sendable {
    var id: String
    var name: String
    var description: String
    var body: String
    var on: Bool
    var all_agents: Bool
    var agents: [String]
    var at: Int64
    var updated: Int64

    init(
        id: String = "",
        name: String = "",
        description: String = "",
        body: String = "",
        on: Bool = true,
        all_agents: Bool = true,
        agents: [String] = [],
        at: Int64 = 0,
        updated: Int64 = 0
    ) {
        self.id = id
        self.name = name
        self.description = description
        self.body = body
        self.on = on
        self.all_agents = all_agents
        self.agents = agents
        self.at = at
        self.updated = updated
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        description = try c.decodeIfPresent(String.self, forKey: .description) ?? ""
        body = try c.decodeIfPresent(String.self, forKey: .body) ?? ""
        on = try c.decodeIfPresent(Bool.self, forKey: .on) ?? false
        all_agents = try c.decodeIfPresent(Bool.self, forKey: .all_agents) ?? true
        agents = try c.decodeIfPresent([String].self, forKey: .agents) ?? []
        at = try c.decodeIfPresent(Int64.self, forKey: .at) ?? 0
        updated = try c.decodeIfPresent(Int64.self, forKey: .updated) ?? 0
    }
}

struct SkillProposal: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let agent: String
    let name: String
    let description: String
    let body: String
    let why: String
    let target: String?
    let at: Int64

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        agent = try c.decodeIfPresent(String.self, forKey: .agent) ?? ""
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        description = try c.decodeIfPresent(String.self, forKey: .description) ?? ""
        body = try c.decodeIfPresent(String.self, forKey: .body) ?? ""
        why = try c.decodeIfPresent(String.self, forKey: .why) ?? ""
        target = try c.decodeIfPresent(String.self, forKey: .target)
        at = try c.decodeIfPresent(Int64.self, forKey: .at) ?? 0
    }
}

struct LibrarySource: Codable, Equatable, Sendable {
    let name: String
    let repo: String
    let root: String
    let commit: String
    let local: String
}

struct LibrarySkill: Codable, Identifiable, Equatable, Sendable {
    let name: String
    let description: String
    let source: Int
    let path: String
    let extra: UInt32
    let index: Int
    var id: Int { index }
}

struct LibraryResult: Codable, Equatable, Sendable {
    let sources: [LibrarySource]
    let skills: [LibrarySkill]
    let total: Int
    let matched: Int
    let problem: String

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        sources = try c.decodeIfPresent([LibrarySource].self, forKey: .sources) ?? []
        skills = try c.decodeIfPresent([LibrarySkill].self, forKey: .skills) ?? []
        total = try c.decodeIfPresent(Int.self, forKey: .total) ?? 0
        matched = try c.decodeIfPresent(Int.self, forKey: .matched) ?? 0
        problem = try c.decodeIfPresent(String.self, forKey: .problem) ?? ""
    }
}

struct OfferPart: Decodable, Equatable, Sendable {
    let name: String
    let description: String
}

/// A ready agent in the marketplace, before it is added.
struct AgentOffer: Decodable, Equatable, Sendable, Identifiable {
    let id: String
    let name: String
    let category: String
    let color: String
    let accessory: Accessory
    let summary: String
    let job: String
    let not_job: String
    let limit: String
    let starters: [String]
    let needs: [String]
    let instructions: String
    let skills: [OfferPart]
    let routines: [OfferPart]
}

struct SkillPreview: Codable, Equatable, Sendable {
    let name: String
    let description: String
    let body: String
    let source: String
    let files: UInt32
    let library: Int?

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        description = try c.decodeIfPresent(String.self, forKey: .description) ?? ""
        body = try c.decodeIfPresent(String.self, forKey: .body) ?? ""
        source = try c.decodeIfPresent(String.self, forKey: .source) ?? ""
        files = try c.decodeIfPresent(UInt32.self, forKey: .files) ?? 0
        library = try c.decodeIfPresent(Int.self, forKey: .library)
    }
}

struct Account: Codable, Identifiable, Equatable, Sendable {
    static func modelSelection(_ pool: [String], preferred: String, limit: Int) -> [String] {
        let name = preferred.trimmingCharacters(in: .whitespacesAndNewlines)
        var picked = Array(pool.prefix(limit))
        if !name.isEmpty && !picked.contains(name) {
            picked.insert(name, at: 0)
        }
        return Array(picked.prefix(limit))
    }

    let id: String
    let service: AIService
    let name: String
    let kind: AccountKind
    let status: AccountStatus
    let detail: String
    let problem: String
    let at: Int64
    let checked: Int64?
    let generation: UInt64
    let note: String
    let base_url: String
    let model: String
    let models: [String]
    let provider: String
    var meters: [Meter] = []
    var metered: Int64?
    var resting: Int64?
    var rest_why = ""
    var paused = false

    func isResting(at now: Int64 = Int64(Date().timeIntervalSince1970 * 1000)) -> Bool { (resting ?? 0) > now }

    init(
        id: String = "",
        service: AIService = .claude,
        name: String = "",
        kind: AccountKind = .login,
        status: AccountStatus = .connected,
        detail: String = "",
        problem: String = "",
        at: Int64 = 0,
        checked: Int64? = nil,
        generation: UInt64 = 0,
        note: String = "",
        base_url: String = "",
        model: String = "",
        models: [String] = [],
        provider: String = ""
    ) {
        self.id = id
        self.service = service
        self.name = name
        self.kind = kind
        self.status = status
        self.detail = detail
        self.problem = problem
        self.at = at
        self.checked = checked
        self.generation = generation
        self.note = note
        self.base_url = base_url
        self.model = model
        self.models = models
        self.provider = provider
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        service = try c.decodeIfPresent(AIService.self, forKey: .service) ?? .claude
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        kind = try c.decodeIfPresent(AccountKind.self, forKey: .kind) ?? .login
        status = try c.decodeIfPresent(AccountStatus.self, forKey: .status) ?? .problem
        detail = try c.decodeIfPresent(String.self, forKey: .detail) ?? ""
        problem = try c.decodeIfPresent(String.self, forKey: .problem) ?? ""
        at = try c.decodeIfPresent(Int64.self, forKey: .at) ?? 0
        checked = try c.decodeIfPresent(Int64.self, forKey: .checked)
        generation = try c.decodeIfPresent(UInt64.self, forKey: .generation) ?? 0
        note = try c.decodeIfPresent(String.self, forKey: .note) ?? ""
        base_url = try c.decodeIfPresent(String.self, forKey: .base_url) ?? ""
        model = try c.decodeIfPresent(String.self, forKey: .model) ?? ""
        models = try c.decodeIfPresent([String].self, forKey: .models) ?? []
        provider = try c.decodeIfPresent(String.self, forKey: .provider) ?? ""
        meters = try c.decodeIfPresent([Meter].self, forKey: .meters) ?? []
        metered = try c.decodeIfPresent(Int64.self, forKey: .metered)
        resting = try c.decodeIfPresent(Int64.self, forKey: .resting)
        rest_why = try c.decodeIfPresent(String.self, forKey: .rest_why) ?? ""
        paused = try c.decodeIfPresent(Bool.self, forKey: .paused) ?? false
    }
}

struct SshServer: Codable, Identifiable, Equatable, Sendable {
    var id: String
    var name: String
    var host: String
    var port: UInt16
    var user: String
    var host_key: String
    var fingerprint: String
    var agents: [String]
    var verified: Bool
    var at: Int64
    var updated: Int64

    init(
        id: String = "",
        name: String = "",
        host: String = "",
        port: UInt16 = 22,
        user: String = "",
        host_key: String = "",
        fingerprint: String = "",
        agents: [String] = [],
        verified: Bool = false,
        at: Int64 = 0,
        updated: Int64 = 0
    ) {
        self.id = id
        self.name = name
        self.host = host
        self.port = port
        self.user = user
        self.host_key = host_key
        self.fingerprint = fingerprint
        self.agents = agents
        self.verified = verified
        self.at = at
        self.updated = updated
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        host = try c.decodeIfPresent(String.self, forKey: .host) ?? ""
        port = try c.decodeIfPresent(UInt16.self, forKey: .port) ?? 22
        user = try c.decodeIfPresent(String.self, forKey: .user) ?? ""
        host_key = try c.decodeIfPresent(String.self, forKey: .host_key) ?? ""
        fingerprint = try c.decodeIfPresent(String.self, forKey: .fingerprint) ?? ""
        agents = try c.decodeIfPresent([String].self, forKey: .agents) ?? []
        verified = try c.decodeIfPresent(Bool.self, forKey: .verified) ?? false
        at = try c.decodeIfPresent(Int64.self, forKey: .at) ?? 0
        updated = try c.decodeIfPresent(Int64.self, forKey: .updated) ?? 0
    }
}

struct SshAgentKey: Codable, Equatable, Sendable {
    let agent: String
    let `public`: String
    let fingerprint: String
    let at: Int64
}

struct SshHostKey: Codable, Equatable, Sendable {
    let host: String
    let port: UInt16
    let host_key: String
    let fingerprint: String
}

struct SecretInfo: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let name: String
    let agents: [String]
    let at: Int64
    let updated: Int64
}

struct PushState: Codable, Equatable, Sendable {
    var public_key: String
    var subscribed: Bool
    var enabled: Bool
    var notify_text: Bool
    var muted: [String]
    var problem: String

    init(public_key: String = "", subscribed: Bool = false, enabled: Bool = false, notify_text: Bool = false, muted: [String] = [], problem: String = "") {
        self.public_key = public_key
        self.subscribed = subscribed
        self.enabled = enabled
        self.notify_text = notify_text
        self.muted = muted
        self.problem = problem
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        public_key = try c.decodeIfPresent(String.self, forKey: .public_key) ?? ""
        subscribed = try c.decodeIfPresent(Bool.self, forKey: .subscribed) ?? false
        enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? false
        notify_text = try c.decodeIfPresent(Bool.self, forKey: .notify_text) ?? false
        muted = try c.decodeIfPresent([String].self, forKey: .muted) ?? []
        problem = try c.decodeIfPresent(String.self, forKey: .problem) ?? ""
    }
}

struct PushResult: Codable, Equatable, Sendable {
    let ok: Bool
    let problem: String
}

// MARK: - Settings, Vault, Members, Roles, Storage, Audit

struct NotificationException: Codable, Equatable, Sendable {
    var target: String
    var mute: Bool
}

struct Shortcut: Codable, Identifiable, Equatable, Sendable {
    var action: String
    var keys: String
    var id: String { action }
}

struct Profile: Codable, Equatable, Sendable {
    var id: String = ""
    var name: String = ""
    var display_name: String = ""
    var bio: String = ""
    var avatar_file: String = ""
    var share_enabled: Bool = false
    var share_id: String = ""
    var updated: Int64 = 0
}

struct ProfileEdit: Codable, Equatable, Sendable {
    var display_name: String
    var bio: String
    var avatar_file: String
    var share_enabled: Bool
}

struct ActivityDay: Codable, Identifiable, Equatable, Sendable {
    let day: String
    let count: UInt32
    var id: String { day }
}

struct UsageSlice: Codable, Identifiable, Equatable, Sendable {
    let name: String
    let value: UInt64
    var id: String { name }
}

struct TeammateUsage: Codable, Identifiable, Equatable, Sendable {
    let agent: String
    let name: String
    let tokens: UInt64
    let messages: UInt64
    var id: String { agent }
}

struct ProfileStats: Codable, Equatable, Sendable {
    var tokens_total: UInt64 = 0
    var tokens_year: UInt64 = 0
    var tokens_today: UInt64 = 0
    var tokens_estimated: Bool = false
    var busiest_day: String = ""
    var busiest_day_tokens: UInt64 = 0
    var messages_total: UInt64 = 0
    var messages_year: UInt64 = 0
    var current_streak: UInt32 = 0
    var longest_streak: UInt32 = 0
    var longest_from: String = ""
    var longest_to: String = ""
    var active_days_year: UInt32 = 0
    var heatmap: [ActivityDay] = []
    var providers: [UsageSlice] = []
    var models: [UsageSlice] = []
    var teammates: [TeammateUsage] = []
    var costs: [CostSlice]?
}

struct ProactivitySettings: Codable, Equatable, Sendable {
    var enabled: Bool = false
    var deadlines: Bool = true
    var answers: Bool = true
    var next_steps: Bool = true
    var ideas: Bool = false
    var ongoing: Bool = true
    var notifications: Bool = true
    var sources: [String] = []
    var servers: [String] = []
    var primary_agent: String = ""
    var updated: Int64 = 0
    var interval_minutes: UInt32 = 60
    var last_run: Int64? = nil
}

struct ProviderInfo: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let name: String
    let kind: String
    let connected: Bool
    let accounts: UInt32
    let detail: String
    let update_state: String
    let models: [String]
    var version: String?
    var agents: UInt32?
    var options: ProviderOptions?
    var can: ProviderCan?
    var choices: [BrainSettingChoice]?
}

struct ProviderCheck: Codable, Equatable, Sendable {
    let id: String
    let name: String
    let version: String
    let status: String
    let detail: String
    let checked_at: Int64
}

struct LocalModel: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let provider: String
    let name: String
    let endpoint: String
}

struct AcpAgent: Codable, Identifiable, Equatable, Sendable {
    var id: String = ""
    var name: String = ""
    var command: String = ""
    var args: [String] = []
    var description: String = ""
    var at: Int64 = 0
    var updated: Int64 = 0
}

struct AgentAccess: Codable, Equatable, Sendable {
    var agent: String
    var access: RoleAccess
}

struct AgentVoice: Codable, Equatable, Sendable {
    var agent: String
    var speech: String
    var answer: String
}

struct AgentPolicyOverride: Codable, Equatable, Sendable {
    var agent: String
    var local_scripts: Bool? = nil
    var start_new_chats: Bool? = nil
    var plan_before_long_tasks: Bool? = nil
    var steer_while_working: String? = nil
}

struct StorageSettings: Codable, Equatable, Sendable {
    var auto_cleanup: Bool = false
    var max_total_bytes: UInt64 = 0
    var cleanup_after_hours: UInt32 = 24
    var updated: Int64 = 0
}

struct StorageCategory: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let name: String
    let bytes: UInt64
}

struct AgentStorage: Codable, Identifiable, Equatable, Sendable {
    let agent: String
    let name: String
    let bytes: UInt64
    let files: UInt32
    let chats: UInt32
    var id: String { agent }
}

struct StorageView: Codable, Equatable, Sendable {
    var total_bytes: UInt64 = 0
    var disk_free_bytes: UInt64 = 0
    var measured_at: Int64 = 0
    var categories: [StorageCategory] = []
    var agents: [AgentStorage] = []
    var settings: StorageSettings = StorageSettings()
}

struct StorageCandidate: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let kind: String
    let name: String
    let bytes: UInt64
    let at: Int64
    let reason: String
}

struct StorageCleanupPreview: Codable, Equatable, Sendable {
    let id: String
    let generated_at: Int64
    let total_bytes: UInt64
    let planned_bytes: UInt64
    let keep_bytes: UInt64
    let candidates: [StorageCandidate]
    let note: String
}

struct StorageCleanupResult: Codable, Equatable, Sendable {
    let preview_id: String
    let freed_bytes: UInt64
    let removed: UInt32
    let skipped: UInt32
    let at: Int64
}

struct UpdateSettings: Codable, Equatable, Sendable {
    var check_on_start: Bool = false
    var updated: Int64 = 0
}

struct UpdateView: Codable, Equatable, Sendable {
    var current_version: String = ""
    var host_managed: Bool = true
    var detail: String = ""
    var checked_at: Int64? = nil
    var settings: UpdateSettings = UpdateSettings()
    var latest_version: String = ""
    var update_available: Bool = false
    var check_error: String = ""
    var release_url: String = ""
}

struct ExternalDesktopSettings: Codable, Equatable, Sendable {
    var access: ExternalDesktop = .nobody
    var updated: Int64 = 0
}

struct GoogleAppsSettings: Codable, Equatable, Sendable {
    var enabled: Bool = false
    var updated: Int64 = 0
}

struct BrowserProfile: Codable, Identifiable, Equatable, Sendable {
    var id: String = ""
    var name: String = ""
    var agent: String = ""
    var proxy: String = ""
    var user_agent: String = ""
    var enabled: Bool = true
    var at: Int64 = 0
    var updated: Int64 = 0
}

struct Site: Codable, Identifiable, Equatable, Sendable {
    var id: String = ""
    var name: String = ""
    var url: String = ""
    var note: String = ""
    var agents: [String] = []
    var at: Int64 = 0
    var updated: Int64 = 0
}

struct McpRule: Codable, Identifiable, Equatable, Sendable {
    var id: String = ""
    var name: String = ""
    var server: String = ""
    var agents: [String] = []
    var access: RoleAccess = .chat
}

struct McpAccessSettings: Codable, Equatable, Sendable {
    var enabled: Bool = false
    var rules: [McpRule] = []
    var updated: Int64 = 0
}

struct FeatureFlag: Codable, Identifiable, Equatable, Sendable {
    var id: String
    var enabled: Bool
    var description: String
}

struct ExperimentalSettings: Codable, Equatable, Sendable {
    var flags: [FeatureFlag] = []
    var updated: Int64 = 0
}

struct Invite: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let label: String
    let role: String
    let until: Int64
    let max_uses: UInt32
    let uses: UInt32
    let revoked: Bool
    let at: Int64
}

struct InviteMade: Codable, Equatable, Sendable {
    let invite: Invite
    let code: String
}

struct BillingSettings: Codable, Equatable, Sendable {
    var credits_enabled: Bool = false
    var balance: UInt64 = 0
    var ask_above: UInt64 = 50
    var updated: Int64 = 0
}

struct BillingView: Codable, Equatable, Sendable {
    var settings: BillingSettings = BillingSettings()
    var usage: ProfileStats = ProfileStats()
}

struct Member: Codable, Identifiable, Equatable, Sendable {
    var id: String = ""
    var name: String = ""
    var role: String = "viewer"
    var owner: Bool = false
    var at: Int64 = 0
    var active: Bool = true
    var allowed_agents: [String] = []
    var full_agents: [String]? = nil
    var limits: [String: MemberLimits]? = nil
    var updated: Int64 = 0
}

struct MemberEdit: Codable, Equatable, Sendable {
    var id: String
    var name: String
    var role: String
    var active: Bool
    var allowed_agents: [String]
    var full_agents: [String] = []
    var limits: [String: MemberLimits]? = nil
}

struct MemoryReview: Codable, Equatable, Sendable {
    let agent: String
    let turns: UInt32
    let memories: UInt32
    let due: Bool
    let note: String
}

struct ProactiveRun: Codable, Equatable, Sendable {
    let ran: Bool
    let agent: String
    let chat: String
    let reason: String
    let at: Int64
}

struct SpeechStatus: Codable, Equatable, Sendable {
    let live_codex: Bool
    let live_gemini: Bool
    let gemini_key_set: Bool
    let speech_to_text_model: String
    let voices: [AgentVoice]
    let available: Bool
    let note: String
}

struct ConnectionsView: Codable, Equatable, Sendable {
    let accounts_connected: UInt32
    let accounts_total: UInt32
    let ssh_servers: UInt32
    let browser_profiles: UInt32
    let sites: UInt32
    let mcp_rules: UInt32
    let google_enabled: Bool
    let email_enabled: Bool
    let signal_server: String
    let external_desktop: ExternalDesktop
    let update_checked_at: Int64?
    let note: String
}

struct TotpCode: Codable, Equatable, Sendable {
    let item_id: String
    let item_name: String
    let code: String
    let seconds_left: UInt32
    let period: UInt32
    let digits: UInt32
    let at: Int64
}

struct Role: Codable, Identifiable, Equatable, Sendable {
    var id: String = ""
    var name: String = ""
    var description: String = ""
    var builtin: Bool = false
    var agents: [AgentAccess] = []
    var at: Int64 = 0
    var updated: Int64 = 0
}

struct AuditEntry: Codable, Identifiable, Equatable, Sendable {
    let id: String
    let at: Int64
    let actor: String
    let action: String
    let target: String
    let before: String
    let after: String
}

struct AuditPage: Codable, Equatable, Sendable {
    let entries: [AuditEntry]
    let more: Bool
}

struct VaultItem: Codable, Identifiable, Equatable, Sendable {
    var id: String = ""
    var name: String = ""
    var kind: VaultKind = .login
    var username: String = ""
    var url: String = ""
    var env_name: String = ""
    var agents: [String] = []
    var secret_names: [String] = []
    var at: Int64 = 0
    var updated: Int64 = 0

    var hasTotp: Bool {
        secret_names.contains { ["two_step_key", "totp", "two_factor_key"].contains($0) }
    }
}

struct VaultField: Codable, Equatable, Sendable {
    var name: String
    var change: SecretChange
}

struct VaultItemInput: Codable, Equatable, Sendable {
    var id: String
    var name: String
    var kind: VaultKind
    var username: String
    var url: String
    var env_name: String
    var agents: [String]
    var fields: [VaultField]
}

struct VaultImport: Codable, Equatable, Sendable {
    let imported: UInt32
    let skipped: UInt32
}

struct NotificationPrefs: Codable, Equatable, Sendable {
    var questions: Bool = true
    var approvals: Bool = true
    var signin_requests: Bool = true
    var browser_handoffs: Bool = true
    var answers: Bool = true
    var failures: Bool = true
    var routine_results: Bool = true
    var thread_replies: Bool = true
    var only_my_agents: Bool = false
    var exceptions: [NotificationException] = []
    var share_usage_metadata: Bool = false
    var away_only: Bool = false
    var away_after_seconds: UInt32 = 30
    var task_sound: String = "none"
    var action_sound: String = "none"
    var proactivity: Bool = true
}

struct PersonalSettings: Codable, Equatable, Sendable {
    var send_key: SendKey = .enter
    var chat_sort: ChatSort = .unreadFirst
    var show_steps: Bool = false
    var show_acp_notices: Bool = false
    var compact_messages: Bool = false
    var share_referrer: Bool = false
    var language: LanguageChoice = .en
    var theme: ThemeChoice = .system
    var bubble_style: BubbleStyle = .full
    var chat_background: String = "default"
    var text_weight: SizeChoice = .normal
    var letter_spacing: SpacingChoice = .normal
    var chat_text_size: SizeChoice = .normal
    var chat_line_height: SpacingChoice = .normal
    var chat_width: WidthChoice = .standard
    var wallpaper_file: String = ""
    var glass: Bool = true
    var moving_faces: Bool = true
    var pixel_animations: Bool = true
    var start_animation: Bool = true
    var push_to_talk: [String] = []
    var live_codex: Bool = false
    var live_codex_model: String = ""
    var live_codex_account: String = ""
    var live_gemini: Bool = false
    var notifications: NotificationPrefs = NotificationPrefs()
}

struct ProviderSettings: Codable, Equatable, Sendable {
    var default_provider: String = ""
    var default_model: String = ""
    var default_effort: String = ""
    var auto_discover_local: Bool = false
    var scan_hosts: [String] = []
    var providers: [ProviderInfo] = []
    var local_models: [LocalModel] = []
    var acp_agents: [AcpAgent] = []
    var refreshed_at: Int64? = nil
    var note: String = ""
}

struct PersonalitySettings: Codable, Equatable, Sendable {
    var answer_style: AnswerStyle = .natural
    var own_behavior: Bool = true
    var about_me: String = ""
    var rules: String = ""
    var updated: Int64 = 0
}

struct AgentDefaults: Codable, Equatable, Sendable {
    var timezone: String = ""
    var threads_total: UInt32 = 0
    var parallel_per_agent: UInt32 = 4
    var max_agents: UInt32 = 100
    var credits_enabled: Bool = false
    var ask_above_credits: UInt32 = 50
    var local_scripts: Bool = false
    var start_new_chats: Bool = true
    var plan_before_long_tasks: Bool = true
    var steer_while_working: String = "steer"
    var include_in_commits: Bool = false
    var speech_to_text_model: String = "tinyasr"
    var gemini_key_set: Bool = false
    var agents: [AgentPolicyOverride] = []
    var voices: [AgentVoice] = []
    var updated: Int64 = 0
}

struct ServerGeneral: Codable, Equatable, Sendable {
    var server_name: String = "Smidvi"
    var server_logo: String = ""
    var signal_server: String = "auto"
    var external_content: Bool = false
    var email_enabled: Bool = false
    var updated: Int64 = 0
}

struct MemorySettings: Codable, Equatable, Sendable {
    var memories_per_agent: UInt32 = 512
    var review_every_turns: UInt32 = 10
    var skills_per_agent: UInt32 = 128
    var skill_learning: SkillLearning = .ask
    var learn_from_browser: Bool = false
    var updated: Int64 = 0
}

struct SettingsSnapshot: Codable, Equatable, Sendable {
    var profile: Profile = Profile()
    var stats: ProfileStats = ProfileStats()
    var preferences: PersonalSettings = PersonalSettings()
    var shortcuts: [Shortcut] = []
    var proactivity: ProactivitySettings = ProactivitySettings()
    var server: ServerGeneral = ServerGeneral()
    var providers: ProviderSettings = ProviderSettings()
    var personality: PersonalitySettings = PersonalitySettings()
    var defaults: AgentDefaults = AgentDefaults()
    var memory: MemorySettings = MemorySettings()
    var storage: StorageView = StorageView()
    var updates: UpdateView = UpdateView()
    var external_desktop: ExternalDesktopSettings = ExternalDesktopSettings()
    var google_apps: GoogleAppsSettings = GoogleAppsSettings()
    var browser_profiles: [BrowserProfile] = []
    var sites: [Site] = []
    var mcp_access: McpAccessSettings = McpAccessSettings()
    var experimental: ExperimentalSettings = ExperimentalSettings()
    var invites: [Invite] = []
    var billing: BillingView = BillingView()
    var roles: [Role] = []
    var members: [Member] = []
    var vault_count: UInt32 = 0
    var audit_count: UInt32 = 0
}

struct StartPayload: Codable, Equatable, Sendable {
    let owner: String
    let version: String
    let zone: String
    let rights: RightsMode
    let per_agent: Bool
    let workspace_limits: Bool
    let container: Bool
    let sudo_set: Bool
    let near: String
    let max_upload_mb: UInt64
    let agents: [Agent]
    let chats: [Chat]
    let brains: [Brain]
    let routines: [Routine]
    let skills: [SkillInfo]
    let skill_proposals: [SkillProposal]
    let questions: [Question]
    let working: [[String]]
    let waiting: [[String]]
    let costs: [CostSlice]
    let menu: SidebarMenu
    let people: UInt32
    let member: Member?

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        owner = try c.decodeIfPresent(String.self, forKey: .owner) ?? ""
        version = try c.decodeIfPresent(String.self, forKey: .version) ?? ""
        zone = try c.decodeIfPresent(String.self, forKey: .zone) ?? ""
        rights = try c.decodeIfPresent(RightsMode.self, forKey: .rights) ?? .shielded
        workspace_limits = try c.decodeIfPresent(Bool.self, forKey: .workspace_limits) ?? false
        per_agent = try c.decodeIfPresent(Bool.self, forKey: .per_agent) ?? false
        container = try c.decodeIfPresent(Bool.self, forKey: .container) ?? false
        sudo_set = try c.decodeIfPresent(Bool.self, forKey: .sudo_set) ?? false
        near = try c.decodeIfPresent(String.self, forKey: .near) ?? ""
        max_upload_mb = try c.decodeIfPresent(UInt64.self, forKey: .max_upload_mb) ?? 64
        agents = try c.decodeIfPresent([Agent].self, forKey: .agents) ?? []
        chats = try c.decodeIfPresent([Chat].self, forKey: .chats) ?? []
        brains = try c.decodeIfPresent([Brain].self, forKey: .brains) ?? []
        routines = try c.decodeIfPresent([Routine].self, forKey: .routines) ?? []
        skills = try c.decodeIfPresent([SkillInfo].self, forKey: .skills) ?? []
        skill_proposals = try c.decodeIfPresent([SkillProposal].self, forKey: .skill_proposals) ?? []
        questions = try c.decodeIfPresent([Question].self, forKey: .questions) ?? []
        working = try c.decodeIfPresent([[String]].self, forKey: .working) ?? []
        waiting = try c.decodeIfPresent([[String]].self, forKey: .waiting) ?? []
        costs = try c.decodeIfPresent([CostSlice].self, forKey: .costs) ?? []
        menu = try c.decodeIfPresent(SidebarMenu.self, forKey: .menu) ?? SidebarMenu()
        people = try c.decodeIfPresent(UInt32.self, forKey: .people) ?? 0
        member = try c.decodeIfPresent(Member.self, forKey: .member)
    }
}

struct MessagesPage: Codable, Equatable, Sendable {
    let list: [ChatMessage]
    let more: Bool
}
