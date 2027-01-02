//! The menu beside everything: what each part is, how its icon moves, and how you arrange it.

use leptos::ev::{KeyboardEvent, MouseEvent, PointerEvent};
use leptos::prelude::*;
use smidvi_shared::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

use crate::parts::{Go, Icon};
use crate::side::Rings;
use crate::state::{Place, Smidvi, smidvi};
use crate::words::{self, t};

/// One part of the menu.
struct Part {
    name: &'static str,
    /// What you do there, in one sentence.
    what: &'static str,
    to: Place,
}

/// The agents are not here: they have their own list beside the menu.
fn part(id: &str) -> Option<Part> {
    let (name, what, to) = match id {
        "chats" => (
            t("Gesprekken", "Chats"),
            t(
                "Praat met je agents en kanalen.",
                "Talk with your agents and channels.",
            ),
            Place::Home,
        ),
        "threads" => (
            t("Threads", "Threads"),
            t(
                "Losse onderwerpen, elk met een eigen gesprek.",
                "Single topics, each with its own conversation.",
            ),
            Place::View("threads"),
        ),
        "email" => (
            t("E-mail", "Email"),
            t(
                "Lees en beantwoord je mail, met hulp van een agent.",
                "Read and answer your mail, with help from an agent.",
            ),
            Place::View("email"),
        ),
        "planning" => (
            t("Planning", "Schedule"),
            t(
                "Taken die vanzelf starten, op een vast moment.",
                "Tasks that start by themselves, at a set time.",
            ),
            Place::View("planning"),
        ),
        "workflows" => (
            t("Werkstromen", "Workflows"),
            t(
                "Laat agents na elkaar aan één klus werken.",
                "Let agents work on one job in turn.",
            ),
            Place::View("workflows"),
        ),
        "dashboard" => (
            t("Dashboard", "Dashboard"),
            t(
                "Je belangrijkste cijfers en kaarten bij elkaar.",
                "Your most important numbers and cards together.",
            ),
            Place::View("dashboard"),
        ),
        "marketplace" => (
            t("Marktplaats", "Marketplace"),
            t(
                "Skills en koppelingen om toe te voegen.",
                "Skills and connections to add.",
            ),
            Place::View("marketplace"),
        ),
        "usage" => (
            t("Gebruik", "Usage"),
            t(
                "Limieten en kosten per AI.",
                "Limits and costs for each AI.",
            ),
            Place::View("usage"),
        ),
        "library" => (
            t("Bibliotheek", "Library"),
            t(
                "Alle bestanden uit je gesprekken.",
                "All files from your conversations.",
            ),
            Place::Files,
        ),
        "computers" => (
            t("Computers", "Computers"),
            t(
                "Kijk mee op de computer van een agent.",
                "Watch the computer of an agent.",
            ),
            Place::View("computers"),
        ),
        "members" => (
            t("Leden", "Members"),
            t(
                "Wie mag inloggen, en met welke agents.",
                "Who can sign in, and with which agents.",
            ),
            Place::Members,
        ),
        "about" => (
            t("Over Smidvi", "About Smidvi"),
            t("Waar de naam vandaan komt.", "Where the name comes from."),
            Place::View("about"),
        ),
        "line" => (
            t("Scheidingslijn", "Divider"),
            t(
                "Een lijn tussen twee groepen.",
                "A line between two groups.",
            ),
            Place::Home,
        ),
        "memory" => (
            t("Geheugen", "Memory"),
            t(
                "Wat je agents over jou onthouden.",
                "What your agents remember about you.",
            ),
            Place::Memory,
        ),
        "skills" => (
            t("Skills", "Skills"),
            t(
                "Werkwijzen die je agents kennen.",
                "Ways of working that your agents know.",
            ),
            Place::Skills,
        ),
        "accounts" => (
            t("AI-accounts", "AI accounts"),
            t(
                "De AI-abonnementen waar je agents op draaien.",
                "The AI plans that your agents run on.",
            ),
            Place::Accounts,
        ),
        "vault" => (
            t("Kluis", "Vault"),
            t(
                "Wachtwoorden en sleutels, versleuteld bewaard.",
                "Passwords and keys, stored encrypted.",
            ),
            Place::Vault,
        ),
        "ssh" => (
            "SSH",
            t(
                "Servers waar je agents bij mogen.",
                "Servers that your agents may reach.",
            ),
            Place::Ssh,
        ),
        "settings" => (
            t("Instellingen", "Settings"),
            t(
                "Uiterlijk, meldingen, server en updates.",
                "Appearance, notifications, server and updates.",
            ),
            Place::Settings,
        ),
        "device" => (
            t("Apparaat en uitloggen", "Device and sign out"),
            t(
                "Dit apparaat en je wachtwoord.",
                "This device and your password.",
            ),
            Place::Devices,
        ),
        _ => return None,
    };
    Some(Part { name, what, to })
}

fn count(n: usize, one: &'static str, many: &'static str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The one thing that is new in a part, from what this screen already knows.
fn news(w: Smidvi, id: &str) -> String {
    let unread = |threads: bool| {
        w.chats.with(|l| {
            l.iter()
                .filter(|c| !c.archived && (c.kind == ChatKind::Thread) == threads)
                .map(|c| c.unread as usize)
                .sum::<usize>()
        })
    };
    match id {
        "chats" => {
            let busy = w.working.with(Vec::len);
            [
                Some(unread(false)).filter(|n| *n > 0).map(|n| {
                    count(
                        n,
                        t("nieuw bericht", "new message"),
                        t("nieuwe berichten", "new messages"),
                    )
                }),
                Some(busy).filter(|n| *n > 0).map(|n| {
                    count(
                        n,
                        t("agent is bezig", "agent is working"),
                        t("agents zijn bezig", "agents are working"),
                    )
                }),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
        }
        "threads" => Some(unread(true))
            .filter(|n| *n > 0)
            .map(|n| {
                count(
                    n,
                    t("nieuw bericht", "new message"),
                    t("nieuwe berichten", "new messages"),
                )
            })
            .unwrap_or_default(),
        "planning" => w.routines.with(|l| {
            l.iter()
                .filter(|r| r.on)
                .filter_map(|r| r.next.map(|at| (at, &r.name)))
                .min()
                .map(|(at, name)| format!("{}: {name}", words::short_ahead(at)))
                .unwrap_or_default()
        }),
        "usage" => Some(spent(w))
            .filter(|s| !s.is_empty())
            .map(|s| format!("{s} {}", t("deze maand", "this month")))
            .unwrap_or_default(),
        "members" => w
            .about
            .with(|s| count(s.people as usize, t("lid", "member"), t("leden", "members"))),
        "skills" => match w.proposals.with(Vec::len) {
            0 => w
                .skills
                .with(|l| count(l.len(), t("skill", "skill"), t("skills", "skills"))),
            n => count(
                n,
                t("voorstel wacht op jou", "proposal waits for you"),
                t("voorstellen wachten op jou", "proposals wait for you"),
            ),
        },
        "accounts" => w.accounts.with(|l| {
            let on = l
                .iter()
                .filter(|a| a.status == AccountStatus::Connected)
                .count();
            let full = l.iter().filter(|a| a.resting.is_some()).count();
            let mut text = count(
                on,
                t("account verbonden", "account connected"),
                t("accounts verbonden", "accounts connected"),
            );
            if full > 0 {
                text += &format!(", {full} {}", t("op de limiet", "at the limit"));
            }
            text
        }),
        "ssh" => w
            .ssh_servers
            .with(|l| count(l.len(), t("server", "server"), t("servers", "servers"))),
        "settings" => format!("{} {}", t("Versie", "Version"), env!("CARGO_PKG_VERSION")),
        "arrange" => w.menu.with(|m| {
            Some(
                m.parts()
                    .iter()
                    .filter(|p| **p != "agents" && !m.shows(p))
                    .count(),
            )
            .filter(|n| *n > 0)
            .map(|n| format!("{n} {}", t("verborgen", "hidden")))
            .unwrap_or_default()
        }),
        _ => String::new(),
    }
}

/// What the AIs reported as cost this month, in the currency with the most.
fn spent(w: Smidvi) -> String {
    w.about.with(|s| {
        let mut all: Vec<(String, f64)> = Vec::new();
        for c in &s.costs {
            match all.iter_mut().find(|a| a.0 == c.currency) {
                Some(a) => a.1 += c.month,
                None => all.push((c.currency.clone(), c.month)),
            }
        }
        all.into_iter()
            .filter(|a| a.1 > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(currency, amount)| words::money(amount, &currency))
            .unwrap_or_default()
    })
}

/// An icon in pieces. The pieces with a letter move when you point at the button; how is in
/// the style sheet, under the name of the part.
#[component]
fn Live(name: &'static str) -> impl IntoView {
    let inside = match name {
        "chats" => {
            r#"<path d="M12 4c5 0 8.5 3 8.5 7s-3.5 7-8.5 7c-1 0-2-.1-2.9-.4L4.5 20l1.2-3.8C4.3 15 3.5 13.1 3.5 11 3.5 7 7 4 12 4Z"/><path class="a" d="M9 10.5v1.5M15 10.5v1.5"/>"#
        }
        "threads" => {
            r#"<path d="M9 4L7 20M17 4l-2 16"/><path class="a" pathLength="1" d="M4.5 9h16"/><path class="b" pathLength="1" d="M3.5 15h16"/>"#
        }
        "email" => r#"<path d="M4 6h16v12H4Z"/><path class="a" d="M4 7l8 6 8-6"/>"#,
        "planning" => {
            r#"<path d="M4 6h16v14H4ZM4 10.5h16M8.5 3.5v4M15.5 3.5v4"/><path class="b" d="M8 14.5h3"/><path class="a" d="M4 10.5h16V20H4Z"/>"#
        }
        "workflows" => {
            r#"<path class="a" d="M4 4.5h6v5H4Z"/><path class="b" pathLength="1" d="M10 7h4"/><path class="c" d="M14 4.5h6v5h-6Z"/><path class="d" pathLength="1" d="M7 9.5v7.5h7"/><path class="e" d="M14 14.5h6v5h-6Z"/>"#
        }
        "dashboard" => {
            r#"<path class="a" d="M4 4h7v9H4Z"/><path class="b" d="M13 4h7v5h-7Z"/><path class="c" d="M13 11h7v9h-7Z"/><path class="d" d="M4 15h7v5H4Z"/>"#
        }
        "marketplace" => {
            r#"<path d="M5 9.5V20h14V9.5"/><path class="a" d="M3.5 9.5L5.5 4h13l2 5.5Z"/><path class="b" d="M10 20v-6h4v6"/>"#
        }
        "usage" => {
            r#"<path d="M3 20h18.5"/><path class="a" d="M5 20v-7"/><path class="b" d="M10 20V9"/><path class="c" d="M15 20v-5"/><path class="d" d="M20 20V5"/>"#
        }
        "library" => {
            r#"<path d="M3.5 18V6a1 1 0 0 1 1-1h4.2l2 2.5h8.8a1 1 0 0 1 1 1v2"/><path class="a" d="M3.5 10.5h17V18a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1Z"/>"#
        }
        "computers" => {
            r#"<path d="M3.5 5h17v11h-17ZM9 20h6M12 16v4"/><path class="a" pathLength="1" d="M6.5 10.5h2.5l1.5-2.5 2.5 5 1.5-2.5h3"/>"#
        }
        "members" => {
            r#"<path d="M9 5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7ZM2.5 19a6.5 6.5 0 0 1 13 0"/><path class="a" d="M16 5.5a3.5 3.5 0 0 1 0 6M18 14.5a6.5 6.5 0 0 1 3.5 4.5"/>"#
        }
        "memory" => {
            r#"<g class="a"><path d="M6 4h12v16l-6-4-6 4Z"/><path class="b" pathLength="1" d="M9.5 9.5l2 2 3.5-3.5"/></g>"#
        }
        "skills" => {
            r#"<path d="M5 4h10l4 4v12H5ZM15 4v4h4"/><path class="a" pathLength="1" d="M8 12h8"/><path class="b" pathLength="1" d="M8 16h6"/>"#
        }
        "accounts" => {
            r#"<path class="a" d="M14 4a4 4 0 1 0-3.6 5.7L4 16v4h4l1.5-1.5V17H12v-2.5h2.5L16 13l1.5 1.5L20 12l-6.7-6.7A4 4 0 0 0 14 4Zm1 3.5a1 1 0 1 0 0-2 1 1 0 0 0 0 2Z"/>"#
        }
        "vault" => {
            r#"<path d="M5 4h14v16H5ZM12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z"/><path class="a" d="M12 10v4M10 12h4"/>"#
        }
        "ssh" => {
            r#"<path d="M4 5h16v14H4Z"/><path class="a" d="M7 9l3 3-3 3"/><path class="b" d="M12 15h5"/>"#
        }
        "settings" | "device" => {
            r#"<path d="M4 7h16M4 17h16"/><circle class="a" cx="16" cy="7" r="2.5"/><circle class="b" cx="8" cy="17" r="2.5"/>"#
        }
        "fold" => r#"<path d="M4 5h16v14H4Z"/><path class="a" d="M10 5v14"/>"#,
        "arrange" => {
            r#"<path class="a" d="M4 20h4L19.5 8.5l-4-4L4 16ZM13 7l4 4"/><path class="b" pathLength="1" d="M13 20h7"/>"#
        }
        "line" => r#"<path d="M4 12h16"/>"#,
        _ => "",
    };
    view! { <svg class=format!("icon live {name}") viewBox="0 0 24 24" aria-hidden="true" inner_html=inside></svg> }
}

/// A part that a hand holds.
#[derive(Clone)]
struct Held {
    id: &'static str,
    from: f64,
    /// The list it moves in: the menu itself, or the window to arrange it.
    list: HtmlElement,
    moved: bool,
}

fn rows(list: &HtmlElement) -> Vec<(String, HtmlElement)> {
    let Ok(found) = list.query_selector_all("[data-part]") else {
        return Vec::new();
    };
    (0..found.length())
        .filter_map(|n| found.get(n)?.dyn_into::<HtmlElement>().ok())
        .filter_map(|e| Some((e.get_attribute("data-part")?, e)))
        .filter(|(id, _)| MENU.contains(&id.as_str()))
        .collect()
}

/// Draws the new order, and lets every row glide from where it was.
fn glide(list: HtmlElement, change: impl FnOnce() + 'static) {
    let before: Vec<_> = rows(&list)
        .into_iter()
        .map(|(id, e)| (id, e.offset_top()))
        .collect();
    change();
    leptos::task::spawn_local(async move {
        leptos::task::tick().await;
        let moved: Vec<_> = rows(&list)
            .into_iter()
            .filter_map(|(id, e)| {
                let by = before.iter().find(|b| b.0 == id)?.1 - e.offset_top();
                (by != 0).then(|| (e.style(), by))
            })
            .collect();
        for (style, by) in &moved {
            let _ = style.set_property("transition", "none");
            let _ = style.set_property("translate", &format!("0 {by}px"));
        }
        let _ = list.offset_height();
        for (style, _) in &moved {
            let _ = style.remove_property("transition");
            let _ = style.remove_property("translate");
        }
    });
}

/// The menu with one part put before or after another.
fn beside(menu: &Menu, id: &str, other: &str, after: bool) -> Menu {
    let mut menu = menu.clone();
    if let Some(at) = menu
        .parts()
        .iter()
        .filter(|p| **p != id)
        .position(|p| *p == other)
    {
        menu.place(id, at + after as usize);
    }
    menu
}

/// The menu beside everything. On a phone it is a sheet with names, behind the menu key.
#[component]
pub fn Rail(menu: RwSignal<bool>, shut: RwSignal<bool>) -> impl IntoView {
    let w = smidvi();
    let label = move || {
        if shut.get() {
            t("Lijst tonen", "Show the list")
        } else {
            t("Lijst verbergen", "Hide the list")
        }
    };
    let fold = move |_| {
        shut.update(|s| *s = !*s);
        words::keep("side.shut", if shut.get_untracked() { "on" } else { "" });
    };
    // What each part has to tell in few letters, where there is room for it: on a phone.
    let value = move |id: &'static str| match id {
        "planning" => w
            .routines
            .with(|l| l.iter().filter(|r| r.on).filter_map(|r| r.next).min())
            .map(words::short_ahead)
            .unwrap_or_default(),
        "usage" => spent(w),
        "members" => w.about.with(|s| s.people.to_string()),
        _ => String::new(),
    };
    let here = move |id: &'static str| {
        w.place.with(|p| match id {
            "chats" => matches!(p, Place::Chat(_) | Place::Agent(_) | Place::Room(_)),
            "planning" => matches!(p, Place::Routine(_) | Place::Routines),
            "settings" | "device" => matches!(p, Place::Devices | Place::Pair),
            _ => false,
        })
    };
    let item = move |id: &'static str, lifted: Signal<bool>| {
        let Part { name, what, to } = part(id)?;
        let class = Signal::derive(move || {
            format!(
                "{}{}",
                if here(id) { "here " } else { "" },
                if lifted.get() { "lifted" } else { "" }
            )
            .trim()
            .to_string()
        });
        Some(view! {
            <Go to class label=name quiet=true attr:data-part=id attr:aria-description=what>
                <Live name=id /><span aria-hidden="true">{name}</span><small>{move || value(id)}</small>
            </Go>
        })
    };

    // While a hand moves a part, this is the menu, and only letting go keeps it.
    let draft = RwSignal::new(None::<Menu>);
    let held = StoredValue::new_local(None::<Held>);
    let holds = RwSignal::new("");
    // The click that belongs to letting go does not open a page.
    let let_go = StoredValue::new(false);
    let now = Memo::new(move |_| draft.get().unwrap_or_else(|| w.menu.get()));
    let lifted = move |id: &'static str| Signal::derive(move || holds.get() == id);
    let arranging = RwSignal::new(false);

    // The card beside a button: which part, and the middle of its button.
    let peek = RwSignal::new(None::<(String, f64, f64)>);
    let wish = StoredValue::new(0_u32);
    let hide = move || {
        wish.update_value(|n| *n += 1);
        if peek.with_untracked(Option::is_some) {
            peek.set(None);
        }
    };
    let show = move |e: Element, wait: u64| {
        let Some(id) = e.get_attribute("data-part").filter(|id| id != "line") else {
            return;
        };
        if peek.with_untracked(|p| p.as_ref().is_some_and(|p| p.0 == id)) {
            return;
        }
        wish.update_value(|n| *n += 1);
        let mine = wish.get_value();
        let wait = if peek.with_untracked(Option::is_some) {
            0
        } else {
            wait
        };
        set_timeout(
            move || {
                if wish.try_get_value() == Some(mine) && e.is_connected() {
                    let r = e.get_bounding_client_rect();
                    peek.set(Some((id, r.top() + r.height() / 2.0, r.right())));
                }
            },
            std::time::Duration::from_millis(wait),
        );
    };
    let over = move |e: &web_sys::Event| {
        e.target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|t| t.closest("[data-part]").ok().flatten())
    };

    let hold = move |e: &PointerEvent, list: HtmlElement| {
        // A new press always counts, also when the browser was late with the timer below.
        let_go.set_value(false);
        let id = over(e).and_then(|p| p.get_attribute("data-part"));
        if let Some(id) = id.and_then(|id| MENU.iter().find(|m| **m == id))
            && e.button() == 0
            && !w.member()
        {
            held.set_value(Some(Held {
                id,
                from: e.client_y() as f64,
                list,
                moved: false,
            }));
        }
    };
    let drag = window_event_listener(leptos::ev::pointermove, move |e| {
        let Some(mut h) = held.get_value() else {
            return;
        };
        let y = e.client_y() as f64;
        if !h.moved {
            if (y - h.from).abs() < 6.0 {
                return;
            }
            h.moved = true;
            hide();
            holds.set(h.id);
            held.set_value(Some(h.clone()));
        }
        // Where each row belongs, also while it still glides.
        let top = h.list.get_bounding_client_rect().top() - h.list.scroll_top() as f64;
        let others: Vec<_> = rows(&h.list).into_iter().filter(|r| r.0 != h.id).collect();
        let next = others
            .iter()
            .find(|(_, e)| top + e.offset_top() as f64 + e.offset_height() as f64 / 2.0 > y)
            .map(|r| (r.0.clone(), false))
            .or_else(|| others.last().map(|r| (r.0.clone(), true)));
        let Some((other, after)) = next else {
            return;
        };
        // Near an edge the list moves along.
        let space = h.list.get_bounding_client_rect();
        if y < space.top() + 32.0 {
            h.list.set_scroll_top(h.list.scroll_top() - 8);
        } else if y > space.bottom() - 32.0 {
            h.list.set_scroll_top(h.list.scroll_top() + 8);
        }
        let old = now.get_untracked();
        let order: Vec<_> = rows(&h.list).into_iter().map(|r| r.0).collect();
        let new = beside(&old, h.id, &other, after);
        let seen: Vec<_> = new
            .parts()
            .into_iter()
            .filter(|p| order.iter().any(|o| o == p))
            .collect();
        if seen != order {
            glide(h.list, move || draft.set(Some(new)));
        }
    });
    let end = move |keep: bool| {
        let Some(h) = held.get_value() else {
            return;
        };
        held.set_value(None);
        if !h.moved {
            return;
        }
        holds.set("");
        let_go.set_value(true);
        set_timeout(
            move || {
                let_go.try_set_value(false);
            },
            std::time::Duration::from_millis(0),
        );
        if let Some(new) = draft.get_untracked() {
            if keep {
                w.keep_menu(new);
                draft.set(None);
            } else {
                glide(h.list, move || draft.set(None));
            }
        }
    };
    let drop = window_event_listener(leptos::ev::pointerup, move |_| end(true));
    let lost = window_event_listener(leptos::ev::pointercancel, move |_| end(false));
    on_cleanup(move || {
        drag.remove();
        drop.remove();
        lost.remove();
    });

    // Moves a part one place among those you see in the list, and keeps the focus on it.
    let said = RwSignal::new(String::new());
    let step = move |id: &'static str, key: &str, list: HtmlElement, focus: &'static str| {
        let order: Vec<_> = rows(&list).into_iter().map(|r| r.0).collect();
        let Some(at) = order.iter().position(|p| p == id) else {
            return false;
        };
        let to = match key {
            "ArrowUp" => at.saturating_sub(1),
            "ArrowDown" => (at + 1).min(order.len() - 1),
            "Home" => 0,
            "End" => order.len() - 1,
            _ => return false,
        };
        if to != at {
            let new = beside(&now.get_untracked(), id, &order[to], to > at);
            glide(list.clone(), move || w.keep_menu(new));
            said.set(format!(
                "{}: {} {} {}",
                part(id).map(|p| p.name).unwrap_or_default(),
                to + 1,
                t("van", "of"),
                order.len()
            ));
            leptos::task::spawn_local(async move {
                leptos::task::tick().await;
                if let Ok(Some(e)) = list.query_selector(&format!("[data-part={id}]{focus}"))
                    && let Ok(e) = e.dyn_into::<HtmlElement>()
                {
                    let _ = e.focus();
                }
            });
        }
        true
    };

    let server = move || {
        let name = w.server_identity.get().0;
        if name.is_empty() {
            crate::brand::name().to_owned()
        } else {
            name
        }
    };
    let mark = move || {
        let logo = w.server_identity.get().1;
        if logo.is_empty() {
            view! { <i class="server-mark"></i> }.into_any()
        } else {
            view! { <img class="server-mark" alt="" src=format!("/files/{logo}/image.png") /> }
                .into_any()
        }
    };
    let mine = if w.member() {
        "/settings/device"
    } else {
        "/settings/profile"
    };
    let owner = move || {
        w.about.with(|s| {
            s.member
                .as_ref()
                .map_or(s.owner.clone(), |m| m.name.clone())
        })
    };
    let nav = NodeRef::<leptos::html::Nav>::new();
    Effect::new(move |before: Option<bool>| {
        let open = menu.get();
        if open != before.unwrap_or(false) {
            // The focus goes along: into the menu, and back to its key.
            let to = if open {
                nav.get_untracked()
                    .and_then(|n| n.query_selector("a").ok().flatten())
            } else {
                document().query_selector(".menu-key").ok().flatten()
            };
            if let Some(to) = to.and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                let _ = to.focus();
            }
        }
        open
    });
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" {
            hide();
            end(false);
            if !arranging.get_untracked() {
                menu.set(false);
            }
        }
    });
    // The settings have a button for it too.
    let asked = window_event_listener(
        leptos::ev::Custom::<web_sys::Event>::new("smidvi-menu"),
        move |_| arranging.set(!w.member()),
    );
    on_cleanup(move || {
        keys.remove();
        asked.remove();
    });
    Effect::new(move || {
        w.place.track();
        menu.set(false);
        hide();
    });
    let of_nav = move || nav.get_untracked();
    let on_key = move |e: KeyboardEvent| {
        if e.alt_key()
            && !w.member()
            && let Some(list) = of_nav()
            && let Some(id) = over(&e).and_then(|p| p.get_attribute("data-part"))
            && let Some(id) = MENU.iter().find(|m| **m == id)
            && step(id, &e.key(), list, "")
        {
            e.prevent_default();
            hide();
        }
    };
    let card = move || {
        peek.get().and_then(|(id, y, x)| {
            let (name, what) = match id.as_str() {
                "fold" => (label(), t("De lijst met agents en threads.", "The list of agents and threads.")),
                "arrange" => (t("Menu aanpassen", "Arrange the menu"), t("Versleep knoppen, of verberg wat je niet gebruikt.", "Drag buttons, or hide what you do not use.")),
                other => part(other).map(|p| (p.name, p.what))?,
            };
            Some(view! {
                <div class="peek" aria-hidden="true" style=format!("--y:{y}px;--x:{x}px")>
                    <b>{name}</b><span>{what}</span>
                    {move || Some(news(w, &id)).filter(|n| !n.is_empty()).map(|n| view! { <small>{n}</small> })}
                </div>
            })
        })
    };
    view! {
        <Show when=move || menu.get()><div class="veil rail-veil" on:click=move |_| menu.set(false)></div></Show>
        <nav class="rail" id="rail" node_ref=nav class:open=menu class:moving=move || !holds.get().is_empty() aria-label=t("Onderdelen", "Sections")
            on:dragstart=move |e| e.prevent_default()
            on:pointerdown=move |e| if e.pointer_type() == "mouse" && let Some(list) = of_nav() { hold(&e, list) }
            on:click:capture=move |e: MouseEvent| { hide(); if let_go.get_value() { e.prevent_default(); e.stop_propagation(); } }
            on:pointerover=move |e| if e.pointer_type() != "touch" && e.buttons() == 0 && let Some(p) = over(&e) { show(p, 160) }
            on:pointerleave=move |_| hide()
            on:focusin=move |e| if let Some(p) = over(&e) && p.matches(":focus-visible").unwrap_or(false) { show(p, 0) }
            on:focusout=move |_| hide()
            on:scroll=move |_| hide()
            on:keydown=on_key
        >
            <header class="drawer-head">
                {mark}
                <b>{server}</b>
                <small><i class="state" class:off=move || !w.online.get()></i>{move || if w.online.get() { t("Verbonden", "Connected") } else { t("Geen verbinding", "No connection") }}
                    {move || (!w.member()).then(|| format!(" · {}", w.about.with(|s| count(s.people as usize, t("lid", "member"), t("leden", "members")))))}</small>
                <Go to=if w.member() { Place::Devices } else { Place::Settings } class="round" label=t("Instellingen", "Settings")><Icon name="settings" /></Go>
            </header>
            <button type="button" class="tool" data-part="fold" on:click=fold aria-label=label aria-pressed=move || shut.get().to_string()><Live name="fold" /></button>
            {if w.member() {
                let still = Signal::derive(|| false);
                view! {
                    {item("chats", still)}
                    <span class="gap"></span>
                    {item("device", still)}
                }.into_any()
            } else {
                view! {
                    <For each=move || now.with(|m| m.parts().into_iter().filter(|p| *p != "agents" && m.shows(p)).collect::<Vec<_>>()) key=|id| *id let:id>
                        {if id == "line" {
                            view! { <hr data-part="line" class:lifted=lifted(id) /> }.into_any()
                        } else {
                            item(id, lifted(id)).into_any()
                        }}
                    </For>
                    <span class="gap"></span>
                    <button type="button" class="tool arrange-key" data-part="arrange" aria-haspopup="dialog" on:click=move |_| arranging.set(true)
                        aria-label=t("Menu aanpassen", "Arrange the menu")>
                        <Live name="arrange" /><span aria-hidden="true">{t("Menu aanpassen", "Arrange the menu")}</span><small>{move || news(w, "arrange")}</small>
                    </button>
                    {item("settings", Signal::derive(|| false))}
                }.into_any()
            }}
            <footer class="drawer-foot">
                <Rings />
                <a class="me" href=mine on:click=move |e| { if !(e.ctrl_key() || e.meta_key() || e.shift_key()) { e.prevent_default(); w.go_path(mine); } }>
                    <i aria-hidden="true">{move || owner().chars().next().unwrap_or('?').to_uppercase().to_string()}</i>
                    <b>{owner}</b><small>{move || if w.member() { t("Lid", "Member") } else { t("Eigenaar", "Owner") }}</small>
                </a>
            </footer>
            <Go to=Place::View("about") class=Signal::derive(move || if w.place.with(|p| *p == Place::View("about")) { "about here".to_string() } else { "about".to_string() })
                label=t("Over Smidvi", "About Smidvi") quiet=true attr:data-part="about">
                {mark}<span aria-hidden="true">{t("Over Smidvi", "About Smidvi")}</span>
            </Go>
        </nav>
        {card}
        <Show when=move || arranging.get()>
            {
                let window = NodeRef::<leptos::html::Dialog>::new();
                let list = NodeRef::<leptos::html::Ul>::new();
                let of_list = move || list.get_untracked().map(Into::into);
                Effect::new(move || if let Some(d) = window.get() && !d.open() { let _ = d.show_modal(); });
                let close = move || if let Some(d) = window.get_untracked() { d.close() };
                view! {
                    <dialog class="arrange" node_ref=window aria-labelledby="arrange-name" aria-describedby="arrange-how"
                        on:close=move |_| { end(false); arranging.set(false); said.set(String::new()) }
                        on:click=move |e| if e.target() == e.current_target() && !let_go.get_value() { close() }>
                        <header>
                            <h2 id="arrange-name">{t("Menu aanpassen", "Arrange the menu")}</h2>
                            <button type="button" class="tool" aria-label=t("Sluiten", "Close") on:click=move |_| close()><Icon name="close" /></button>
                            <p id="arrange-how">{t("Sleep aan de puntjes, of kies ze en gebruik de pijltjestoetsen. Geldt op al je apparaten.", "Drag the dots, or select them and use the arrow keys. Applies to all your devices.")}</p>
                        </header>
                        <ul node_ref=list class:moving=move || !holds.get().is_empty()>
                            <For each=move || now.with(|m| m.parts().into_iter().filter(|p| *p != "agents").collect::<Vec<_>>()) key=|id| *id let:id>
                                {part(id).map(|Part { name, what, to }| {
                                    let shown = move || now.with(|m| m.shows(id));
                                    let to = StoredValue::new(to);
                                    view! {
                                        <li data-part=id class:lifted=lifted(id) class:away=move || !shown()>
                                            <button type="button" class="grip" aria-label=format!("{name} {}", t("verplaatsen", "move"))
                                                on:pointerdown=move |e| if let Some(l) = of_list() { e.prevent_default(); hold(&e, l) }
                                                on:keydown=move |e| if let Some(l) = of_list() && step(id, &e.key(), l, " .grip") { e.prevent_default() }>
                                                <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01" /></svg>
                                            </button>
                                            <Live name=id />
                                            {if id == "line" {
                                                view! { <span class="to"><b>{name}</b><small>{what}</small></span> }.into_any()
                                            } else {
                                                view! { <a class="to" href=move || to.with_value(Place::path) on:click=move |e| {
                                                    if !(e.ctrl_key() || e.meta_key() || e.shift_key()) { e.prevent_default(); close(); w.go(to.get_value()); }
                                                }><b>{name}</b><small>{what}</small></a> }.into_any()
                                            }}
                                            {(id != "chats").then(|| view! {
                                                <input type="checkbox" role="switch" aria-label=format!("{name} {}", t("tonen", "show")) prop:checked=shown
                                                    on:change=move |_| {
                                                        let mut m = now.get_untracked();
                                                        if m.shows(id) { m.hidden.push(id.into()) } else { m.hidden.retain(|h| h != id) }
                                                        w.keep_menu(m);
                                                    } />
                                            })}
                                        </li>
                                    }
                                })}
                            </For>
                        </ul>
                        <footer>
                            <button type="button" class="quiet" disabled=move || w.menu.with(|m| *m == Menu::default())
                                on:click=move |_| if let Some(l) = of_list() { glide(l, move || w.keep_menu(Menu::default())) }>{t("Standaard herstellen", "Restore default")}</button>
                            <button type="button" class="main" on:click=move |_| close()>{t("Klaar", "Done")}</button>
                        </footer>
                        <p class="sr-only" role="status">{said}</p>
                    </dialog>
                }
            }
        </Show>
    }
}
