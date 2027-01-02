//! The small pieces that every screen uses.

use leptos::ev::MouseEvent;
use leptos::prelude::*;
use smidvi_shared::*;

use crate::state::{Place, smidvi};
use crate::words::{self, t};

/// Drawn on a grid of 24, with one kind of line.
#[component]
pub fn Icon(name: &'static str) -> impl IntoView {
    let d = match name {
        "chats" => {
            "M12 4c5 0 8.5 3 8.5 7s-3.5 7-8.5 7c-1 0-2-.1-2.9-.4L4.5 20l1.2-3.800C4.300 15 3.5 13.100 3.5 11 3.5 7 7 4 12 4ZM9 10.5v1.5M15 10.5v1.5"
        }
        "room" => "M9 4L7 20M17 4l-2 16M4.5 9h16M3.5 15h16",
        "face" => {
            "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17ZM9 10v1.5M15 10v1.5M9 15c1.800 1.400 4.200 1.400 6 0"
        }
        "mail" => "M4 6h16v12H4ZM4 7.5l8 6 8-6",
        "plan" => "M4 6h16v14H4ZM4 10.5h16M8.500 3.500v4M15.500 3.500v4M8 14.500h3",
        "flow" => "M4 4.500h6v5H4ZM14 14.500h6v5h-6ZM7 9.500v7.500h7M14 4.500h6v5h-6ZM10 7h4",
        "board" => "M4 4h7v9H4ZM13 4h7v5h-7ZM13 11h7v9h-7ZM4 15h7v5H4Z",
        "shop" => "M5 9.500V20h14V9.500M3.500 9.500L5.500 4h13l2 5.500ZM10 20v-6h4v6",
        "chart" => "M5 20v-7M10 20V9M15 20v-5M20 20V5M3 20h18.500",
        "library" => {
            "M3.5 10.5V6a1 1 0 0 1 1-1h4.2l2 2.5h8.8a1 1 0 0 1 1 1v2M3.5 10.5h17V18a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1Z"
        }
        "screen" => "M3.500 5h17v11h-17ZM9 20h6M12 16v4",
        "people" => {
            "M9 5a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7ZM2.500 19a6.500 6.500 0 0 1 13 0M16 5.500a3.500 3.500 0 0 1 0 6M18 14.500a6.500 6.500 0 0 1 3.500 4.500"
        }
        "menu" => "M5 8.5h14M5 15.5h9",
        "side" => "M4 5h16v14H4ZM10 5v14",
        "tune" => {
            "M4 8h8M18 8h2M4 16h2M12 16h8M15 5.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5ZM9 13.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5Z"
        }
        "plus" => "M12 5v14M5 12h14",
        "search" => "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14ZM16 16l4.5 4.5",
        "back" => "M15 5l-7 7 7 7",
        "down" => "M6 9l6 6 6-6",
        "to-end" => "M12 5v14M6 13l6 6 6-6",
        "send" => "M12 19V5M6 11l6-6 6 6",
        "stop" => "M7 7h10v10H7Z",
        "clip" => {
            "M20 11.5l-8 8a5 5 0 0 1-7-7l8.5-8.5a3.4 3.4 0 0 1 4.8 4.8l-8.4 8.4a1.7 1.7 0 0 1-2.4-2.4l7.6-7.6"
        }
        "close" => "M6 6l12 12M18 6L6 18",
        "copy" => "M9 9h11v11H9ZM5 15H4V4h11v1",
        "check" => "M5 12.5l4.5 4.5L19 7.5",
        "clock" => "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17ZM12 7.5V12l3 2",
        "hourglass" => "M6 3h12M6 21h12M7.5 3v4.5L12 12l4.5-4.5V3M7.5 21v-4.5L12 12l4.5 4.5V21",
        "memory" => "M6 4h12v16l-6-4-6 4Z",
        "settings" => {
            "M4 7h9M19 7h1M4 17h1M11 17h9M16 4.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5ZM8 14.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5Z"
        }
        "edit" => "M4 20h4L19.5 8.5l-4-4L4 16ZM13 7l4 4",
        "thread" => "M4 5h16v11H10l-5 4v-4H4Z",
        "file" => "M6 3h8l5 5v13H6ZM14 3v5h5",
        "box" => "M4 5h16v4H4ZM5.5 9v10h13V9M10 13h4",
        "trash" => "M5 7h14M9 7V4h6v3M7 7l1 13h8l1-13",
        "play" => "M8 5l11 7-11 7Z",
        "key" => {
            "M14 4a4 4 0 1 0-3.6 5.7L4 16v4h4l1.5-1.5V17H12v-2.5h2.5L16 13l1.5 1.5L20 12l-6.7-6.7A4 4 0 0 0 14 4Zm1 3.5a1 1 0 1 0 0-2 1 1 0 0 0 0 2Z"
        }
        "safe" => {
            "M5 4h14v16H5ZM12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Zm0 3a1 1 0 1 0 0 2 1 1 0 0 0 0-2Z"
        }
        "ssh" => "M4 5h16v14H4ZM7 9l3 3-3 3M12 15h5",
        "skills" => "M5 4h10l4 4v12H5ZM15 4v4h4M8 12h8M8 16h6",
        "bell" => "M6 16h12l-1.5-2V10a4.5 4.5 0 0 0-9 0v4ZM10 19a2 2 0 0 0 4 0",
        "bell-off" => {
            "M6 16h12l-1.5-2V10a4.5 4.5 0 0 0-7-3.7M8 8.5V10v4L6 16M10 19a2 2 0 0 0 4 0M4 4l16 16"
        }
        _ => "",
    };
    view! { <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d=d /></svg> }
}

/// A link inside the app. It is a real one, so it also opens in a new tab.
#[component]
pub fn Go(
    #[prop(into)] to: Signal<Place>,
    #[prop(into, optional)] class: Signal<String>,
    #[prop(optional)] label: &'static str,
    /// The name is shown in another way than by the browser.
    #[prop(optional)]
    quiet: bool,
    children: Children,
) -> impl IntoView {
    let w = smidvi();
    let go = move |e: MouseEvent| {
        if !(e.ctrl_key() || e.meta_key() || e.shift_key()) {
            e.prevent_default();
            w.go(to.get_untracked());
        }
    };
    view! {
        <a
            href=move || to.with(Place::path)
            class=move || {
                let here = w.place.with(|p| to.with(|t| p == t));
                class.with(|c| if here { format!("{c} here") } else { c.clone() })
            }
            aria-label=(!label.is_empty()).then_some(label)
            title=(!label.is_empty() && !quiet).then_some(label)
            on:click=go
        >
            {children()}
        </a>
    }
}

/// A button for something that cannot be undone: the first press only asks.
#[component]
pub fn Sure(
    label: &'static str,
    ask: &'static str,
    #[prop(into)] yes: Callback<()>,
) -> impl IntoView {
    let asked = RwSignal::new(false);
    let since = StoredValue::new(0);
    // The second half of a double click is not an answer to the question.
    let press = move |_| {
        if !asked.get_untracked() {
            since.set_value(crate::words::now());
            asked.set(true);
        } else if crate::words::now() - since.get_value() > 600 {
            asked.set(false);
            yes.run(());
        }
    };
    view! {
        <button
            type="button"
            class="danger"
            class:asked=asked
            on:click=press
            on:blur=move |_| asked.set(false)
        >
            {move || if asked.get() { ask } else { label }}
        </button>
    }
}

/// The frame of every page beside the chats.
#[component]
pub fn Page(
    #[prop(into)] title: Signal<String>,
    #[prop(optional)] back: Option<Place>,
    children: Children,
) -> impl IntoView {
    view! {
        <section class="page">
            <header class="top">
                <Go to=back.unwrap_or(Place::Home) class="tool back" label=t("Terug", "Back")><Icon name="back" /></Go>
            </header>
            <div class="sheet"><div class="column"><h1>{title}</h1>{children()}</div></div>
        </section>
    }
}

/// The choices a brain gives: model, effort and whatever else it has.
#[component]
pub fn Settings(
    #[prop(optional)] new_agent: bool,
    #[prop(into)] brain: Signal<String>,
    #[prop(optional, into)] account: Option<Signal<Option<String>>>,
    #[prop(into)] options: Signal<Options>,
    #[prop(into)] change: Callback<Options>,
) -> impl IntoView {
    let w = smidvi();
    let list = RwSignal::new(Vec::<Setting>::new());
    let busy = RwSignal::new(false);
    let problem = RwSignal::new(String::new());
    let turns = StoredValue::new(0u32);
    let shown = StoredValue::new((String::new(), None::<String>));
    // A chosen model decides which other choices there are, so the brain is asked again.
    Effect::new(move || {
        let (id, options) = (brain.get(), options.get());
        let acc = account.and_then(|s| s.get());
        if id.is_empty() {
            return;
        }
        // Until the brain answers, what it said before is there to choose from.
        if shown.get_value() != (id.clone(), acc.clone()) {
            list.set(
                w.brains
                    .with_untracked(|l| l.iter().find(|b| b.id == id).map(|b| b.settings.clone()))
                    .unwrap_or_default(),
            );
            problem.set(String::new());
            shown.set_value((id.clone(), acc.clone()));
        }
        busy.set(true);
        let turn = turns.with_value(|t| t + 1);
        turns.set_value(turn);
        leptos::task::spawn_local(async move {
            let answer = crate::line::ask(Ask::Brain {
                id,
                options,
                account: acc,
            })
            .await;
            // Closed meanwhile, or asked again.
            if turns.try_get_value() != Some(turn) {
                return;
            }
            busy.set(false);
            match answer {
                Ok(Answer::Brain(b)) => {
                    problem.set(b.problem);
                    list.set(b.settings);
                }
                Ok(_) => {}
                Err(why) => problem.set(words::fault(&why)),
            }
        });
    });
    // A provider can expose effort only after selecting a model. Re-evaluate the
    // advertised choices after each response and never overwrite a manual choice.
    if new_agent {
        Effect::new(move |_| {
            let (provider, model, effort) = w.agent_defaults.get();
            let id = brain.get();
            let settings = list.get();
            if busy.get() || (!provider.is_empty() && provider != id) {
                return;
            }
            let mut selected = options.get_untracked();
            for (category, value) in [("model", model), ("thought_level", effort)] {
                if !value.is_empty()
                    && let Some(s) = settings.iter().find(|s| s.category == category)
                    && !selected.contains_key(&s.id)
                    && s.choices.iter().any(|c| c.value == value)
                {
                    selected.insert(s.id.clone(), value.into());
                    change.run(selected);
                    break;
                }
            }
        });
    }
    let pick = move |id: String, value: serde_json::Value| {
        let mut o = options.get_untracked();
        o.insert(id, value);
        change.run(o);
    };
    let one = move |s: Setting| {
        let value = options
            .with(|o| o.get(&s.id).cloned())
            .unwrap_or(s.value.clone());
        let name = match s.category.as_str() {
            "model" => t("Model", "Model").to_string(),
            "thought_level" => t("Denkniveau", "Effort").to_string(),
            "mode" => t("Modus", "Mode").to_string(),
            _ if s.name.eq_ignore_ascii_case("workflow mode") => {
                t("Werkwijze", "Workflow mode").to_string()
            }
            _ => s.name.clone(),
        };
        let id = s.id.clone();
        if s.choices.is_empty() {
            let on = value.as_bool().unwrap_or(false);
            return view! {
                <label class="switch">
                    <span>{name}<small>{s.description}</small></span>
                    <input type="checkbox" role="switch" prop:checked=on on:change=move |e| pick(id.clone(), event_target_checked(&e).into()) />
                </label>
            }
            .into_any();
        }
        let now = value.as_str().unwrap_or("").to_string();
        let mut groups: Vec<(String, Vec<SettingChoice>)> = Vec::new();
        for c in s.choices {
            match groups.last_mut() {
                Some((g, l)) if *g == c.group => l.push(c),
                _ => groups.push((c.group.clone(), vec![c])),
            }
        }
        let known = groups.iter().any(|(_, l)| l.iter().any(|c| c.value == now));
        let option = {
            let now = now.clone();
            move |c: SettingChoice| view! { <option value=c.value.clone() selected=c.value == now title=c.description>{c.name}</option> }
        };
        view! {
            <label class="field">
                <span>{name}</span>
                <select on:change=move |e| pick(id.clone(), event_target_value(&e).into())>
                    {(!known).then(|| view! { <option value=now.clone() selected=true>{now.clone()}</option> })}
                    {groups
                        .into_iter()
                        .map(|(g, l)| {
                            let l = l.into_iter().map(option.clone()).collect_view();
                            if g.is_empty() { l.into_any() } else { view! { <optgroup label=g>{l}</optgroup> }.into_any() }
                        })
                        .collect_view()}
                </select>
            </label>
        }
        .into_any()
    };
    view! {
        <div class="settings" aria-busy=move || busy.get().to_string()>
            {move || list.get().into_iter().map(one).collect_view()}
            <p class="hint" class:bad=move || !busy.get() && !problem.with(String::is_empty)>
                {move || match (busy.get(), problem.get()) {
                    (true, _) => t("Keuzes ophalen...", "Getting the choices...").to_string(),
                    (_, p) if p.is_empty() => String::new(),
                    (_, p) if p.starts_with('#') => {
                        let (means, detail) = words::notice(&p);
                        format!("{means} {detail}")
                    }
                    (_, p) => p,
                }}
            </p>
        </div>
    }
}
