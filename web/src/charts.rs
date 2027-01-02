//! Small charts in messages: line, area, bar, pie and step diagrams as safe SVG or HTML,
//! always with a table for readers who cannot see the picture.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Line,
    Area,
    Bar,
    Pie,
    Steps,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub name: String,
    pub values: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub kind: Kind,
    pub title: String,
    pub labels: Vec<String>,
    pub series: Vec<Series>,
    pub steps: Vec<String>,
}

fn bad() -> String {
    "not a valid chart".into()
}

/// Reads the simple text form: `type`, `title`, `labels`, `series`, `steps`.
pub fn parse(text: &str) -> Result<Chart, String> {
    let mut kind = None;
    let mut title = String::new();
    let mut labels: Vec<String> = Vec::new();
    let mut series: Vec<Series> = Vec::new();
    let mut steps: Vec<String> = Vec::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let (key, value) = line.split_once(':').ok_or_else(bad)?;
        let (key, value) = (key.trim().to_lowercase(), value.trim());
        match key.as_str() {
            "type" => {
                kind = Some(match value.to_lowercase().as_str() {
                    "line" | "lijn" => Kind::Line,
                    "area" | "vlak" => Kind::Area,
                    "bar" | "staaf" => Kind::Bar,
                    "pie" | "taart" => Kind::Pie,
                    "steps" | "stappen" => Kind::Steps,
                    _ => return Err(bad()),
                });
            }
            "title" | "titel" => title = value.chars().take(200).collect(),
            "labels" | "labels:" => {
                labels = value
                    .split(',')
                    .map(|s| s.trim().chars().take(40).collect::<String>())
                    .collect();
                if !(2..=60).contains(&labels.len()) || labels.iter().any(String::is_empty) {
                    return Err(bad());
                }
            }
            "series" | "reeks" => {
                let (name, numbers) = value.split_once(':').ok_or_else(bad)?;
                let name = name.trim().chars().take(80).collect::<String>();
                if name.is_empty() || series.len() >= 12 {
                    return Err(bad());
                }
                let values = numbers
                    .split(',')
                    .map(|n| n.trim().parse::<f64>().map_err(|_| bad()))
                    .collect::<Result<Vec<_>, _>>()?;
                if values.len() != labels.len()
                    || values.iter().any(|v| !v.is_finite() || v.abs() > 1e15)
                {
                    return Err(bad());
                }
                series.push(Series { name, values });
            }
            "steps" | "stappen" => {
                let list: Vec<String> = value
                    .split("->")
                    .map(|s| s.trim().chars().take(120).collect::<String>())
                    .collect();
                if list.iter().any(String::is_empty) {
                    return Err(bad());
                }
                steps.extend(list);
            }
            "step" | "stap" => {
                if value.is_empty() {
                    return Err(bad());
                }
                steps.push(value.chars().take(120).collect());
            }
            _ => return Err(bad()),
        }
    }
    let kind = kind.ok_or_else(bad)?;
    if kind == Kind::Steps {
        if !(2..=30).contains(&steps.len()) {
            return Err(bad());
        }
        return Ok(Chart {
            kind,
            title,
            labels: Vec::new(),
            series: Vec::new(),
            steps,
        });
    }
    if labels.is_empty()
        || series.is_empty()
        || series.iter().any(|s| s.values.len() != labels.len())
    {
        return Err(bad());
    }
    if kind == Kind::Pie {
        if series.len() != 1 || series[0].values.iter().any(|v| *v < 0.0) {
            return Err(bad());
        }
        if series[0].values.iter().sum::<f64>() <= 0.0 {
            return Err(bad());
        }
    }
    if !steps.is_empty() {
        return Err(bad());
    }
    Ok(Chart {
        kind,
        title,
        labels,
        series,
        steps,
    })
}

fn esc(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
}

fn num(v: f64) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s == "-0" { "0".into() } else { s }
}

struct Bounds {
    min: f64,
    max: f64,
    ticks: Vec<f64>,
}

fn nice_step(raw: f64) -> f64 {
    let raw = raw.max(1e-9);
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let mult = if norm <= 1.0 {
        1.0
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 5.0 {
        5.0
    } else {
        10.0
    };
    mult * mag
}

fn bounds(chart: &Chart, start_zero: bool) -> Bounds {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for s in &chart.series {
        for v in &s.values {
            min = min.min(*v);
            max = max.max(*v);
        }
    }
    if start_zero {
        min = min.min(0.0);
        max = max.max(0.0);
    }
    if (max - min).abs() < 1e-9 {
        max += 1.0;
        min -= 1.0;
    }
    let step = nice_step((max - min) / 3.0);
    let lo = (min / step).floor() * step;
    let hi = (max / step).ceil() * step;
    let mut ticks = Vec::new();
    let mut v = lo;
    loop {
        ticks.push(v);
        if v >= hi - step * 0.25 || ticks.len() >= 9 {
            break;
        }
        v += step;
    }
    if ticks.last().is_none_or(|t| *t < hi - step * 0.25) {
        ticks.push(hi);
    }
    Bounds {
        min: lo,
        max: hi.max(lo + step),
        ticks,
    }
}

fn table(chart: &Chart, out: &mut String, screen_reader_only: bool) {
    if screen_reader_only {
        out.push_str("<div class=\"chart-table sr-only\"><table>");
    } else {
        out.push_str("<div class=\"chart-table\"><table>");
    }
    out.push_str("<thead><tr><th></th>");
    for label in &chart.labels {
        out.push_str("<th>");
        esc(out, label);
        out.push_str("</th>");
    }
    out.push_str("</tr></thead><tbody>");
    for s in &chart.series {
        out.push_str("<tr><th>");
        esc(out, &s.name);
        out.push_str("</th>");
        for v in &s.values {
            out.push_str("<td>");
            out.push_str(&num(*v));
            out.push_str("</td>");
        }
        out.push_str("</tr>");
    }
    out.push_str("</tbody></table></div>");
}

fn legend(chart: &Chart, out: &mut String) {
    if chart.kind == Kind::Pie {
        let total: f64 = chart.series[0].values.iter().sum();
        out.push_str("<div class=\"chart-legend pie-legend\">");
        for (i, label) in chart.labels.iter().enumerate() {
            let value = chart.series[0].values.get(i).copied().unwrap_or(0.0);
            let share = if total > 0.0 {
                value / total * 100.0
            } else {
                0.0
            };
            let class = (i % 6) + 1;
            out.push_str("<span>");
            out.push_str(&format!("<i class=\"swatch c{class}\"></i>"));
            esc(out, label);
            out.push_str(&format!(
                "<b>{}</b><small>{}%</small>",
                num(value),
                num(share)
            ));
            out.push_str("</span>");
        }
        out.push_str("</div>");
        return;
    }
    if chart.series.len() < 2 {
        return;
    }
    out.push_str("<div class=\"chart-legend\">");
    for (i, s) in chart.series.iter().enumerate() {
        let class = (i % 6) + 1;
        out.push_str(&format!("<span><i class=\"swatch c{class}\"></i>"));
        esc(out, &s.name);
        out.push_str("</span>");
    }
    out.push_str("</div>");
}

fn aria_label(chart: &Chart) -> String {
    let name = crate::words::t("Grafiek", "Chart");
    if chart.title.is_empty() {
        name.to_string()
    } else {
        format!("{name}: {}", chart.title)
    }
}

fn svg_open(chart: &Chart, view: &str, out: &mut String) {
    let label = aria_label(chart);
    out.push_str(&format!(
        "<svg viewBox=\"{view}\" role=\"img\" aria-label=\""
    ));
    esc(out, &label);
    out.push_str("\">");
}

fn axes(_chart: &Chart, b: &Bounds, out: &mut String) {
    const L: f64 = 52.0;
    const R: f64 = 632.0;
    const T: f64 = 18.0;
    const B: f64 = 226.0;
    out.push_str(&format!(
        "<line class=\"axis\" x1=\"{L}\" y1=\"{T}\" x2=\"{L}\" y2=\"{B}\"/><line class=\"axis\" x1=\"{L}\" y1=\"{B}\" x2=\"{R}\" y2=\"{B}\"/>"
    ));
    for v in &b.ticks {
        let y = y_of(*v, b);
        out.push_str(&format!(
            "<line class=\"grid\" x1=\"{L}\" y1=\"{y:.1}\" x2=\"{R}\" y2=\"{y:.1}\"/><text class=\"ytick\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>",
            L - 6.0,
            y + 4.0,
            num(*v)
        ));
    }
}

fn svg_text(chart: &Chart, _b: &Bounds, out: &mut String) {
    let count = chart.labels.len();
    if count == 0 {
        return;
    }
    // At most about eight names fit next to each other; the table keeps them all.
    let step = count.div_ceil(8).max(1);
    for (i, label) in chart.labels.iter().enumerate() {
        if i % step != 0 && i + 1 != count {
            continue;
        }
        let x = 52.0 + (632.0 - 52.0) * ((i as f64 + 0.5) / count as f64);
        let short: String = label.chars().take(10).collect();
        out.push_str(&format!(
            "<text class=\"xtick\" x=\"{x:.1}\" y=\"246\" text-anchor=\"middle\">"
        ));
        esc(out, &short);
        out.push_str("</text>");
    }
}

fn y_of(v: f64, b: &Bounds) -> f64 {
    226.0 - (v - b.min) / (b.max - b.min) * (226.0 - 18.0)
}

fn line_chart(chart: &Chart, b: &Bounds, out: &mut String) {
    let count = chart.labels.len();
    let x_of = |i: usize| 52.0 + (632.0 - 52.0) * ((i as f64 + 0.5) / count as f64);
    for (n, s) in chart.series.iter().enumerate() {
        let class = (n % 6) + 1;
        let pts: Vec<(f64, f64)> = s
            .values
            .iter()
            .enumerate()
            .map(|(i, v)| (x_of(i), y_of(*v, b)))
            .collect();
        if chart.kind == Kind::Area {
            let base = y_of(0.0, b);
            let poly: Vec<String> = pts
                .iter()
                .map(|(x, y)| format!("{x:.1},{y:.1}"))
                .chain(std::iter::once(format!(
                    "{:.1},{base:.1}",
                    pts.last().map(|p| p.0).unwrap_or(52.0)
                )))
                .chain(std::iter::once(format!(
                    "{:.1},{base:.1}",
                    pts.first().map(|p| p.0).unwrap_or(52.0)
                )))
                .collect();
            out.push_str(&format!(
                "<polygon class=\"area c{class}\" points=\"{}\"/>",
                poly.join(" ")
            ));
        }
        let line: Vec<String> = pts.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect();
        out.push_str(&format!(
            "<polyline class=\"line c{class}\" points=\"{}\"/>",
            line.join(" ")
        ));
        for (x, y) in pts {
            out.push_str(&format!(
                "<circle class=\"dot c{class}\" cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"3\"/>"
            ));
        }
    }
}

fn bar_chart(chart: &Chart, b: &Bounds, out: &mut String) {
    let count = chart.labels.len();
    let group = (632.0 - 52.0) / count as f64;
    let series_count = chart.series.len() as f64;
    let width = (group * 0.72 / series_count).max(1.0);
    let base = y_of(0.0, b);
    for (n, s) in chart.series.iter().enumerate() {
        let class = (n % 6) + 1;
        for (i, v) in s.values.iter().enumerate() {
            let center = 52.0 + group * (i as f64 + 0.5);
            let x = center - (group * 0.72) / 2.0 + width * n as f64;
            let y = y_of(*v, b).min(base);
            let h = (y_of(*v, b) - base).abs().max(1.0);
            out.push_str(&format!(
                "<rect class=\"bar c{class}\" x=\"{x:.1}\" y=\"{y:.1}\" width=\"{width:.1}\" height=\"{h:.1}\"/>"
            ));
        }
    }
}

fn pie_chart(chart: &Chart, out: &mut String) {
    let total: f64 = chart.series[0].values.iter().sum();
    let (cx, cy, r) = (160.0, 132.0, 100.0);
    let mut angle = -std::f64::consts::FRAC_PI_2;
    for (i, v) in chart.series[0].values.iter().enumerate() {
        if *v <= 0.0 {
            continue;
        }
        let part = v / total;
        let class = (i % 6) + 1;
        if part >= 0.999_999 {
            out.push_str(&format!(
                "<circle class=\"slice c{class}\" cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\"/>"
            ));
            break;
        }
        let next = angle + part * std::f64::consts::TAU;
        let (x1, y1) = (cx + r * angle.cos(), cy + r * angle.sin());
        let (x2, y2) = (cx + r * next.cos(), cy + r * next.sin());
        let large = if part > 0.5 { 1 } else { 0 };
        out.push_str(&format!(
            "<path class=\"slice c{class}\" d=\"M {cx} {cy} L {x1:.1} {y1:.1} A {r} {r} 0 {large} 1 {x2:.1} {y2:.1} Z\"/>"
        ));
        angle = next;
    }
}

fn render_chart(chart: &Chart, out: &mut String) {
    out.push_str("<figure class=\"chart\">");
    if !chart.title.is_empty() {
        out.push_str("<figcaption>");
        esc(out, &chart.title);
        out.push_str("</figcaption>");
    }
    match chart.kind {
        Kind::Steps => {
            let label = aria_label(chart);
            out.push_str("<ol class=\"flow-steps\" aria-label=\"");
            esc(out, &label);
            out.push_str("\">");
            for (i, step) in chart.steps.iter().enumerate() {
                if i > 0 {
                    out.push_str("<li class=\"flow-arrow\" aria-hidden=\"true\">&#8594;</li>");
                }
                out.push_str("<li class=\"flow-step\">");
                esc(out, step);
                out.push_str("</li>");
            }
            out.push_str("</ol>");
        }
        Kind::Pie => {
            out.push_str("<div class=\"chart-pie\">");
            svg_open(chart, "0 0 320 264", out);
            pie_chart(chart, out);
            out.push_str("</svg>");
            legend(chart, out);
            out.push_str("</div>");
            table(chart, out, true);
        }
        _ => {
            let start_zero = chart.kind != Kind::Line;
            let b = bounds(chart, start_zero);
            out.push_str("<div class=\"chart-art\">");
            svg_open(chart, "0 0 640 260", out);
            axes(chart, &b, out);
            svg_text(chart, &b, out);
            if chart.kind == Kind::Bar {
                bar_chart(chart, &b, out);
            } else {
                line_chart(chart, &b, out);
            }
            out.push_str("</svg></div>");
            legend(chart, out);
            table(chart, out, false);
        }
    }
    out.push_str("</figure>");
}

/// Renders a parsed chart. Never returns unsafe text: every label is escaped.
pub fn render(chart: &Chart) -> String {
    let mut out = String::new();
    render_chart(chart, &mut out);
    out
}

/// A broken chart stays visible as its own plain text.
pub fn broken(source: &str, copy: &str) -> String {
    let mut out = String::from(
        "<div class=\"code\"><div><span>chart</span><button type=\"button\" data-copy>",
    );
    esc(&mut out, copy);
    out.push_str("</button></div><pre>");
    esc(&mut out, source);
    out.push_str("</pre></div>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_chart_kinds_parse_and_render_with_a_table() {
        for (kind, extra) in [
            ("line", "labels: Jan, Feb\nseries: Web: 10, 20\n"),
            ("area", "labels: Jan, Feb\nseries: Web: 10, 20\n"),
            (
                "bar",
                "labels: Jan, Feb\nseries: Web: 10, 20\nseries: Shop: 5, 8\n",
            ),
            ("pie", "labels: Jan, Feb\nseries: Web: 10, 20\n"),
            ("steps", "steps: Open -> Check -> Send\n"),
        ] {
            let text = format!("type: {kind}\ntitle: Test\n{extra}");
            let chart = parse(&text).unwrap_or_else(|e| panic!("{kind}: {e}"));
            let html = render(&chart);
            assert!(
                html.starts_with("<figure class=\"chart\">"),
                "{kind}: {html}"
            );
            assert!(html.contains("Test"), "{kind}");
            if kind != "steps" {
                assert!(
                    html.contains("<table>") && html.contains("<svg"),
                    "{kind}: {html}"
                );
            } else {
                assert!(html.contains("flow-steps") && html.contains("Check"));
            }
        }
    }

    #[test]
    fn pie_legend_lists_every_point_with_its_value_and_share() {
        let chart = parse("type: pie\ntitle: Verdeling\nlabels: Web, Winkel, Marktplaats\nseries: Aandeel: 55, 30, 15\n").unwrap();
        let html = render(&chart);
        let legend = html
            .split("<div class=\"chart-legend pie-legend\">")
            .nth(1)
            .and_then(|part| part.split("</div>").next())
            .unwrap_or("");
        for (label, value, share) in [
            ("Web", "55", "55%"),
            ("Winkel", "30", "30%"),
            ("Marktplaats", "15", "15%"),
        ] {
            assert!(legend.contains(label), "legend misses {label}: {legend}");
            assert!(
                legend.contains(&format!(">{value}<")),
                "legend misses value {value}: {legend}"
            );
            assert!(
                legend.contains(share),
                "legend misses share {share}: {legend}"
            );
        }
        assert!(legend.contains("c1") && legend.contains("c2") && legend.contains("c3"));
        assert!(
            !legend.contains("Aandeel"),
            "series name is not a point legend: {legend}"
        );
    }

    #[test]
    fn chart_title_is_shown_once_and_large_charts_do_not_crowd_labels() {
        let mut text = String::from("type: line\ntitle: Unieke titel\nlabels: ");
        let labels: Vec<String> = (0..60).map(|i| format!("Punt {i:02}")).collect();
        text.push_str(&labels.join(", "));
        text.push_str("\nseries: Reeks: ");
        text.push_str(
            &(0..60)
                .map(|i| (i + 1).to_string())
                .collect::<Vec<_>>()
                .join(", "),
        );
        text.push('\n');
        let chart = parse(&text).unwrap();
        let html = render(&chart);
        assert_eq!(
            html.matches("<figcaption>Unieke titel</figcaption>")
                .count(),
            1,
            "title is repeated: {html}"
        );
        assert!(
            !html.contains("<caption>"),
            "table repeats the title: {html}"
        );
        assert!(
            !html.contains("></text>"),
            "empty text elements stay: {html}"
        );
        let ticks = html.matches("class=\"xtick\"").count();
        assert!(
            (2..=10).contains(&ticks),
            "expected a few x labels, got {ticks}: {html}"
        );
        assert!(
            html.contains("Punt 00") && html.contains("Punt 59"),
            "ends stay visible"
        );
        assert!(
            !html.contains("aria-label=\"chart\""),
            "aria label says nothing"
        );
        assert!(
            html.contains("aria-label=\"Grafiek: Unieke titel\"")
                || html.contains("aria-label=\"Chart: Unieke titel\""),
            "aria label has the title: {html}"
        );
        assert!(
            html.contains("<td>60</td>") || html.contains("<td>1</td>"),
            "table still has all values"
        );
    }

    #[test]
    fn axes_use_round_ticks_and_pie_table_is_for_screen_readers() {
        let bar = parse("type: bar\nlabels: Jan, Feb, Mar\nseries: Web: 10, 20, 30\n").unwrap();
        let html = render(&bar);
        let ticks: Vec<String> = html
            .split("<text class=\"ytick\"")
            .skip(1)
            .filter_map(|part| {
                part.split_once('>').and_then(|(_, rest)| {
                    rest.split_once("</text>").map(|(text, _)| text.to_string())
                })
            })
            .collect();
        assert_eq!(ticks, ["0", "10", "20", "30"], "{html}");
        let pie =
            parse("type: pie\ntitle: Verdeling\nlabels: Web, Winkel\nseries: Aandeel: 60, 40\n")
                .unwrap();
        let html = render(&pie);
        assert!(html.contains("chart-table sr-only"));
        assert!(!html.contains("chart-table\"><table"));
        assert!(html.contains("<table>"));
    }

    #[test]
    fn broken_input_and_dangerous_labels_stay_safe() {
        assert!(parse("type: bar\nlabels: a\nseries: x: 1").is_err());
        assert!(parse("type: pie\nlabels: a, b\nseries: x: -1, 2").is_err());
        assert!(parse("type: nope\nlabels: a, b\nseries: x: 1, 2").is_err());
        assert!(parse("type: bar\nlabels: a, b\nseries: x: 1, 2\nlabels: a, b, c").is_err());
        assert!(parse("type: line\nlabels: a, b\nseries: x: -1e308, 1e308").is_err());
        let chart =
            parse("type: bar\ntitle: <b>x</b>\nlabels: A<script>, B\nseries: <i>: 1, 2").unwrap();
        let html = render(&chart);
        assert!(!html.contains("<script>") && !html.contains("<b>x</b>") && !html.contains("<i>"));
        assert!(broken("bad <x>", "Kopieer").contains("bad &lt;x&gt;"));
    }

    #[test]
    fn chart_shape_rules_override_series_colours_in_stylesheet() {
        let css = include_str!("../static/style.css");
        let color = css
            .find(".chart .c6")
            .expect("chart series colours in style.css");
        for rule in [
            ".chart .line",
            ".chart .dot",
            ".chart .area",
            ".chart .bar",
            ".chart .slice",
        ] {
            let pos = css.find(rule).expect(rule);
            assert!(pos > color, "{rule} must appear after .chart .c6");
        }
    }
}
