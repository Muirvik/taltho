//! A conversation, and the box to write in.

use leptos::ev::KeyboardEvent;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use smidvi_shared::*;
use wasm_bindgen::prelude::*;

use crate::face::{Face, Faces, color, ink_on};
use crate::message::{LetterView, MessageView};
use crate::parts::{Go, Icon, Settings, Sure};
use crate::state::{Letter, Place, Row, smidvi};
use crate::words::{self, t};

pub fn new_id() -> String {
    (0..4)
        .map(|_| format!("{:08x}", (js_sys::Math::random() * 4_294_967_296.0) as u32))
        .collect()
}

#[component]
pub fn ChatPage(id: String) -> impl IntoView {
    let w = smidvi();
    let key = StoredValue::new(id.clone());
    let chat = Memo::new(move |_| w.chat(&key.get_value()).unwrap_or_default());
    w.open.set(id);
    w.rows.set(vec![]);
    w.loaded.set(false);
    w.more.set(false);
    // At the start `begin` does it.
    if w.ready.get_untracked() {
        spawn_local(w.load());
    }
    on_cleanup(move || {
        w.open.set(String::new());
        w.rows.set(vec![]);
    });

    let members = Signal::derive(move || chat.with(|c| c.members.clone()));
    let busy = Memo::new(move |_| {
        w.working.with(|l| {
            l.iter()
                .filter(|(c, _)| *c == key.get_value())
                .map(|(_, a)| a.clone())
                .collect::<Vec<_>>()
        })
    });
    let waiting = Memo::new(move |_| {
        w.waiting.with(|l| {
            l.iter()
                .filter(|(c, _)| *c == key.get_value())
                .map(|(_, a)| a.clone())
                .collect::<Vec<_>>()
        })
    });
    let below = move || {
        chat.with(|c| match c.kind {
            ChatKind::Room => c
                .members
                .iter()
                .filter_map(|m| w.agent(m))
                .map(|a| a.name)
                .collect::<Vec<_>>()
                .join(", "),
            ChatKind::Thread => c
                .members
                .first()
                .and_then(|m| w.agent(m))
                .map(|a| a.name)
                .unwrap_or_default(),
            ChatKind::Direct => c
                .members
                .first()
                .and_then(|m| w.agent(m))
                .map(|a| a.role)
                .unwrap_or_default(),
        })
    };
    // Your own bubbles wear the colour of the agent. A room has no single one.
    let tone = move || {
        let one = chat.with(|c| {
            (c.kind != ChatKind::Room)
                .then(|| c.members.first().cloned())
                .flatten()
        });
        one.and_then(|m| w.agent(&m))
            .map(|a| {
                let c = color(&a);
                format!("--tone:{c};--tone-ink:{}", ink_on(&c))
            })
            .unwrap_or_default()
    };
    let making = RwSignal::new(false);
    let thread = move |_| {
        let c = chat.get_untracked();
        w.once(making, async move {
            let new = Chat {
                kind: ChatKind::Thread,
                members: c.members,
                parent: Some(c.id),
                options: c.options,
                ..Default::default()
            };
            if let Some(Answer::Chat(c)) = w.ask(Ask::SaveChat(new)).await {
                w.go(Place::Chat(c.id));
            }
        });
    };
    let tools = move || {
        let c = chat.get();
        match c.kind {
            ChatKind::Direct => view! {
                <button type="button" class="tool" on:click=thread title=t("Nieuwe thread", "New thread") aria-label=t("Nieuwe thread", "New thread")><Icon name="thread" /></button>
                <Go to=Place::Agent(c.members.first().cloned().unwrap_or_default()) class="tool" label=t("Agent aanpassen", "Edit agent")><Icon name="edit" /></Go>
            }
            .into_any(),
            ChatKind::Room => view! { <Go to=Place::Room(c.id) class="tool" label=t("Kanaal aanpassen", "Edit channel")><Icon name="edit" /></Go> }.into_any(),
            ChatKind::Thread => {
                let label = if c.archived { t("Terugzetten", "Bring back") } else { t("Archiveren", "Archive") };
                let archive = move |_| {
                    let mut c = chat.get_untracked();
                    c.archived = !c.archived;
                    if c.archived {
                        w.go(Place::Home);
                    }
                    w.tell(Ask::SaveChat(c));
                };
                view! {
                    <button type="button" class="tool" on:click=archive title=label aria-label=label><Icon name="box" /></button>
                    <Sure label=t("Verwijder", "Delete") ask=t("Zeker weten?", "Are you sure?") yes=move || w.tell(Ask::DeleteChat { id: key.get_value() }) />
                }
                .into_any()
            }
        }
    };
    // Built again only when it turns into another kind of chat, or its state changes.
    let shape = Memo::new(move |_| chat.with(|c| (c.kind, c.archived, c.members.first().cloned())));
    let back = move || {
        chat.with(|c| c.parent.clone())
            .filter(|p| w.chat(p).is_some())
            .map(Place::Chat)
            .unwrap_or(Place::Home)
    };
    let answers = move |room: Signal<Vec<String>>| view! { <Composer chat busy members=room /> };
    view! {
        <section class="page chat" class:room=move || chat.with(|c| c.kind == ChatKind::Room) style=tone>
            <header class="top">
                <Go to=Signal::derive(back) class="tool back" label=t("Terug", "Back")><Icon name="back" /></Go>
                <div class="tab">
                    <Faces members busy=Signal::derive(move || !busy.with(Vec::is_empty)) />
                    <div class="title"><h1>{move || chat.with(|c| if c.kind == ChatKind::Thread && c.title.is_empty() { t("Nieuwe thread", "New thread").into() } else { w.title(c) })}</h1><p title=below>{below}</p></div>
                </div>
                <Show when=move || !w.member() && chat.with(|c| c.kind != ChatKind::Room)><Model chat /></Show>
                {move || { shape.track(); (!w.member()).then(|| untrack(tools)) }}
                <Show when=move || w.push.with(|p| p.subscribed)><MuteButton chat=key.get_value() /></Show>
            </header>
            <Talk chat busy waiting />
            {(!w.viewer()).then(|| view! { <Questions chat=key.get_value() /> })}
            {if w.viewer() { view! { <p class="hint member-view">{t("Alleen lezen", "Read only")}</p> }.into_any() } else { answers(members).into_any() }}
        </section>
    }
}

#[component]
fn MuteButton(chat: String) -> impl IntoView {
    let w = smidvi();
    let id = StoredValue::new(chat);
    let muted = Signal::derive(move || w.push.with(|p| p.muted.contains(&id.get_value())));
    let label = move || {
        if muted.get() {
            t(
                "Meldingen voor dit gesprek weer aan",
                "Turn notifications for this chat back on",
            )
        } else {
            t(
                "Meldingen voor dit gesprek dempen",
                "Mute notifications for this chat",
            )
        }
    };
    let click = move |_| {
        let muted_now = w.push.with_untracked(|p| p.muted.contains(&id.get_value()));
        let chat = id.get_value();
        spawn_local(async move {
            if let Some(Answer::PushState(p)) = w
                .ask(Ask::MuteChat {
                    chat,
                    muted: !muted_now,
                })
                .await
            {
                w.push.try_set(p);
            }
        });
    };
    view! {
        <button type="button" class="tool" aria-pressed=move || muted.get().to_string() title=label aria-label=label on:click=click>
            {move || if muted.get() { view! { <Icon name="bell-off" /> }.into_any() } else { view! { <Icon name="bell" /> }.into_any() }}
        </button>
    }
}

/// How many pages a search result may be away.
const PAGES_BACK: usize = 60;

#[component]
fn Talk(chat: Memo<Chat>, busy: Memo<Vec<String>>, waiting: Memo<Vec<String>>) -> impl IntoView {
    let w = smidvi();
    let (frame, inside) = (NodeRef::<html::Div>::new(), NodeRef::<html::Div>::new());
    // Whether the reader is at the end, and wants to stay there.
    let end = RwSignal::new(true);
    let fetching = StoredValue::new(false);
    let to_end = move || {
        if let Some(f) = frame.get_untracked() {
            f.set_scroll_top(f.scroll_height());
        }
    };
    let near = move || {
        frame
            .get_untracked()
            .is_none_or(|f| f.scroll_height() - f.scroll_top() - f.client_height() < 80)
    };
    // Someone who opens the steps wants to read them, not to be taken to the end.
    let opens = move |e: leptos::ev::MouseEvent| {
        if let Some(t) = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            && t.closest("summary").is_ok_and(|s| s.is_some())
        {
            end.set(false);
        }
    };
    let watcher = StoredValue::new_local(None::<(web_sys::ResizeObserver, Closure<dyn FnMut()>)>);
    Effect::new(move || {
        let (Some(f), Some(i)) = (frame.get(), inside.get()) else {
            return;
        };
        let grew = Closure::<dyn FnMut()>::new(move || match end.try_get_untracked() {
            Some(true) => to_end(),
            Some(false) if near() => end.set(true),
            _ => {}
        });
        if let Ok(o) = web_sys::ResizeObserver::new(grew.as_ref().unchecked_ref()) {
            o.observe(&f);
            o.observe(&i);
            watcher.set_value(Some((o, grew)));
        }
    });
    on_cleanup(move || {
        watcher.try_update_value(|w| {
            if let Some((o, _)) = w {
                o.disconnect();
            }
        });
    });
    let last_height = StoredValue::new((0, 0));
    let scrolled = move |_| {
        let Some(f) = frame.get_untracked() else {
            return;
        };
        let size = (f.scroll_height(), f.client_height());
        let near = near();
        // A jump because something grew is not someone who scrolls away.
        if near || size == last_height.get_value() {
            end.maybe_update(|e| std::mem::replace(e, near) != near);
        }
        last_height.set_value(size);
        if f.scroll_top() < 600
            && w.more.get_untracked()
            && w.loaded.get_untracked()
            && !fetching.get_value()
        {
            fetching.set_value(true);
            spawn_local(async move {
                w.earlier(move || {
                    let from_end = f.scroll_height() - f.scroll_top();
                    let f = f.clone();
                    move || f.set_scroll_top(f.scroll_height() - from_end)
                })
                .await;
                let _ = fetching.try_set_value(false);
            });
        }
    };
    // A search leads to one message. Older pages come in until it is there.
    Effect::new(move || {
        let goal = w.goal.get();
        if goal.is_empty() || !w.loaded.get() {
            return;
        }
        w.goal.set(String::new());
        end.set(false);
        fetching.set_value(true);
        spawn_local(async move {
            let there = || w.rows.with_untracked(|l| l.iter().any(|r| r.id == goal));
            for _ in 0..PAGES_BACK {
                if there() || !w.more.get_untracked() {
                    break;
                }
                w.earlier(|| || ()).await;
            }
            let _ = fetching.try_set_value(false);
            leptos::task::tick().await;
            let Some(e) = document().get_element_by_id(&format!("m-{goal}")) else {
                w.say(t(
                    "Dit bericht staat te ver terug.",
                    "This message is too far back.",
                ));
                return;
            };
            end.try_set(false);
            e.scroll_into_view();
            let _ = e.class_list().add_1("found");
            gloo_timers::future::TimeoutFuture::new(2500).await;
            let _ = e.class_list().remove_1("found");
        });
    });
    // Sending something always brings you back to the end.
    Effect::new(move |before: Option<usize>| {
        let now = w.letters.with(Vec::len);
        if before.is_some_and(|b| now > b) {
            end.set(true);
            to_end();
        }
        now
    });

    let list = Memo::new_with_compare(
        move |_| {
            let mut before: Option<(Author, Time)> = None;
            w.rows.with(|rows| {
                rows.iter()
                    .map(|r| {
                        let (author, at) = r.head.with_untracked(|h| (h.author.clone(), h.at));
                        let day = before
                            .as_ref()
                            .is_none_or(|(_, b)| !words::same_day(*b, at));
                        let joined = !day
                            && before
                                .as_ref()
                                .is_some_and(|(a, b)| *a == author && at - b < 300_000);
                        before = Some((author, at));
                        Item {
                            row: r.clone(),
                            day,
                            joined,
                        }
                    })
                    .collect::<Vec<_>>()
            })
        },
        |_, _| true,
    );
    let letters = move || {
        w.letters.with(|l| {
            l.iter()
                .filter(|l| l.chat == chat.with(|c| c.id.clone()))
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    // At work, but not a word on the screen yet (skip agents already shown as waiting).
    let quiet = move || {
        let rows = w.rows.get();
        let queued = waiting.get();
        busy.get()
            .into_iter()
            .filter(|a| {
                !queued.contains(a)
                    && !rows.iter().rev().take(20).any(|r| {
                        r.head.with(|h| {
                            h.state == MessageState::Working && h.author == Author::Agent(a.clone())
                        })
                    })
            })
            .filter_map(|a| w.agent(&a))
            .collect::<Vec<_>>()
    };
    let waiting_agents = move || {
        waiting
            .get()
            .into_iter()
            .filter_map(|a| w.agent(&a))
            .collect::<Vec<_>>()
    };
    let empty = move || {
        w.loaded.get()
            && w.rows.with(Vec::is_empty)
            && letters().is_empty()
            && busy.with(Vec::is_empty)
            && waiting.with(Vec::is_empty)
    };
    view! {
        <div class="talk" node_ref=frame on:scroll=scrolled tabindex="-1">
            <div class="column" node_ref=inside role="log" on:click=opens aria-label=t("Berichten", "Messages")>
                <For each=move || list.get() key=|i| (i.row.id.clone(), i.day, i.joined) let:i>
                    {i.day.then(|| view! { <h2 class="day">{words::day_name(i.row.head.with_untracked(|h| h.at))}</h2> })}
                    <MessageView row=i.row joined=i.joined />
                </For>
                <For each=letters key=|l| l.id.clone() let:letter><LetterView letter /></For>
                <For each=quiet key=|a| a.id.clone() let:a>
                    <article class="theirs"><Face agent=a.clone() busy=true /><b class="who">{a.name}</b><div class="body"><p class="thinks">{t("Denkt na", "Thinking")}</p></div></article>
                </For>
                <For each=waiting_agents key=|a| a.id.clone() let:a>
                    <WaitingRow chat agent=a />
                </For>
                <Show when=empty>
                    <div class="empty">
                        <Faces members=Signal::derive(move || chat.with(|c| c.members.clone())) />
                        <p>{move || chat.with(|c| match c.kind {
                            ChatKind::Room => t("Zet @ en een naam in je bericht om iemand aan te spreken. Zonder naam antwoordt de eerste agent.", "Put @ and a name in your message to call someone. Without a name the first agent answers."),
                            ChatKind::Thread => t("Dit is een losse thread voor één onderwerp, apart van je hoofdgesprek. Klaar? Archiveer de thread rechtsboven.", "This is a separate thread for one topic, apart from your main chat. Done? Archive the thread at the top right."),
                            ChatKind::Direct => t("Stel een vraag of geef een opdracht.", "Ask a question or give it something to do."),
                        })}</p>
                    </div>
                </Show>
            </div>
        </div>
        <div class="to-end"><button type="button" class:hidden=end tabindex=move || if end.get() { "-1" } else { "0" } on:click=move |_| { end.set(true); to_end() } aria-label=t("Naar het einde", "To the end")><Icon name="to-end" /></button></div>
    }
}

#[derive(Clone)]
struct Item {
    row: Row,
    day: bool,
    joined: bool,
}

#[component]
fn WaitingRow(chat: Memo<Chat>, agent: Agent) -> impl IntoView {
    let w = smidvi();
    let from = StoredValue::new(agent.id.clone());
    let name = agent.name.clone();
    let picker = RwSignal::new(false);
    let sending = RwSignal::new(false);

    let others = move || {
        let current = chat.get();
        let skip = from.get_value();
        let member = w.member();
        let mut list: Vec<Agent> = w
            .agents
            .get()
            .into_iter()
            .filter(|a| a.id != skip)
            .filter(|a| {
                !member || current.kind != ChatKind::Room || current.members.contains(&a.id)
            })
            .collect();
        // In a room, show existing room members first so the handoff stays natural.
        if current.kind == ChatKind::Room {
            list.sort_by_key(|a| !current.members.contains(&a.id));
        }
        list
    };

    let pick = move |to: String| {
        if sending.get_untracked() {
            return;
        }
        let chat_id = chat.with_untracked(|c| c.id.clone());
        let from_id = from.get_value();
        picker.set(false);
        w.once(sending, async move {
            if let Some(Answer::Chat(target)) = w
                .ask(Ask::Reassign {
                    chat: chat_id.clone(),
                    from: from_id,
                    to,
                })
                .await
                && target.id != chat_id
            {
                w.go(Place::Chat(target.id));
            }
        });
    };

    view! {
        <div class="waiting-row" role="status" aria-live="polite">
            <span class="waiting-note">
                <Icon name="hourglass" />
                <span>
                    {format!(
                        "{} {} {}",
                        t("Wachten:", "Waiting:"),
                        name,
                        t(
                            "maakt eerst een andere taak af",
                            "is finishing another task first"
                        )
                    )}
                </span>
            </span>
            <Show when=move || !w.viewer() && !others().is_empty()>
                <div class="waiting-switch">
                    <button
                        type="button"
                        class="waiting-ask"
                        aria-expanded=move || picker.get().to_string()
                        disabled=sending
                        on:click=move |_| picker.update(|open| *open = !*open)
                    >
                        {t("Iemand anders vragen", "Ask someone else")}
                    </button>
                    <Show when=move || picker.get()>
                        <div class="waiting-menu" role="menu" aria-label=t("Kies een andere agent", "Choose another agent")>
                            <For each=others key=|a| a.id.clone() let:other>
                                {
                                    let target_id = other.id.clone();
                                    let busy_now = move || {
                                        let id = target_id.clone();
                                        w.working.with(|l| l.iter().any(|(_, a)| *a == id))
                                    };
                                    let to_id = other.id.clone();
                                    view! {
                                        <button
                                            type="button"
                                            class="waiting-choice"
                                            role="menuitem"
                                            on:click=move |_| pick(to_id.clone())
                                        >
                                            <Face agent=other.clone() busy=false />
                                            <span class="waiting-choice-name">{other.name.clone()}</span>
                                            <Show when=busy_now>
                                                <span class="waiting-busy-tag">{t("Bezig", "Busy")}</span>
                                            </Show>
                                        </button>
                                    }
                                }
                            </For>
                        </div>
                    </Show>
                </div>
            </Show>
        </div>
    }
}

/// Shows a permission as a readable path or command; the rest of JSON stays folded away.
pub fn readable_permission(detail: &str) -> (String, Option<String>) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(detail) else {
        return (detail.to_string(), None);
    };
    let Some(object) = value.as_object() else {
        return (detail.to_string(), None);
    };
    let keys = [
        "command",
        "cmd",
        "script",
        "path",
        "file_path",
        "filePath",
        "target_file",
        "target",
        "url",
        "query",
        "pattern",
    ];
    let main = keys.iter().find_map(|k| match object.get(*k) {
        Some(serde_json::Value::String(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    });
    match main {
        Some(text) => {
            let rest = serde_json::to_string_pretty(&value).unwrap_or_else(|_| detail.to_string());
            (text, Some(rest))
        }
        None => (detail.to_string(), None),
    }
}

#[component]
fn Questions(chat: String) -> impl IntoView {
    let w = smidvi();
    let list = move || {
        w.questions.with(|l| {
            l.iter()
                .filter(|q| q.chat == chat)
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    let one = move |q: Question| {
        let who = w.agent(&q.agent).map(|a| a.name).unwrap_or_default();
        let choices = q.choices.into_iter().map(|c| {
            let name = match c.kind.as_str() {
                "allow_once" => t("Toestaan", "Allow").to_string(),
                "reject_once" => t("Weigeren", "Refuse").to_string(),
                _ => c.name.clone(),
            };
            let id = q.id.clone();
            let primary = c.kind == "allow_once" || (q.kind == QuestionKind::Choice && c.kind.is_empty());
            view! {
                <button type="button" class=if primary { "main" } else { "" } title=c.name
                    on:click=move |_| w.tell(Ask::Decide { question: id.clone(), choice: Some(c.id.clone()), lang: words::language().into() })>{name}</button>
            }
        });
        let lead = if q.kind == QuestionKind::Confirm {
            t("vraagt toestemming:", "asks permission:")
        } else {
            t("vraagt:", "asks:")
        };
        let title = if q.title == "Run this command with sudo?" {
            t(
                "Deze opdracht met sudo uitvoeren?",
                "Run this command with sudo?",
            )
            .to_string()
        } else {
            q.title.clone()
        };
        let (main_detail, rest_detail) = if !q.detail.is_empty() && q.detail != q.title {
            readable_permission(&q.detail)
        } else {
            (String::new(), None)
        };
        view! {
            <div class="question" class:confirm=q.kind == QuestionKind::Confirm role="group" aria-label=t("Vraag", "Question")>
                <p><b>{who}</b>" "{lead}" "{title}</p>
                {(!main_detail.is_empty()).then(|| view! { <pre>{main_detail}</pre> })}
                {rest_detail.map(|rest| view! {
                    <details class="permission-extra">
                        <summary>{t("Overige gegevens", "More details")}</summary>
                        <pre>{rest}</pre>
                    </details>
                })}
                <div class="row">{choices.collect_view()}</div>
            </div>
        }
    };
    view! { <div class="questions"><For each=list key=|q| q.id.clone() let:q>{one(q)}</For></div> }
}

#[derive(Clone)]
struct Upload {
    key: u32,
    name: String,
    done: Option<File>,
}

#[component]
fn Composer(
    chat: Memo<Chat>,
    busy: Memo<Vec<String>>,
    members: Signal<Vec<String>>,
) -> impl IntoView {
    let w = smidvi();
    let id = chat.with_untracked(|c| c.id.clone());
    let id = if id.is_empty() {
        w.open.get_untracked()
    } else {
        id
    };
    let draft = StoredValue::new(format!("draft:{id}"));
    let id = StoredValue::new(id);
    // Do not persist a member's unsent text on a shared device.
    let text = RwSignal::new(if w.member() {
        String::new()
    } else {
        window()
            .session_storage()
            .ok()
            .flatten()
            .and_then(|store| store.get_item(&draft.get_value()).ok().flatten())
            .or_else(|| words::kept(&draft.get_value()))
            .unwrap_or_default()
    });
    let files = RwSignal::new(Vec::<Upload>::new());
    let next = StoredValue::new(0);
    let area = NodeRef::<html::Textarea>::new();
    let picker = NodeRef::<html::Input>::new();
    let over = RwSignal::new(false);
    let touch = window()
        .match_media("(pointer: coarse)")
        .ok()
        .flatten()
        .is_some_and(|m| m.matches());
    let room = Memo::new(move |_| chat.with(|c| c.kind == ChatKind::Room));

    // The box is as high as its text, up to a limit in the style sheet.
    Effect::new(move || {
        text.track();
        if let Some(a) = area.get() {
            let style = web_sys::HtmlElement::style(&a);
            let _ = style.set_property("height", "auto");
            let _ = style.set_property("height", &format!("{}px", a.scroll_height()));
        }
    });
    Effect::new(move || {
        if let Some(a) = area.get().filter(|_| !touch) {
            let _ = a.focus();
        }
    });

    let files_off = Memo::new(move |_| {
        chat.with(|c| {
            w.agents.with(|agents| {
                agents.iter().any(|a| {
                    c.members.contains(&a.id) && a.limits.as_ref().is_some_and(|l| l.no_files)
                })
            })
        })
    });
    let blocked = t(
        "Bijlagen staan uit voor deze chat.",
        "Attachments are disabled for this chat.",
    );
    let file_label = move || {
        if files_off.get() {
            blocked
        } else {
            t("Bestand toevoegen", "Add a file")
        }
    };
    let add = move |list: Option<web_sys::FileList>| {
        if files_off.get_untracked() {
            w.say(blocked.to_string());
            return;
        }
        if w.viewer() {
            return;
        }
        let Some(list) = list else { return };
        for file in (0..list.length()).filter_map(|i| list.get(i)) {
            let most = w.about.with_untracked(|a| a.max_upload_mb);
            // Some servers omit the member's limit (zero). Uploads still have
            // the same per-chat access and size checks on the server.
            if !(w.member() && most == 0) && file.size() > most as f64 * 1_048_576.0 {
                w.say(format!(
                    "{}: {} {most} MB",
                    file.name(),
                    t("te groot, het maximum is", "too large, the limit is")
                ));
                continue;
            }
            let key = next.get_value();
            next.set_value(key + 1);
            files.update(|f| {
                f.push(Upload {
                    key,
                    name: file.name(),
                    done: None,
                })
            });
            let member_chat = w.member().then(|| id.get_value());
            spawn_local(async move {
                let done = crate::line::upload(file, member_chat).await;
                if let Err(why) = &done {
                    w.say(words::fault(why));
                }
                files.try_update(|f| match done {
                    Ok(done) => f
                        .iter_mut()
                        .filter(|u| u.key == key)
                        .for_each(|u| u.done = Some(done.clone())),
                    Err(_) => f.retain(|u| u.key != key),
                });
            });
        }
    };

    // Only while nothing else is going on: a guess never gets in the way of writing.
    let guess = Memo::new(move |_| {
        if busy.with(Vec::is_empty) && text.with(String::is_empty) && !w.viewer() {
            chat.with(|c| c.suggestion.clone())
        } else {
            String::new()
        }
    });
    let ready = move || {
        files.with(|f| f.is_empty() || (!files_off.get() && f.iter().all(|f| f.done.is_some())))
            && (!text.with(|t| t.trim().is_empty()) || !files.with(Vec::is_empty))
    };
    let send = move || {
        if !untrack(ready) {
            return;
        }
        let list = files
            .get_untracked()
            .into_iter()
            .filter_map(|u| u.done)
            .collect();
        w.post(Letter {
            id: new_id(),
            chat: id.get_value(),
            text: text.get_untracked().trim().to_string(),
            files: list,
        });
        text.set(String::new());
        files.set(vec![]);
        if !w.member() {
            words::keep(&draft.get_value(), "");
            if let Ok(Some(store)) = window().session_storage() {
                let _ = store.remove_item(&draft.get_value());
            }
        }
        if let Some(a) = area.get_untracked() {
            let _ = a.focus();
        }
    };

    // Names after an @
    let caret = RwSignal::new(0usize);
    let chosen = RwSignal::new(0usize);
    let shut = RwSignal::new(false);
    let word = Memo::new(move |_| {
        if !room.get() || shut.get() {
            return None;
        }
        text.with(|t| {
            let before: Vec<u16> = t.encode_utf16().take(caret.get()).collect();
            let before = String::from_utf16_lossy(&before);
            let at = before.rfind('@')?;
            let free = before[..at]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric());
            let part = handle(&before[at + 1..]);
            (free && part.chars().count() == before[at + 1..].chars().count()).then_some((at, part))
        })
    });
    let names = Memo::new(move |_| {
        let Some((_, part)) = word.get() else {
            return vec![];
        };
        let mut l: Vec<Agent> = members
            .get()
            .iter()
            .filter_map(|m| w.agent(m))
            .filter(|a| a.handle().starts_with(&part))
            .collect();
        l.truncate(8);
        l
    });
    let call = move |a: &Agent| {
        let Some((at, _)) = word.get_untracked() else {
            return;
        };
        let old = text.get_untracked();
        let units: Vec<u16> = old.encode_utf16().skip(caret.get_untracked()).collect();
        let start = format!("{}@{} ", &old[..at], a.handle());
        let place = start.encode_utf16().count();
        text.set(start + String::from_utf16_lossy(&units).trim_start());
        caret.set(place);
        if let Some(area) = area.get_untracked() {
            area.set_value(&text.get_untracked());
            let _ = area.set_selection_range(place as u32, place as u32);
            let _ = area.focus();
        }
    };
    let look = move || {
        if let Some(a) = area.get_untracked() {
            caret.set(a.selection_start().ok().flatten().unwrap_or(0) as usize);
        }
    };
    let key = move |e: KeyboardEvent| {
        if e.is_composing() {
            return;
        }
        let list = names.get_untracked();
        if !list.is_empty() {
            let n = chosen.get_untracked().min(list.len() - 1);
            match e.key().as_str() {
                "ArrowDown" => chosen.set((n + 1) % list.len()),
                "ArrowUp" => chosen.set((n + list.len() - 1) % list.len()),
                "Enter" | "Tab" => call(&list[n]),
                "Escape" => shut.set(true),
                _ => return,
            }
            return e.prevent_default();
        }
        let send_key = match words::kept("chat.send").as_deref() {
            Some("ctrl") => e.ctrl_key() || e.meta_key(),
            Some("enter") => true,
            _ => !touch,
        };
        if e.key() == "Enter" && !e.shift_key() && send_key {
            e.prevent_default();
            send();
        }
    };
    let hint = move || {
        chat.with(|c| match c.kind {
            ChatKind::Room => format!("{} {}", t("Bericht in", "Message in"), c.title),
            _ => t("Bericht aan {0}", "Message {0}").replace(
                "{0}",
                &c.members
                    .first()
                    .and_then(|m| w.agent(m))
                    .map(|a| a.name)
                    .unwrap_or_default(),
            ),
        })
    };
    view! {
        <form class="composer" class:over=over data-chat=move || id.get_value() data-direct=move || if chat.with(|c| c.kind == ChatKind::Direct) { "true" } else { "false" } data-agent=move || chat.with(|c| c.members.first().cloned().unwrap_or_default())
            on:submit=move |e| { e.prevent_default(); send() }
            on:dragover=move |e| { e.prevent_default(); if !files_off.get_untracked() { over.set(true); } }
            on:dragleave=move |_| over.set(false)
            on:drop=move |e| { e.prevent_default(); over.set(false); add(e.data_transfer().and_then(|d| d.files())) }
        >
            <Show when=move || !names.with(Vec::is_empty)>
                <ul class="names" role="listbox" id="names">
                    {move || names.get().into_iter().enumerate().map(|(i, a)| {
                        let b = a.clone();
                        view! {
                            <li role="option" id=format!("name-{i}") aria-selected=move || (chosen.get().min(names.with(Vec::len).max(1) - 1) == i).to_string()
                                on:mousedown=move |e| { e.prevent_default(); call(&b) }>
                                <Face agent=a.clone() /><span>{a.name}</span><small>{a.role}</small>
                            </li>
                        }
                    }).collect_view()}
                </ul>
            </Show>
            <Show when=move || !guess.with(String::is_empty)>
                <button type="button" class="guess" on:click=move |_| { text.set(guess.get_untracked()); if let Some(a) = area.get_untracked() { let _ = a.focus(); } }>
                    <small>{t("Voorstel", "Suggestion")}</small><span>{guess}</span>
                </button>
            </Show>
            <Show when=move || !files.with(Vec::is_empty)>
                <div class="files">
                    <For each=move || files.get() key=|f| (f.key, f.done.is_some()) let:f>
                        <span class="file" class:loading=f.done.is_none()>
                            <Icon name="file" /><span>{f.name}</span>
                            <button type="button" on:click=move |_| files.update(|l| l.retain(|u| u.key != f.key)) aria-label=t("Verwijder bestand", "Remove file")><Icon name="close" /></button>
                        </span>
                    </For>
                </div>
            </Show>
            <Show when=move || files_off.get()><small class="hint files-off" role="status">{blocked}</small></Show>
                <button type="button" class="tool" disabled=move || files_off.get() on:click=move |_| if let Some(p) = picker.get_untracked() { p.click() } aria-label=file_label title=file_label><Icon name="plus" /></button>
                <input node_ref=picker type="file" disabled=move || files_off.get() multiple hidden on:change=move |_| if let Some(p) = picker.get_untracked() { add(p.files()); p.set_value(""); } />
            <textarea node_ref=area rows="1" placeholder=hint aria-label=hint enterkeyhint=if touch { "enter" } else { "send" }
                aria-controls="names" aria-activedescendant=move || (!names.with(Vec::is_empty)).then(|| format!("name-{}", chosen.get()))
                prop:value=text
                on:input=move |e| {
                    text.set(event_target_value(&e));
                    if !w.member() && let Ok(Some(store)) = window().session_storage() {
                        let _ = store.set_item(&draft.get_value(), &text.get_untracked());
                    }
                    chosen.set(0);
                    shut.set(false);
                    look();
                }
                on:click=move |_| look()
                on:keyup=move |_| look()
                on:keydown=key
                on:blur=move |_| shut.set(true)
                on:paste=move |e| {
                    let list = e.clipboard_data().and_then(|d| d.files()).filter(|l| l.length() > 0);
                    if list.is_some() {
                        e.prevent_default();
                        add(list);
                    }
                }
            ></textarea>
                <smidvi-media></smidvi-media>
                <Show when=move || !busy.with(Vec::is_empty)>
                    <button type="button" class="round" on:click=move |_| w.tell(Ask::Stop { chat: id.get_value() }) data-stop="" aria-label=t("Stop","Stop") title=t("Stop","Stop")><Icon name="stop" /></button>
                </Show>
                <button type="submit" class="round main" disabled=move || !ready() aria-label=t("Versturen", "Send") title=t("Versturen", "Send")><Icon name="send" /></button>
        </form>
    }
}

pub fn model_button_label(brain_name: &str, parts: &[String]) -> String {
    if !parts.is_empty() {
        parts.join(", ")
    } else if !brain_name.is_empty() {
        brain_name.to_string()
    } else {
        t("Kies een AI", "Choose an AI").to_string()
    }
}

/// Which model answers in this chat. It opens a small sheet with all choices.
#[component]
fn Model(chat: Memo<Chat>) -> impl IntoView {
    let w = smidvi();
    let open = RwSignal::new(false);
    let agent = Memo::new(move |_| {
        chat.with(|c| c.members.first().cloned())
            .and_then(|m| w.agent(&m))
            .unwrap_or_default()
    });
    let brain = Memo::new(move |_| agent.with(|a| a.brain.clone()));
    let account = Memo::new(move |_| agent.with(|a| a.account.clone()));
    let has_brain = Memo::new(move |_| {
        w.brains
            .with(|l| brain.with(|id| crate::pages::known_brain(l, id)))
    });
    let options = Memo::new(move |_| {
        let mut o = agent.with(|a| a.options.clone());
        o.extend(chat.with(|c| c.options.clone()));
        o
    });
    let label = move || {
        let id = brain.get();
        let b = w
            .brains
            .with(|l| l.iter().find(|b| b.id == id).cloned())
            .unwrap_or_default();
        let picked = |category: &str| {
            if let Some(s) = b.settings.iter().find(|s| s.category == category) {
                let v = options
                    .with(|o| o.get(&s.id).cloned())
                    .unwrap_or(s.value.clone());
                let v = v.as_str()?;
                return Some(
                    s.choices
                        .iter()
                        .find(|c| c.value == v)
                        .map(|c| c.name.clone())
                        .unwrap_or(v.to_string()),
                );
            }
            if category == "model" {
                return options
                    .with(|o| o.get("model").and_then(|v| v.as_str()).map(str::to_string))
                    .filter(|m| !m.is_empty());
            }
            None
        };
        let parts: Vec<String> = [picked("model"), picked("thought_level")]
            .into_iter()
            .flatten()
            .collect();
        model_button_label(&b.name, &parts)
    };
    let save = move |o: Options| {
        let mut c = chat.get_untracked();
        c.options = o;
        w.tell(Ask::SaveChat(c));
    };
    let own = move || chat.with(|c| !c.options.is_empty());
    let button = NodeRef::<html::Button>::new();
    // It also closes when the cursor is still in the message below it.
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && open.get_untracked() {
            open.set(false);
            if let Some(b) = button.get_untracked() {
                let _ = b.focus();
            }
        }
    });
    on_cleanup(move || keys.remove());
    view! {
        <div class="model">
            <button node_ref=button type="button" class="quiet" title=label aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|o| *o = !*o)><Icon name="tune" /><span>{label}</span><Icon name="down" /></button>
            <Show when=move || open.get()>
                <div class="veil" on:click=move |_| open.set(false)></div>
                <div class="pop">
                    <h3>{t("Voor dit gesprek", "For this conversation")}</h3>
                    <Show
                        when=move || has_brain.get()
                        fallback=move || {
                            let agent_id = agent.with(|a| a.id.clone());
                            view! {
                                <p class="hint bad">{t(
                                    "Deze agent heeft nog geen AI gekozen. Open Agent aanpassen om een AI te kiezen.",
                                    "This agent has no AI chosen yet. Open Edit agent to choose an AI."
                                )}</p>
                                {(!agent_id.is_empty()).then(|| view! {
                                    <Go to=Place::Agent(agent_id) class="button main">{t("Agent aanpassen", "Edit agent")}</Go>
                                })}
                            }
                        }
                    >
                        <Settings brain account options change=save />
                        <button type="button" class="quiet" disabled=move || !own() on:click=move |_| save(Options::new())>{t("Zelfde als de agent", "Same as the agent")}</button>
                    </Show>
                </div>
            </Show>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_details_show_a_path_or_command_plainly() {
        let (main, rest) = readable_permission("{\"path\":\"notes.txt\",\"contents\":\"hello\"}");
        assert_eq!(main, "notes.txt");
        assert!(rest.unwrap().contains("contents"));
        let (main, rest) = readable_permission("{\"command\":\"rm -rf build\"}");
        assert_eq!((main.as_str(), rest.is_some()), ("rm -rf build", true));
        assert_eq!(readable_permission("echo hi"), ("echo hi".into(), None));
    }

    #[test]
    fn model_button_never_renders_an_empty_label() {
        assert!(!model_button_label("", &[]).is_empty());
        assert_eq!(model_button_label("Claude", &[]), "Claude");
        assert_eq!(
            model_button_label("Claude", &["Opus".into(), "Medium".into()]),
            "Opus, Medium"
        );
    }
}
