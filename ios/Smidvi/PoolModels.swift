// What 0.5.0 added to shared/src/lib.rs: limits, pools, provider options, workflows and email.

import Foundation

struct Meter: Codable, Equatable, Identifiable, Sendable {
    var id = ""
    var label = ""
    var used: Double?
    var window = ""
    var resets: Int64?
    var full = false

    /// The limits of the plan itself, not of one model or of extras.
    var isMain: Bool { !id.contains("/") }
    var percent: Double? { full ? 100 : used.map { min(100, max(0, $0)) } }

    func title(_ l: L10n) -> String {
        guard isMain else { return label }
        switch window {
        case "PT5H": return l.t("5 uur", "5 hours")
        case "P7D": return l.t("Week", "Week")
        default: return label
        }
    }
}

enum PoolOrder: String, Codable, Sendable { case spread, in_order }
enum PromptCache: String, Codable, Sendable { case `default`, short, long }

struct EnvVar: Codable, Equatable, Sendable {
    var name: String
    var value: String
}

struct PoolSettings: Codable, Equatable, Sendable {
    var order: PoolOrder = .spread
    var accounts: [String] = []
    var paused: [String] = []
}

struct ProviderOptions: Codable, Equatable, Sendable {
    var id = ""
    var off = false
    var models: [String] = []
    var env: [EnvVar] = []
    var cache: PromptCache = .default
    var compact_before_expiry = false
    var compact_background = false
    var suggest = false
    var compact_at: UInt64 = 0
    var pool = PoolSettings()
    var updated: Int64 = 0

    /// Reads NAME=value lines. Nothing when a line is wrong.
    static func variables(_ text: String) -> [EnvVar]? {
        var list: [EnvVar] = []
        for raw in text.components(separatedBy: .newlines) {
            let line = raw.trimmingCharacters(in: .whitespaces)
            if line.isEmpty { continue }
            guard let at = line.firstIndex(of: "="), at > line.startIndex else { return nil }
            list.append(EnvVar(name: line[..<at].trimmingCharacters(in: .whitespaces),
                               value: line[line.index(after: at)...].trimmingCharacters(in: .whitespaces)))
        }
        return list
    }

    /// The accounts in the order of the pool. Accounts without a place come last.
    func sorted(_ list: [Account]) -> [Account] {
        pool.accounts.compactMap { id in list.first { $0.id == id } } + list.filter { !pool.accounts.contains($0.id) }
    }
}

struct ProviderCan: Codable, Equatable, Sendable {
    var cache = false
    var compact_at = false
    var compact = false
    var pool = false
}

struct CostSlice: Codable, Equatable, Identifiable, Sendable {
    var provider = ""
    var currency = ""
    var month = 0.0
    var total = 0.0
    var id: String { provider + currency }

    /// The currency with the highest amount this month, all AIs together.
    static func month(_ list: [CostSlice], locale: Locale) -> String {
        var all: [String: Double] = [:]
        for c in list { all[c.currency, default: 0] += c.month }
        guard let most = all.max(by: { $0.value < $1.value }), most.value > 0 else { return "" }
        return money(most.value, most.key, locale: locale)
    }

    static func money(_ amount: Double, _ currency: String, locale: Locale) -> String {
        amount.formatted(.currency(code: currency).locale(locale))
    }
}

struct WorkflowStep: Codable, Equatable, Sendable {
    var agent = ""
    var prompt = ""
    var ask_first = false
}

struct Workflow: Codable, Equatable, Identifiable, Sendable {
    var id = ""
    var name = ""
    var description = ""
    var steps: [WorkflowStep] = []
    var at: Int64 = 0
    var updated: Int64 = 0
    var last: Int64?
}

enum RunState: String, Codable, Sendable {
    case working, waiting, done, failed, stopped
    var isOpen: Bool { self == .working || self == .waiting || self == .failed }
    func title(_ l: L10n) -> String {
        switch self {
        case .working: return l.t("Bezig", "Working")
        case .waiting: return l.t("Wacht op akkoord", "Waits for approval")
        case .done: return l.t("Klaar", "Done")
        case .failed: return l.t("Mislukt", "Failed")
        case .stopped: return l.t("Gestopt", "Stopped")
        }
    }
}

struct WorkflowRun: Codable, Equatable, Identifiable, Sendable {
    var id = ""
    var workflow = ""
    var name = ""
    var chat = ""
    var steps: [WorkflowStep] = []
    var step: UInt32 = 0
    var state: RunState = .working
    var problem = ""
    var at: Int64 = 0
    var ended: Int64?
}

struct WorkflowsPage: Codable, Equatable, Sendable {
    var list: [Workflow] = []
    var runs: [WorkflowRun] = []
}

struct MailAccount: Codable, Equatable, Identifiable, Sendable {
    var id = ""
    var name = ""
    var address = ""
    var user = ""
    var imap_host = ""
    var imap_port: UInt16 = 993
    var smtp_host = ""
    var smtp_port: UInt16 = 587
    var at: Int64 = 0
    var updated: Int64 = 0
}

struct MailHead: Codable, Equatable, Identifiable, Sendable {
    var uid: UInt32 = 0
    var from = ""
    var subject = ""
    var at: Int64 = 0
    var seen = false
    var answered = false
    var id: UInt32 { uid }
}

struct MailPage: Codable, Equatable, Sendable {
    var heads: [MailHead] = []
    var total: UInt32 = 0
    var unread: UInt32 = 0
    var more = false
}

struct MailLetter: Codable, Equatable, Sendable {
    var uid: UInt32 = 0
    var from = ""
    var reply_to = ""
    var to = ""
    var cc = ""
    var subject = ""
    var at: Int64 = 0
    var text = ""
    var files: [SmidviFile] = []
    var cut = false
}

struct MailDraft: Codable, Equatable, Sendable {
    var account = ""
    var to = ""
    var cc = ""
    var subject = ""
    var text = ""
    var answers: UInt32?
}

/// The asks that only carry a few fields, without a type of their own in the app.
enum Asks {
    struct Id: Encodable, Sendable { let id: String }
    struct Provider: Encodable, Sendable { let provider: String }
    struct Run: Encodable, Sendable { let id: String; let input: String }
    struct GoOn: Encodable, Sendable { let run: String; let go: Bool }
    struct SaveMail: Encodable, Sendable { let account: MailAccount; let password: String }
    struct Confirmed: Encodable, Sendable { let id: String; let confirm: Bool }
    struct Inbox: Encodable, Sendable { let account: String; let query: String; let before: UInt32? }
    struct OneMail: Encodable, Sendable { let account: String; let uid: UInt32 }
    struct MarkMail: Encodable, Sendable { let account: String; let uid: UInt32; let action: String }
    struct MailToAgent: Encodable, Sendable { let account: String; let uid: UInt32; let agent: String; let task: String }
}

/// How full one AI is: the account with the most room, as the service reports it.
struct UsageRing: Identifiable, Equatable {
    let service: AIService
    let used: Double
    var id: String { service.rawValue }

    static func all(_ accounts: [Account], now: Int64 = Int64(Date().timeIntervalSince1970 * 1000)) -> [UsageRing] {
        AIService.allCases.compactMap { service in
            let values = accounts.filter { $0.service == service && $0.status == .connected && !$0.paused }.compactMap { a -> Double? in
                if a.isResting(at: now) { return 100 }
                return a.meters.filter(\.isMain).compactMap(\.percent).max()
            }
            return values.min().map { UsageRing(service: service, used: $0) }
        }
    }
}
