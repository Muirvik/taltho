//! The faces of the agents. Everyone gets their own from the id, and keeps it.
//! A figure with a colour that runs from dark to light, a light edge and white eyes.

use std::fmt::Write;
use std::sync::atomic::{AtomicU32, Ordering};

use leptos::prelude::*;
use smidvi_shared::{Accessory, Agent, Figure, Hat};

pub use crate::art::{COLORS, SHAPES, WARDROBE};
use crate::art::{EYES, Layer, Shape, drawing};
use crate::state::smidvi;

fn dice(id: &str) -> impl FnMut(u32) -> u32 {
    let mut n = id.bytes().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ b as u32).wrapping_mul(0x0100_0193)
    });
    move |most| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (n >> 16) % most
    }
}

pub fn color(a: &Agent) -> String {
    if a.color.is_empty() {
        COLORS[dice(&a.id)(COLORS.len() as u32 - 1) as usize]
            .0
            .into()
    } else {
        a.color.clone()
    }
}

/// Dark or white text, whichever reads best on this colour.
pub fn ink_on(color: &str) -> &'static str {
    let part = |i: usize| {
        let v = color
            .get(i..i + 2)
            .and_then(|h| u8::from_str_radix(h, 16).ok())
            .unwrap_or(128) as f32
            / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let light = 0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5);
    // Equal contrast against #141414 and white lies here.
    if light > 0.19 { "#141414" } else { "#ffffff" }
}

/// The colours of the drawing as CSS variables. A colour of one's own gets mixed ones.
pub fn tint(color: &str) -> String {
    let names = ["--g1", "--g2", "--g3", "--rim", "--t1", "--t2"];
    let mut out = String::new();
    match COLORS.iter().find(|c| c.0.eq_ignore_ascii_case(color)) {
        Some(c) => {
            for (name, value) in names.iter().zip(c.3) {
                let _ = write!(out, "{name}:{value};");
            }
        }
        None => {
            let safe = color.len() == 7
                && color.starts_with('#')
                && color[1..].bytes().all(|b| b.is_ascii_hexdigit());
            let c = if safe { color } else { "#8b8f98" };
            let _ = write!(
                out,
                "--g1:color-mix(in srgb,{c} 48%,#12081f);--g2:{c};--g3:color-mix(in srgb,{c} 50%,#fff);--rim:color-mix(in srgb,{c} 24%,#fff);--t1:#ffe070;--t2:#f08a1c;"
            );
        }
    }
    out
}

pub fn worn(a: &Agent) -> (Accessory, Hat) {
    match a.hat {
        Hat::None => (a.accessory, Hat::None),
        hat => (Accessory::None, hat),
    }
}

/// What the id decides: the figure when nobody chose one, the eyes and its own rhythm.
struct Traits {
    figure: usize,
    gap: f32,
    tall: f32,
    eyes: usize,
    style: String,
    quirk: &'static str,
}

fn traits(id: &str) -> Traits {
    let mut dice = dice(id);
    dice(9);
    let figure = dice(SHAPES.len() as u32) as usize;
    let (gap, tall) = (2.5 + dice(3) as f32 * 0.35, 0.94 + dice(3) as f32 * 0.06);
    let eyes = dice(EYES.len() as u32) as usize;
    // Everyone blinks, looks and moves at their own irregular rhythm, never in unison.
    let blink_ms = 7600 + dice(7300);
    let blink_late = dice(blink_ms);
    let look_ms = 13100 + dice(6700);
    let look_late = dice(look_ms);
    let quirk = match dice(3) {
        0 => "face quirk-double",
        1 => "face quirk-wink",
        _ => "face quirk-curious",
    };
    let tilt = dice(7) as i32 - 3;
    let pace_ms = 17_300 + dice(9100);
    let pace_late = dice(pace_ms);
    let style = format!(
        "--blink:{blink_ms}ms;--late:-{blink_late}ms;--look:{look_ms}ms;--look-late:-{look_late}ms;--tilt:{tilt}deg;--pace:{pace_ms}ms;--pace-late:-{pace_late}ms;"
    );
    Traits {
        figure,
        gap,
        tall,
        eyes,
        style,
        quirk,
    }
}

fn shape(figure: Figure, otherwise: usize) -> &'static Shape {
    SHAPES
        .iter()
        .find(|s| s.figure == figure)
        .unwrap_or(&SHAPES[otherwise])
}

/// Adds the pieces, each with a colour that runs from top to bottom.
fn paint(out: &mut String, layers: &[Layer], uid: u32, n: &mut u32) {
    let ink = |c: &'static str| match c {
        "t1" => "var(--t1)",
        "t2" => "var(--t2)",
        "r" => "var(--rim)",
        c => c,
    };
    for (d, top, low, line, seen) in layers {
        let flat = top == low;
        let fill = if flat {
            ink(top).to_string()
        } else {
            *n += 1;
            let _ = write!(
                out,
                "<linearGradient id=\"f{uid}-{n}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop style=\"stop-color:{}\"/><stop offset=\"1\" style=\"stop-color:{}\"/></linearGradient>",
                ink(top),
                ink(low)
            );
            format!("url(#f{uid}-{n})")
        };
        let _ = if *line > 0.0 {
            write!(
                out,
                "<path d=\"{d}\" opacity=\"{seen}\" style=\"fill:none;stroke:{fill}\" stroke-width=\"{line}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"
            )
        } else {
            let edge = if flat { "" } else { " class=\"lit\"" };
            write!(
                out,
                "<path{edge} d=\"{d}\" opacity=\"{seen}\" style=\"fill:{fill}\"/>"
            )
        };
    }
}

/// The whole figure as SVG. Only drawings from art.rs and numbers go in, never text of a person.
fn draw(s: &Shape, t: &Traits, (accessory, hat): (Accessory, Hat), uid: u32) -> String {
    let mut o = String::with_capacity(4096);
    let mut n = 0;
    let body = s.body;
    let _ = write!(
        o,
        "<linearGradient id=\"f{uid}\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"4\" x2=\"0\" y2=\"37\"><stop offset=\".06\" style=\"stop-color:var(--g1)\"/><stop offset=\".56\" style=\"stop-color:var(--g2)\"/><stop offset=\"1\" style=\"stop-color:var(--g3)\"/></linearGradient>"
    );
    o.push_str("<g class=\"behind\">");
    paint(&mut o, s.behind, uid, &mut n);
    let _ = write!(
        o,
        "</g><path class=\"halo\" d=\"{body}\"/><path d=\"{body}\" style=\"fill:url(#f{uid})\"/><path class=\"shine\" d=\"{body}\"/><path class=\"rim\" d=\"{body}\"/>"
    );
    paint(&mut o, s.over, uid, &mut n);
    let on_head = is_hat(accessory, hat);
    if !on_head {
        o.push_str("<g class=\"crest\">");
        paint(&mut o, s.crest, uid, &mut n);
        o.push_str("</g>");
    }
    o.push_str("<g class=\"look\">");
    let (rx, ry, lean) = EYES[t.eyes];
    let ry = ry * t.tall;
    for (side, way) in [("l", -1.0), ("r", 1.0)] {
        let (x, y) = (20.0 + way * (rx + t.gap), s.eyes);
        let _ = write!(
            o,
            "<g class=\"eye eye-{side}\"><ellipse cx=\"{x}\" cy=\"{y}\" rx=\"{rx}\" ry=\"{ry}\" transform=\"rotate({lean} {x} {y})\"/></g>"
        );
    }
    let on_eyes = matches!(accessory, Accessory::Glasses | Accessory::Shades);
    let place = if on_head {
        format!(
            "translate(20 {}) scale({}) translate(-20 -10)",
            s.hat.0 + 10.0,
            s.hat.1
        )
    } else {
        let down = match accessory {
            Accessory::Glasses | Accessory::Shades => s.eyes - 20.0,
            Accessory::Headphones => (s.eyes - 21.5).max(0.0),
            Accessory::Flower => s.hat.0,
            _ => 0.0,
        };
        format!("translate(0 {down})")
    };
    if !on_eyes {
        o.push_str("</g>");
    }
    let _ = write!(o, "<g transform=\"{place}\"><g class=\"worn\">");
    paint(&mut o, drawing(accessory, hat), uid, &mut n);
    o.push_str("</g></g>");
    if on_eyes {
        o.push_str("</g>");
    }
    o
}

/// `busy` makes it livelier: the agent is at work. When it is done, it cheers.
#[component]
pub fn Face(
    #[prop(into)] agent: Signal<Agent>,
    #[prop(into, optional)] busy: Signal<bool>,
) -> impl IntoView {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let uid = COUNT.fetch_add(1, Ordering::Relaxed);
    let traits = StoredValue::new(traits(&agent.with_untracked(|a| a.id.clone())));
    let quirk = traits.with_value(|t| t.quirk);
    let cheer = RwSignal::new(false);
    Effect::new(move |was: Option<bool>| {
        let now = busy.get();
        if was == Some(true) && !now {
            cheer.set(true);
            set_timeout(
                move || {
                    cheer.try_set(false);
                },
                std::time::Duration::from_millis(1000),
            );
        }
        now
    });
    let glow = Memo::new(move |_| agent.with(|a| a.glow));
    let wears = Memo::new(move |_| agent.with(worn));
    let figure = Memo::new(move |_| agent.with(|a| a.figure));
    let paints = Memo::new(move |_| agent.with(color));
    let style = move || {
        let c = paints.get();
        traits.with_value(|t| format!("{}{}", t.style, tint(&c)))
    };
    let picture =
        move || traits.with_value(|t| draw(shape(figure.get(), t.figure), t, wears.get(), uid));
    let body = move || traits.with_value(|t| shape(figure.get(), t.figure).body);
    view! {
        <span class=quirk class:busy=busy class:cheer=cheer class:hat=move || { let (a, h) = wears.get(); is_hat(a, h) } aria-hidden="true" style=style>
            {move || glow.get().then(|| view! { <svg class="aura" viewBox="0 0 40 40"><path d=body /></svg> })}
            <svg class="figure" viewBox="0 0 40 40" inner_html=picture></svg>
        </span>
    }
}

/// These need room above the head.
fn is_hat(a: Accessory, hat: Hat) -> bool {
    hat != Hat::None
        || matches!(
            a,
            Accessory::Cap
                | Accessory::Beanie
                | Accessory::TopHat
                | Accessory::Crown
                | Accessory::Wizard
        )
}

/// The faces of a room: four at most, or three and how many more there are.
#[component]
pub fn Faces(
    #[prop(into)] members: Signal<Vec<String>>,
    #[prop(into, optional)] busy: Signal<bool>,
) -> impl IntoView {
    let w = smidvi();
    let all =
        Memo::new(move |_| members.with(|m| m.iter().filter(|id| w.agent(id).is_some()).count()));
    let first = move || {
        let most = if all.get() > 4 { 3 } else { 4 };
        members.with(|m| {
            m.iter()
                .filter_map(|id| w.agent(id))
                .take(most)
                .collect::<Vec<_>>()
        })
    };
    view! {
        <span class="faces" class:two=move || all.get() == 2 class:many=move || { all.get() > 2 }>
            <For each=first key=|a| a.id.clone() let:a>
                {
                    let (id, a) = (a.id.clone(), StoredValue::new(a));
                    let agent = Signal::derive(move || w.agent(&id).unwrap_or_else(|| a.get_value()));
                    view! { <Face agent busy /> }
                }
            </For>
            {move || Some(all.get()).filter(|n| *n > 4).map(|n| view! { <b class="more">{format!("+{}", (n - 3).min(99))}</b> })}
        </span>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_on_a_colour_stays_readable() {
        assert_eq!(ink_on("#e08a3c"), "#141414");
        assert_eq!(ink_on("#1d3b8a"), "#ffffff");
        assert_eq!(ink_on("odd"), "#141414");
    }

    #[test]
    fn the_iphone_draws_the_same_faces() {
        let swift = include_str!("../../ios/Smidvi/FaceArt.swift");
        let layers = |l: &[Layer]| {
            for (d, top, low, line, seen) in l {
                let layer = format!("Layer(\"{d}\", \"{top}\", \"{low}\", {line:?}, {seen:?})");
                assert!(swift.contains(&layer), "missing {layer}");
            }
        };
        for s in &SHAPES {
            assert!(swift.contains(&format!("body: path(\"{}\")", s.body)));
            assert!(swift.contains(&format!("eyes: {:?},", s.eyes)));
            assert!(swift.contains(&format!("hat: ({:?}, {:?}),", s.hat.0, s.hat.1)));
            assert!(swift.contains(&format!("(\"{}\", \"{}\")", s.nl, s.en)));
            layers(s.behind);
            layers(s.over);
            layers(s.crest);
        }
        for (a, hat, nl, en) in WARDROBE {
            assert!(
                swift.contains(&format!("(\"{nl}\", \"{en}\")")),
                "missing {en}"
            );
            layers(drawing(a, hat));
        }
        for (c, _, _, tints) in COLORS {
            let line = tints.map(|t| format!("\"{t}\"")).join(", ");
            assert!(swift.contains(&format!("\"{c}\": [{line}]")), "missing {c}");
        }
    }

    #[test]
    fn everything_but_nothing_has_a_drawing() {
        for (a, hat, ..) in WARDROBE {
            let nothing = a == Accessory::None && hat == Hat::None;
            assert_eq!(drawing(a, hat).is_empty(), nothing);
        }
    }

    #[test]
    fn a_chosen_figure_wins_from_the_id() {
        for s in &SHAPES {
            assert!(shape(s.figure, 0).figure == s.figure);
        }
        assert!(shape(Figure::Auto, 3).figure == SHAPES[3].figure);
    }

    #[test]
    fn a_strange_colour_never_gets_into_the_style() {
        assert!(!tint("red;background:url(x)").contains("url"));
        assert!(tint("#123456").contains("#123456"));
    }
}
