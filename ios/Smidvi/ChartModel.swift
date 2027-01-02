// Charts and Markdown blocks in messages. The same rules as web/src/charts.rs.

import Foundation

struct ChatChart: Equatable {
    enum Kind { case line, area, bar, pie, steps }
    struct Series: Equatable { let name: String; let values: [Double] }
    var kind: Kind
    var title = ""
    var labels: [String] = []
    var series: [Series] = []
    var steps: [String] = []

    /// Nothing when the text is not a valid chart. The reader then sees the text itself.
    static func parse(_ text: String) -> ChatChart? {
        var kind: Kind?
        var c = ChatChart(kind: .line)
        func cut(_ s: some StringProtocol, _ n: Int) -> String { String(s.trimmingCharacters(in: .whitespaces).prefix(n)) }
        for raw in text.components(separatedBy: .newlines) {
            let line = raw.trimmingCharacters(in: .whitespaces)
            if line.isEmpty || line.hasPrefix("#") { continue }
            guard let at = line.firstIndex(of: ":") else { return nil }
            let value = line[line.index(after: at)...].trimmingCharacters(in: .whitespaces)
            switch line[..<at].trimmingCharacters(in: .whitespaces).lowercased() {
            case "type":
                switch value.lowercased() {
                case "line", "lijn": kind = .line
                case "area", "vlak": kind = .area
                case "bar", "staaf": kind = .bar
                case "pie", "taart": kind = .pie
                case "steps", "stappen": kind = .steps
                default: return nil
                }
            case "title", "titel": c.title = cut(value, 200)
            case "labels":
                c.labels = value.components(separatedBy: ",").map { cut($0, 40) }
                guard (2...60).contains(c.labels.count), !c.labels.contains("") else { return nil }
            case "series", "reeks":
                guard let mid = value.firstIndex(of: ":"), c.series.count < 12 else { return nil }
                let name = cut(value[..<mid], 80)
                let parts = value[value.index(after: mid)...].components(separatedBy: ",")
                let values = parts.compactMap { Double($0.trimmingCharacters(in: .whitespaces)) }
                guard !name.isEmpty, values.count == parts.count, values.count == c.labels.count, values.allSatisfy({ $0.isFinite && abs($0) <= 1e15 }) else { return nil }
                c.series.append(Series(name: name, values: values))
            case "steps", "stappen":
                let list = value.components(separatedBy: "->").map { cut($0, 120) }
                guard !list.contains("") else { return nil }
                c.steps += list
            case "step", "stap":
                guard !value.isEmpty else { return nil }
                c.steps.append(cut(value, 120))
            default: return nil
            }
        }
        guard let kind else { return nil }
        c.kind = kind
        if kind == .steps {
            guard (2...30).contains(c.steps.count) else { return nil }
            c.labels = []
            c.series = []
            return c
        }
        guard c.steps.isEmpty, !c.labels.isEmpty, !c.series.isEmpty, c.series.allSatisfy({ $0.values.count == c.labels.count }) else { return nil }
        if kind == .pie { guard c.series.count == 1, c.series[0].values.allSatisfy({ $0 >= 0 }), c.series[0].values.reduce(0, +) > 0 else { return nil } }
        return c
    }
}

enum TextBlock: Equatable {
    case prose(String)
    case heading(Int, String)
    /// The mark (a dot, a number or a box), the depth, and the text.
    case item(String, Int, String)
    case quote(String)
    case table([[String]])
    case rule
    case code(lang: String, String)
    case chart(ChatChart)

    static func all(_ text: String) -> [TextBlock] {
        var out: [TextBlock] = []
        var prose: [String] = []
        let lines = text.components(separatedBy: "\n")
        func flush() {
            let joined = prose.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines)
            if !joined.isEmpty { out.append(.prose(joined)) }
            prose = []
        }
        var i = 0
        while i < lines.count {
            let line = lines[i], trimmed = line.trimmingCharacters(in: .whitespaces)
            if let mark = fence(trimmed) {
                flush()
                let lang = trimmed.drop { $0 == mark.0 }.trimmingCharacters(in: .whitespaces)
                var code: [String] = []
                var closed = false
                i += 1
                while i < lines.count {
                    let t = lines[i].trimmingCharacters(in: .whitespaces)
                    i += 1
                    if let end = fence(t), end.0 == mark.0, end.1 >= mark.1, t.allSatisfy({ $0 == mark.0 }) { closed = true; break }
                    code.append(lines[i - 1])
                }
                let body = code.joined(separator: "\n")
                // While the answer still comes in, half a chart stays text.
                if closed, ["chart", "grafiek"].contains(lang.lowercased()), let chart = ChatChart.parse(body) { out.append(.chart(chart)) } else { out.append(.code(lang: lang, body)) }
                continue
            }
            if let (level, title) = heading(trimmed) {
                flush()
                out.append(.heading(level, title))
            } else if trimmed.hasPrefix(">") {
                flush()
                var quote: [String] = []
                while i < lines.count, lines[i].trimmingCharacters(in: .whitespaces).hasPrefix(">") {
                    quote.append(lines[i].trimmingCharacters(in: .whitespaces).dropFirst().trimmingCharacters(in: .whitespaces))
                    i += 1
                }
                out.append(.quote(quote.joined(separator: "\n")))
                continue
            } else if trimmed.contains("|"), i + 1 < lines.count, isDivider(lines[i + 1]), cells(trimmed).count == cells(lines[i + 1]).count {
                flush()
                let head = cells(trimmed)
                var rows = [head]
                i += 2
                while i < lines.count, lines[i].contains("|"), !lines[i].trimmingCharacters(in: .whitespaces).isEmpty {
                    let row = cells(lines[i])
                    rows.append((0..<head.count).map { $0 < row.count ? row[$0] : "" })
                    i += 1
                }
                out.append(.table(rows))
                continue
            } else if trimmed.count >= 3, let c = trimmed.first, "-*_".contains(c), trimmed.allSatisfy({ $0 == c || $0 == " " }), trimmed.filter({ $0 == c }).count >= 3 {
                flush()
                out.append(.rule)
            } else if let (mark, rest) = item(trimmed) {
                flush()
                let lead = line.prefix { $0 == " " || $0 == "\t" }.reduce(0) { $0 + ($1 == "\t" ? 4 : 1) }
                out.append(.item(mark, min(4, lead / 2), rest))
            } else if !trimmed.isEmpty, line.hasPrefix("  "), prose.isEmpty, case .item(let mark, let depth, let before)? = out.last {
                out[out.count - 1] = .item(mark, depth, before + "\n" + trimmed)
            } else {
                prose.append(line)
            }
            i += 1
        }
        flush()
        return out
    }

    private static func fence(_ t: String) -> (Character, Int)? {
        guard let c = t.first, c == "`" || c == "~" else { return nil }
        let n = t.prefix { $0 == c }.count
        return n >= 3 && !(c == "`" && t.dropFirst(n).contains("`")) ? (c, n) : nil
    }

    private static func heading(_ t: String) -> (Int, String)? {
        let n = t.prefix { $0 == "#" }.count
        guard (1...6).contains(n), t.dropFirst(n).first == " " else { return nil }
        return (n, t.dropFirst(n).trimmingCharacters(in: CharacterSet(charactersIn: " #")))
    }

    private static func item(_ t: String) -> (String, String)? {
        if let c = t.first, "-*+".contains(c), t.dropFirst().first == " " {
            let rest = t.dropFirst(2).trimmingCharacters(in: .whitespaces)
            if rest.hasPrefix("[ ] ") { return ("☐", String(rest.dropFirst(4))) }
            if rest.lowercased().hasPrefix("[x] ") { return ("☑", String(rest.dropFirst(4))) }
            return ("•", rest)
        }
        let digits = t.prefix { $0.isASCII && $0.isNumber }
        let rest = t.dropFirst(digits.count)
        guard (1...9).contains(digits.count), let dot = rest.first, dot == "." || dot == ")", rest.dropFirst().first == " " else { return nil }
        return (digits + ".", rest.dropFirst(2).trimmingCharacters(in: .whitespaces))
    }

    private static func cells(_ line: String) -> [String] {
        var t = line.trimmingCharacters(in: .whitespaces)
        if t.hasPrefix("|") { t.removeFirst() }
        if t.hasSuffix("|") && !t.hasSuffix("\\|") { t.removeLast() }
        return t.replacingOccurrences(of: "\\|", with: "\u{1}").components(separatedBy: "|")
            .map { $0.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: "\u{1}", with: "|") }
    }

    private static func isDivider(_ line: String) -> Bool {
        line.contains("-") && line.contains("|") && cells(line).allSatisfy { c in !c.isEmpty && c.contains("-") && c.allSatisfy { "-:".contains($0) } }
    }
}
