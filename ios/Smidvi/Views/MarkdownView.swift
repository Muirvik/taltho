// The text of an answer: headings, lists, quotes, tables, code and charts.

import Charts
import SwiftUI
import UIKit

struct MarkdownView: View {
    @EnvironmentObject private var store: AppStore
    let text: String
    let font: Font
    let ink: Color

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(Array(TextBlock.all(text).enumerated()), id: \.offset) { _, block in
                switch block {
                case .prose(let t): line(t)
                case .heading(let level, let t): line(t, level == 1 ? .title3.weight(.bold) : level == 2 ? .headline : .subheadline.weight(.semibold)).accessibilityAddTraits(.isHeader).padding(.top, 4)
                case .item(let mark, let depth, let t):
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        Text(mark).font(font).monospacedDigit().foregroundStyle(ink.opacity(0.75)).frame(minWidth: 14, alignment: .trailing)
                        line(t)
                    }
                    .padding(.leading, CGFloat(depth) * 14)
                    .accessibilityElement(children: .combine)
                case .quote(let t):
                    line(t).opacity(0.85).padding(.leading, 12).overlay(alignment: .leading) { Capsule().fill(ink.opacity(0.35)).frame(width: 3) }
                case .rule: Divider().overlay(ink.opacity(0.3))
                case .table(let rows): TableBlock(rows: rows, ink: ink)
                case .code(let lang, let code): CodeBlock(lang: lang, code: code)
                case .chart(let chart): ChartBlock(chart: chart)
                }
            }
        }
    }

    private func line(_ t: String, _ f: Font? = nil) -> some View {
        Text(Self.inline(t)).font(f ?? font).foregroundStyle(ink).tint(ink == SmidviPalette.ink ? SmidviPalette.accent : ink).textSelection(.enabled)
            .fixedSize(horizontal: false, vertical: true)
    }

    static func inline(_ t: String) -> AttributedString {
        (try? AttributedString(markdown: t, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace))) ?? AttributedString(t)
    }
}

private struct CodeBlock: View {
    @EnvironmentObject private var store: AppStore
    let lang: String
    let code: String
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(lang.isEmpty ? "code" : lang).font(.caption2.weight(.semibold)).foregroundStyle(SmidviPalette.faint)
                Spacer()
                Button {
                    UIPasteboard.general.string = code
                    store.showToast(store.l10n.t("Gekopieerd", "Copied"))
                } label: {
                    Label(store.l10n.t("Kopieer", "Copy"), systemImage: "doc.on.doc").font(.caption2).foregroundStyle(SmidviPalette.accent).frame(minHeight: 28)
                }
            }
            ScrollView(.horizontal, showsIndicators: false) {
                Text(code).font(.system(.caption, design: .monospaced)).foregroundStyle(SmidviPalette.ink).textSelection(.enabled)
            }
        }
        .padding(12)
        .background(SmidviPalette.bg, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(SmidviPalette.line, lineWidth: 1))
    }
}

private struct TableBlock: View {
    let rows: [[String]]
    let ink: Color
    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            Grid(alignment: .topLeading, horizontalSpacing: 16, verticalSpacing: 8) {
                ForEach(Array(rows.enumerated()), id: \.offset) { i, row in
                    GridRow {
                        ForEach(Array(row.enumerated()), id: \.offset) { _, cell in
                            Text(MarkdownView.inline(cell)).font(.footnote.weight(i == 0 ? .semibold : .regular)).foregroundStyle(ink).frame(maxWidth: 220, alignment: .leading)
                        }
                    }
                    .accessibilityElement(children: .combine)
                    if i < rows.count - 1 { Rectangle().fill(ink.opacity(0.15)).frame(height: 1).gridCellUnsizedAxes(.horizontal) }
                }
            }
            .padding(.vertical, 4)
        }
    }
}

private struct ChartBlock: View {
    @EnvironmentObject private var store: AppStore
    let chart: ChatChart
    @State private var numbers = false

    private struct Point: Identifiable {
        let id: Int
        let label: String
        let name: String
        let value: Double
    }

    static let colors: [Color] = [SmidviPalette.adaptive(light: 0x1F6FD0, dark: 0x6FB1FF), SmidviPalette.adaptive(light: 0xB4560F, dark: 0xF0A35E), SmidviPalette.adaptive(light: 0x1B7F5C, dark: 0x58C9A0),
                                  SmidviPalette.adaptive(light: 0x8A3FB0, dark: 0xCB92EC), SmidviPalette.adaptive(light: 0xB8324B, dark: 0xF2879A), SmidviPalette.adaptive(light: 0x6B6F12, dark: 0xC9CC62)]

    private var points: [Point] {
        var out: [Point] = []
        for s in chart.series { for (i, v) in s.values.enumerated() { out.append(Point(id: out.count, label: chart.labels[i], name: s.name, value: v)) } }
        return out
    }

    private func number(_ v: Double) -> String { v.formatted(.number.precision(.fractionLength(0...2)).locale(store.l10n.locale)) }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if !chart.title.isEmpty { Text(chart.title).font(.subheadline.weight(.semibold)) }
            switch chart.kind {
            case .steps: steps
            case .pie: pie
            default: plot
            }
            if chart.kind != .steps {
                DisclosureGroup(store.l10n.t("Getallen", "Numbers"), isExpanded: $numbers) {
                    TableBlock(rows: [[""] + chart.labels] + chart.series.map { [$0.name] + $0.values.map(number) }, ink: SmidviPalette.ink)
                }
                .font(.footnote)
                .tint(SmidviPalette.accent)
            }
        }
        .foregroundStyle(SmidviPalette.ink)
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(SmidviPalette.bg, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(SmidviPalette.line, lineWidth: 1))
    }

    private var steps: some View {
        VStack(alignment: .leading, spacing: 4) {
            ForEach(Array(chart.steps.enumerated()), id: \.offset) { i, s in
                if i > 0 { Image(systemName: "arrow.down").font(.caption2).foregroundStyle(SmidviPalette.faint).padding(.leading, 12).accessibilityHidden(true) }
                Text(s).font(.footnote).padding(.horizontal, 12).padding(.vertical, 8).background(SmidviPalette.raised, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            }
        }
    }

    private var pie: some View {
        let values = chart.series[0].values
        let total = values.reduce(0, +)
        return VStack(alignment: .leading, spacing: 10) {
            Chart(points) { p in
                SectorMark(angle: .value(p.name, p.value), innerRadius: .ratio(0.55), angularInset: 1).foregroundStyle(Self.colors[p.id % 6])
                    .accessibilityLabel(p.label).accessibilityValue(number(p.value))
            }
            .frame(height: 170)
            ForEach(Array(chart.labels.enumerated()), id: \.offset) { i, name in
                HStack(spacing: 8) {
                    Circle().fill(Self.colors[i % 6]).frame(width: 9, height: 9)
                    Text(name)
                    Spacer()
                    Text(number(values[i]) + " · \(Int((values[i] / total * 100).rounded()))%").monospacedDigit().foregroundStyle(SmidviPalette.soft)
                }
                .font(.footnote)
                .accessibilityElement(children: .combine)
            }
        }
    }

    private var plot: some View {
        // The position is the number of the label, so two labels may have the same text.
        let count = chart.labels.count
        let shown = Array(stride(from: 0, to: count, by: max(1, Int((Double(count) / 5).rounded(.up)))))
        return VStack(alignment: .leading, spacing: 8) {
            Chart {
                ForEach(Array(chart.series.enumerated()), id: \.offset) { s, one in
                    ForEach(Array(one.values.enumerated()), id: \.offset) { i, v in
                        mark(s, one.name, i, v)
                            .foregroundStyle(Self.colors[s % 6].opacity(chart.kind == .area ? 0.55 : 1))
                            .accessibilityLabel(chart.labels[i] + ", " + one.name).accessibilityValue(number(v))
                    }
                }
            }
            .chartXScale(domain: chart.kind == .bar ? -0.5...(Double(count) - 0.5) : 0...Double(max(1, count - 1)))
            .chartXAxis {
                AxisMarks(values: shown.map(Double.init)) { v in
                    AxisValueLabel(anchor: .top) { if let x = v.as(Double.self), chart.labels.indices.contains(Int(x)) { Text(chart.labels[Int(x)]).lineLimit(1) } }
                }
            }
            .frame(height: 180)
            .padding(.trailing, 8)
            if chart.series.count > 1 {
                ForEach(Array(chart.series.enumerated()), id: \.offset) { i, s in
                    HStack(spacing: 8) { Circle().fill(Self.colors[i % 6]).frame(width: 9, height: 9); Text(s.name).font(.footnote) }
                }
            }
        }
    }

    private func mark(_ s: Int, _ name: String, _ i: Int, _ v: Double) -> AnyChartContent {
        let x = PlottableValue.value("", Double(i)), y = PlottableValue.value(name, v)
        switch chart.kind {
        case .bar:
            let n = Double(chart.series.count), w = 0.76 / n, from = Double(i) - 0.38 + Double(s) * w
            return AnyChartContent(RectangleMark(xStart: .value("", from), xEnd: .value("", from + w * 0.94), yStart: .value("", 0.0), yEnd: y))
        case .area: return AnyChartContent(AreaMark(x: x, y: y, series: .value("", s), stacking: .unstacked))
        default: return AnyChartContent(LineMark(x: x, y: y, series: .value("", s)).symbol(.circle).symbolSize(24))
        }
    }
}
