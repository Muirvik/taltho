// Colours (the same as web/static/style.css), agent faces, formatters and localized copy.

import SwiftUI
import UIKit

enum AppLanguage: String, CaseIterable, Identifiable {
    case nl, en, de, fr, es
    static var system: Self {
        let code = Locale.preferredLanguages.first?.prefix(2).lowercased() ?? "en"
        return Self(rawValue: code) ?? .en
    }
    var localeID: String {
        switch self {
        case .nl: return "nl-NL"
        case .en: return "en-US"
        case .de: return "de-DE"
        case .fr: return "fr-FR"
        case .es: return "es-ES"
        }
    }
    var id: String { rawValue }
    var label: String {
        switch self {
        case .nl: return "Nederlands"
        case .de: return "Deutsch"
        case .fr: return "Français"
        case .es: return "Español"
        case .en: return "English"
        }
    }
}

enum AppTheme: String, CaseIterable, Identifiable {
    case system
    case dark
    case light
    var id: String { rawValue }

    var colorScheme: ColorScheme? {
        switch self {
        case .system: return nil
        case .dark: return .dark
        case .light: return .light
        }
    }
}

struct AgentColorChoice: Identifiable, Hashable {
    let hex: String
    let nl: String
    let en: String
    var id: String { hex }
}

enum SmidviPalette {
    static let bg = adaptive(light: 0xF4F7F6, dark: 0x101A1D)
    static let bgSea = adaptive(light: 0xE6F0F1, dark: 0x0C1D22)
    static let bgAmber = adaptive(light: 0xF8F1E6, dark: 0x1B1712)
    static let side = adaptive(light: 0xEDF2F1, dark: 0x0D1619)
    static let raised = adaptive(light: 0xFFFFFF, dark: 0x162226)
    static let surface2 = adaptive(light: 0xFFFFFF, dark: 0x1B292D)
    static let bubble = adaptive(light: 0xFFFFFF, dark: 0x1B292D)
    static let here = adaptive(light: 0xD5DFDD, dark: 0x263A40)
    static let line = adaptive(light: 0xD8DFDD, dark: 0x26343A)
    static let edge = adaptive(light: 0xB4BFBD, dark: 0x42555A)
    static let ink = adaptive(light: 0x13201F, dark: 0xF3ECDE)
    static let soft = adaptive(light: 0x33433F, dark: 0xD6D2C5)
    static let faint = adaptive(light: 0x546360, dark: 0x98A5A3)
    static let accent = adaptive(light: 0x0C6069, dark: 0x79C6C8)
    static let accentFill = adaptive(light: 0x12707A, dark: 0x12707A)
    static let onAccent = adaptive(light: 0xFFFFFF, dark: 0xFFFFFF)
    static let main = adaptive(light: 0xA84A14, dark: 0xE39D5C)
    static let onMain = adaptive(light: 0xFFFFFF, dark: 0x1D1108)
    static let mark = adaptive(light: 0xA34B18, dark: 0xE39D5C)
    static let ok = adaptive(light: 0x1B7448, dark: 0x62C795)
    static let warn = adaptive(light: 0x87480B, dark: 0xEFB76A)
    static let bad = adaptive(light: 0xB3302A, dark: 0xF2857B)

    /// The wall of the smithy is tarred wood, by day and by night.
    static let wall = adaptive(light: 0x142326, dark: 0x0C1619)
    static let copper = adaptive(light: 0xE39D5C, dark: 0xE39D5C)
    static let onCopper = adaptive(light: 0x1D1108, dark: 0x1D1108)

    /// Official 10 agent colors from web/src/face.rs.
    static let agentColors: [AgentColorChoice] = [
        AgentColorChoice(hex: "#e5675c", nl: "Rood", en: "Red"),
        AgentColorChoice(hex: "#e08a3c", nl: "Oranje", en: "Orange"),
        AgentColorChoice(hex: "#c9a227", nl: "Geel", en: "Yellow"),
        AgentColorChoice(hex: "#6fae4f", nl: "Groen", en: "Green"),
        AgentColorChoice(hex: "#38a889", nl: "Zeegroen", en: "Teal"),
        AgentColorChoice(hex: "#3d9fd1", nl: "Blauw", en: "Blue"),
        AgentColorChoice(hex: "#6c86ea", nl: "Korenblauw", en: "Cornflower"),
        AgentColorChoice(hex: "#9a75e6", nl: "Paars", en: "Purple"),
        AgentColorChoice(hex: "#cf6bc4", nl: "Roze", en: "Pink"),
        AgentColorChoice(hex: "#8b8f98", nl: "Grijs", en: "Grey"),
    ]

    static func chatBackground(for key: String) -> Color {
        switch key {
        case "sea": return bgSea
        case "amber": return bgAmber
        default: return bg
        }
    }

    static func adaptive(light: UInt32, dark: UInt32) -> Color {
        Color(UIColor { traits in
            let hex = traits.userInterfaceStyle == .dark ? dark : light
            return UIColor(
                red: CGFloat((hex >> 16) & 0xFF) / 255.0,
                green: CGFloat((hex >> 8) & 0xFF) / 255.0,
                blue: CGFloat(hex & 0xFF) / 255.0,
                alpha: 1.0
            )
        })
    }

    static func fromHex(_ raw: String, fallback: Color = SmidviPalette.accent) -> Color {
        let clean = raw.trimmingCharacters(in: .whitespacesAndNewlines)
            .replacingOccurrences(of: "#", with: "")
        guard clean.count == 6, let value = UInt32(clean, radix: 16) else {
            return fallback
        }
        return Color(
            red: Double((value >> 16) & 0xFF) / 255.0,
            green: Double((value >> 8) & 0xFF) / 255.0,
            blue: Double(value & 0xFF) / 255.0
        )
    }

    /// Black or white text, whichever reads best on this colour. The same rule as ink_on in web/src/face.rs.
    static func ink(on hex: String) -> Color {
        let clean = hex.replacingOccurrences(of: "#", with: "")
        guard clean.count == 6, let value = UInt32(clean, radix: 16) else { return Color(white: 0.08) }
        func part(_ shift: UInt32) -> Double {
            let v = Double((value >> shift) & 0xFF) / 255
            return v <= 0.04045 ? v / 12.92 : pow((v + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0) > 0.19 ? Color(white: 0.08) : .white
    }

    static func hex(of agent: Agent) -> String {
        agent.color.isEmpty ? defaultAgentHex(for: agent.id) : agent.color
    }

    static func defaultAgentHex(for id: String) -> String {
        var h: UInt32 = 0x811c_9dc5
        for b in id.utf8 {
            h = (h ^ UInt32(b)) &* 0x0100_0193
        }
        h = h &* 1_664_525 &+ 1_013_904_223
        let idx = Int((h >> 16) % UInt32(agentColors.count - 1))
        return agentColors[idx].hex
    }
}

struct L10n {
    let lang: AppLanguage
    private static let translations: [String: [String: String]] = {
        guard let url = Bundle.main.url(forResource: "Translations", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let entries = try? JSONDecoder().decode([String: [String: String]].self, from: data)
        else { return [:] }
        return entries
    }()

    func t(_ nl: String, _ en: String, _ args: String...) -> String {
        let template = lang == .nl ? nl : lang == .en ? en : Self.translations[lang.rawValue]?[en] ?? en
        guard !args.isEmpty else { return template }
        // Substitute only in the template. An argument can itself contain "{0}".
        var text = ""
        var rest = template[...]
        while let brace = rest.firstIndex(of: "{") {
            text += rest[..<brace]
            rest = rest[brace...]
            if let i = args.indices.first(where: { rest.hasPrefix("{\($0)}") }) {
                text += args[i]
                rest = rest.dropFirst(String(i).count + 2)
            } else {
                text.append(rest.removeFirst())
            }
        }
        return text + rest
    }

    var locale: Locale {
        Locale(identifier: lang.localeID)
    }
}

enum SmidviFormat {
    static func bytes(_ count: UInt64) -> String {
        ByteCountFormatter.string(fromByteCount: Int64(min(count, UInt64(Int64.max))), countStyle: .binary)
    }

    static func number(_ value: UInt64, locale: Locale = .current) -> String {
        let nf = NumberFormatter()
        nf.numberStyle = .decimal
        nf.locale = locale
        return nf.string(from: NSNumber(value: value)) ?? "\(value)"
    }

    static func number(_ value: UInt32, locale: Locale = .current) -> String {
        number(UInt64(value), locale: locale)
    }

    static func relativeTime(_ ms: Int64, locale: Locale = .current) -> String {
        guard ms > 0 else { return "" }
        let date = Date(timeIntervalSince1970: Double(ms) / 1000.0)
        let formatter = RelativeDateTimeFormatter()
        formatter.locale = locale
        formatter.unitsStyle = .abbreviated
        return formatter.localizedString(for: date, relativeTo: Date())
    }

    static func clock(_ ms: Int64, timeZoneId: String = "") -> String {
        guard ms > 0 else { return "" }
        let date = Date(timeIntervalSince1970: Double(ms) / 1000.0)
        let df = DateFormatter()
        df.dateFormat = "HH:mm"
        if !timeZoneId.isEmpty, let tz = TimeZone(identifier: timeZoneId) {
            df.timeZone = tz
        }
        return df.string(from: date)
    }

    static func moment(_ ms: Int64, timeZoneId: String = "", locale: Locale = .current) -> String {
        guard ms > 0 else { return "" }
        let date = Date(timeIntervalSince1970: Double(ms) / 1000.0)
        let df = DateFormatter()
        df.locale = locale
        df.dateStyle = .medium
        df.timeStyle = .short
        if !timeZoneId.isEmpty, let tz = TimeZone(identifier: timeZoneId) {
            df.timeZone = tz
        }
        return df.string(from: date)
    }

    static func dayName(_ ms: Int64, l: L10n) -> String {
        guard ms > 0 else { return "" }
        let date = Date(timeIntervalSince1970: Double(ms) / 1000.0)
        let cal = Calendar.current
        if cal.isDateInToday(date) { return l.t("Vandaag", "Today") }
        if cal.isDateInYesterday(date) { return l.t("Gisteren", "Yesterday") }
        let df = DateFormatter()
        df.locale = l.locale
        df.dateStyle = .medium
        df.timeStyle = .none
        return df.string(from: date)
    }

    /// A moment that is still to come: the day when it is not today, and the time.
    static func ahead(_ ms: Int64, l: L10n, zone: String = "") -> String {
        let date = Date(timeIntervalSince1970: Double(ms) / 1000)
        let cal = Calendar.current
        if cal.isDateInToday(date) { return clock(ms, timeZoneId: zone) }
        if cal.isDateInTomorrow(date) { return l.t("Morgen", "Tomorrow") + " " + clock(ms, timeZoneId: zone) }
        let df = DateFormatter()
        df.locale = l.locale
        df.setLocalizedDateFormatFromTemplate(date.timeIntervalSinceNow < 6 * 86_400 ? "EEEHHmm" : "dMMM")
        return df.string(from: date)
    }

    static func sameDay(_ lhsMs: Int64, _ rhsMs: Int64) -> Bool {
        let a = Date(timeIntervalSince1970: Double(lhsMs) / 1000.0)
        let b = Date(timeIntervalSince1970: Double(rhsMs) / 1000.0)
        return Calendar.current.isDate(a, inSameDayAs: b)
    }
}

/// Gives way a little under the finger.
struct PressStyle: ButtonStyle {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .opacity(isEnabled ? (configuration.isPressed ? 0.8 : 1) : 0.5)
            .scaleEffect(configuration.isPressed && !reduceMotion ? 0.96 : 1)
            .animation(.spring(duration: 0.3, bounce: 0.35), value: configuration.isPressed)
    }
}

extension ButtonStyle where Self == PressStyle {
    static var press: PressStyle { PressStyle() }
}

/// A message that was just sent rises into view. Older ones are simply there.
struct Arrives: ViewModifier {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    let fromRight: Bool
    @State private var here: Bool

    init(at: Int64, fromRight: Bool) {
        self.fromRight = fromRight
        let age = Date().timeIntervalSince1970 * 1000 - Double(at)
        _here = State(initialValue: at <= 0 || abs(age) > 4000)
    }

    func body(content: Content) -> some View {
        content
            .opacity(here ? 1 : 0)
            .scaleEffect(here || reduceMotion ? 1 : 0.94, anchor: fromRight ? .bottomTrailing : .bottomLeading)
            .offset(y: here || reduceMotion ? 0 : 12)
            .onAppear {
                guard !here else { return }
                withAnimation(.spring(duration: 0.38, bounce: 0.25)) { here = true }
            }
    }
}

struct ToastBanner: View {
    let message: String
    let isError: Bool
    let onDismiss: () -> Void

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: isError ? "exclamationmark.triangle.fill" : "checkmark.circle.fill")
                .foregroundStyle(isError ? SmidviPalette.bad : SmidviPalette.ok)
            Text(message)
                .font(.footnote.weight(.medium))
                .foregroundStyle(SmidviPalette.ink)
                .lineLimit(3)
            Spacer(minLength: 4)
            Button {
                onDismiss()
            } label: {
                Image(systemName: "xmark")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(SmidviPalette.faint)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .background(SmidviPalette.raised)
        .overlay(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .stroke((isError ? SmidviPalette.bad : SmidviPalette.ok).opacity(0.5), lineWidth: 1)
        )
        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
        .shadow(color: Color.black.opacity(0.22), radius: 8, y: 4)
        .padding(.horizontal, 16)
    }
}
