//! One message on the screen.

use leptos::prelude::*;
use leptos::task::spawn_local;
use smidvi_shared::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

use crate::face::{Face, color};
use crate::line::address;
use crate::markdown;
use crate::parts::Icon;
use crate::state::{Letter, Row, smidvi};
use crate::words::{self, t};

fn fallback_copy(text: &str) {
    let doc = document();
    let Some(body) = doc.body() else { return };
    let Ok(el) = doc.create_element("textarea") else {
        return;
    };
    let Ok(area) = el.dyn_into::<web_sys::HtmlTextAreaElement>() else {
        return;
    };
    area.set_value(text);
    let _ = area.set_attribute("readonly", "");
    let _ = area.set_attribute("style", "position:fixed;opacity:0;pointer-events:none");
    let _ = body.append_child(&area);
    area.select();
    if let Ok(exec) = js_sys::Reflect::get(&doc, &JsValue::from_str("execCommand"))
        && let Ok(fun) = exec.dyn_into::<js_sys::Function>()
    {
        let _ = fun.call1(&doc, &JsValue::from_str("copy"));
    }
    area.remove();
}

pub fn copy(text: &str) {
    let clipboard =
        js_sys::Reflect::get(&window().navigator(), &"clipboard".into()).unwrap_or_default();
    if !clipboard.is_undefined() && !clipboard.is_null() {
        let owned = text.to_string();
        let promise = window().navigator().clipboard().write_text(text);
        spawn_local(async move {
            if JsFuture::from(promise).await.is_err() {
                fallback_copy(&owned);
            }
        });
    } else {
        fallback_copy(text);
    }
}

#[component]
fn CopyButton(#[prop(into)] text: Callback<(), String>) -> impl IntoView {
    let done = RwSignal::new(false);
    let press = move |_| {
        copy(&text.run(()));
        done.set(true);
        set_timeout(
            move || {
                done.try_set(false);
            },
            std::time::Duration::from_millis(1500),
        );
    };
    view! {
        <button type="button" class="tool" on:click=press aria-label=t("Kopieer bericht", "Copy message") title=t("Kopieer bericht", "Copy message")>
            {move || if done.get() { view! { <Icon name="check" /> } } else { view! { <Icon name="copy" /> } }}
        </button>
    }
}

/// Text of an agent. While it grows it is drawn once for each frame, not for each word.
#[component]
fn Markdown(part: ArcRwSignal<Part>) -> impl IntoView {
    let read = {
        let part = part.clone();
        move || {
            part.with_untracked(|p| {
                if let Part::Text(t) = p {
                    markdown::blocks(t, t_copy())
                } else {
                    vec![]
                }
            })
        }
    };
    let blocks = RwSignal::new(read());
    let waits = StoredValue::new(false);
    let first = StoredValue::new(true);
    Effect::new(move || {
        part.track();
        if first.get_value() {
            first.set_value(false);
        } else if !waits.get_value() {
            waits.set_value(true);
            let read = read.clone();
            let draw = move || {
                if waits.try_set_value(false).is_none() {
                    blocks.set(read());
                }
            };
            // The last block is laid out again each time, so a very long one is drawn less often.
            let last = blocks.with_untracked(|b| b.last().map_or(0, String::len) as u64);
            if last < 4000 {
                request_animation_frame(draw);
            } else {
                set_timeout(
                    move || request_animation_frame(draw),
                    std::time::Duration::from_millis((last / 40).min(600)),
                );
            }
        }
    });
    view! {
        <div class="md">
            <For each=move || 0..blocks.with(Vec::len) key=|i| *i let:i>
                {
                    let html = Memo::new(move |_| blocks.with(|b| b.get(i).cloned().unwrap_or_default()));
                    view! { <div inner_html=move || html.get()></div> }
                }
            </For>
        </div>
    }
}

fn t_copy() -> &'static str {
    t("Kopieer", "Copy")
}

#[component]
pub fn FileView(file: File) -> impl IntoView {
    let to = address(&file);
    let picture = matches!(
        file.mime.as_str(),
        "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/avif"
    );
    if picture {
        view! { <a class="picture" href=to.clone() target="_blank" rel="noopener"><img src=to.clone() alt=file.name loading="lazy" /></a> }.into_any()
    } else {
        view! {
            <a class="file" href=to target="_blank" rel="noopener">
                <Icon name="file" />
                <span>{file.name}</span>
                <small>{words::size(file.size)}</small>
            </a>
        }
        .into_any()
    }
}

fn state_of(s: ToolState) -> &'static str {
    match s {
        ToolState::Pending => "waits",
        ToolState::Working => "works",
        ToolState::Done => "done",
        ToolState::Failed => "failed",
    }
}

/// Thoughts and tools that follow each other, folded into one line.
#[component]
fn Steps(
    #[prop(into)] parts: Signal<Vec<ArcRwSignal<Part>>>,
    #[prop(into)] working: Signal<bool>,
) -> impl IntoView {
    let title = move || {
        let list = parts.get();
        let last = list.last().map(|p| {
            p.with(|p| match p {
                Part::Tool(tool) if !tool.title.is_empty() => tool.title.clone(),
                Part::Tool(_) => t("Hulpmiddel", "Tool").into(),
                _ => t("Nagedacht", "Thought").to_string(),
            })
        });
        match last {
            Some(l) if working.get() => {
                if l == t("Nagedacht", "Thought") {
                    t("Denkt na", "Thinking").into()
                } else {
                    l
                }
            }
            Some(l) if list.len() == 1 => l,
            _ => format!("{} {}", list.len(), t("stappen", "steps")),
        }
    };
    let failed = move || {
        parts
            .get()
            .last()
            .is_some_and(|p| p.with(|p| matches!(p, Part::Tool(t) if t.state == ToolState::Failed)))
    };
    let open = RwSignal::new(false);
    let one = move |p: ArcRwSignal<Part>| {
        let is_tool = p.with_untracked(|p| matches!(p, Part::Tool(_)));
        if is_tool {
            let tool = Memo::new(move |_| {
                p.with(|p| {
                    if let Part::Tool(t) = p {
                        t.clone()
                    } else {
                        Tool::default()
                    }
                })
            });
            view! {
                <div class=move || format!("step {}", state_of(tool.with(|t| t.state)))>
                    <b>{move || tool.with(|t| t.title.clone())}</b>
                    {move || tool.with(|t| (!t.input.is_empty() && t.input != t.title).then(|| view! { <pre>{t.input.clone()}</pre> }))}
                    {move || tool.with(|t| (!t.output.is_empty()).then(|| view! { <pre>{t.output.clone()}</pre> }))}
                </div>
            }
            .into_any()
        } else {
            view! { <p class="thought">{move || p.with(|p| if let Part::Thought(t) = p { t.trim().to_string() } else { String::new() })}</p> }.into_any()
        }
    };
    let numbered = move || parts.get().into_iter().enumerate().collect::<Vec<_>>();
    view! {
        <details class="steps" open={words::kept("chat.steps").as_deref()==Some("on")} class:works=working class:failed=failed on:toggle=move |e| open.set(event_target::<web_sys::Element>(&e).has_attribute("open"))>
            <summary><span>{title}</span><Icon name="down" /></summary>
            <Show when=move || open.get()>
                <div class="inside">
                    <For each=numbered key=|(i, _)| *i let((_, p))>{one(p)}</For>
                </div>
            </Show>
        </details>
    }
}

fn is_step(p: &ArcRwSignal<Part>) -> bool {
    p.with_untracked(|p| matches!(p, Part::Tool(_) | Part::Thought(_)))
}

/// Where each block starts. Steps in a row are one block.
fn starts(parts: &[ArcRwSignal<Part>]) -> Vec<usize> {
    (0..parts.len())
        .filter(|i| *i == 0 || !is_step(&parts[*i]) || !is_step(&parts[*i - 1]))
        .collect()
}

#[component]
fn Body(row: Row) -> impl IntoView {
    let parts = row.parts.clone();
    let list = Signal::derive(move || parts.get());
    let head = row.head.clone();
    let working = Memo::new(move |_| head.with(|h| h.state == MessageState::Working));
    let one = move |i: usize| {
        let Some(p) = list.with_untracked(|l| l.get(i).cloned()) else {
            return ().into_any();
        };
        if is_step(&p) {
            let mine = Signal::derive(move || {
                list.with(|l| {
                    l.iter()
                        .skip(i)
                        .take_while(|p| is_step(p))
                        .cloned()
                        .collect::<Vec<_>>()
                })
            });
            let last = Signal::derive(move || {
                working.get() && list.with(|l| i + mine.with(Vec::len) == l.len())
            });
            return view! { <Steps parts=mine working=last /> }.into_any();
        }
        match p.get_untracked() {
            Part::Text(_) => view! { <Markdown part=p /> }.into_any(),
            Part::File(f) => view! { <FileView file=f /> }.into_any(),
            Part::Plan(_) => view! {
                <ol class="plan">
                    {move || p.with(|p| if let Part::Plan(l) = p { l.clone() } else { vec![] })
                        .into_iter()
                        .map(|s| view! { <li class=state_of(s.state)>{s.text}</li> })
                        .collect_view()}
                </ol>
            }
            .into_any(),
            Part::Notice { level, text } => {
                let (means, detail) = words::notice(&text);
                let class = match level {
                    Level::Info if !text.starts_with('#') => "notice acp-note",
                    Level::Info => "notice",
                    Level::Warning => "notice warn",
                    Level::Error => "notice bad",
                };
                view! {
                    <div class=class>
                        <span>{means}</span>
                        {(!detail.is_empty()).then(|| view! {
                            <details class="notice-extra">
                                <summary>{t("Meer details", "More details")}</summary>
                                <pre>{detail}</pre>
                            </details>
                        })}
                    </div>
                }
                .into_any()
            }
            Part::Tool(_) | Part::Thought(_) => ().into_any(),
        }
    };
    view! {
        <For each=move || list.with(|l| starts(l)) key=|i| *i let:i>{one(i)}</For>
        <Show when=move || working.get() && list.with(Vec::is_empty)>
            <p class="thinks">{t("Denkt na", "Thinking")}</p>
        </Show>
    }
}

/// `joined`: the message above is from the same one, just before.
#[component]
pub fn MessageView(row: Row, joined: bool) -> impl IntoView {
    let w = smidvi();
    let Message { author, at, .. } = row.head.get_untracked();
    let text = {
        let row = row.clone();
        move || row.text()
    };
    // Where a search result can jump to.
    let place = format!("m-{}", row.id);
    let foot = view! { <footer><time title=words::moment(at)>{words::clock(at)}</time><CopyButton text /></footer> };
    match author {
        Author::Owner => {
            let parts = row.parts.get_untracked();
            let files: Vec<File> = parts
                .iter()
                .filter_map(|p| {
                    if let Part::File(f) = p.get_untracked() {
                        Some(f)
                    } else {
                        None
                    }
                })
                .collect();
            view! { <article class="mine" id=place><Mine text=row.text() files />{foot}</article> }
                .into_any()
        }
        Author::Smidvi => {
            let text = row.text();
            let time = view! { <time>{words::clock(at)}</time> };
            let notes: Vec<String> = row.notices().iter().map(|n| words::notice(n).0).collect();
            // A task of one short line needs no second look. A longer one opens.
            let short = !text.contains('\n') && text.chars().count() <= 120;
            let first: String = text
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(120)
                .collect();
            // Every line of a task stays its own line.
            let lines = text.replace('\n', "  \n");
            match (text.is_empty(), short) {
                (true, _) => view! { <article class="task" id=place><p class="line">{notes.join(" ")}</p></article> }.into_any(),
                (_, true) => view! { <article class="task" id=place><p class="line"><Icon name="play" /><span>{first}</span>{time}</p></article> }.into_any(),
                _ => view! {
                    <article class="task" id=place>
                        <details><summary><Icon name="play" /><span>{first}</span>{time}</summary><Markdown part=ArcRwSignal::new(Part::Text(lines)) /></details>
                    </article>
                }
                .into_any(),
            }
        }
        Author::Agent(id) => {
            let reader = id.clone();
            let agent = Signal::derive(move || {
                w.agent(&id).unwrap_or_else(|| Agent {
                    id: id.clone(),
                    name: t("Verwijderde agent", "Deleted agent").into(),
                    ..Default::default()
                })
            });
            let head = row.head.clone();
            let busy = Signal::derive(move || head.with(|h| h.state == MessageState::Working));
            view! {
                <article class="theirs" id=place data-agent=reader class:joined=joined style=move || agent.with(|a| format!("--tone:{}", color(a)))>
                    {(!joined).then(|| view! { <Face agent busy /><b class="who">{move || agent.with(|a| a.name.clone())}</b> })}
                    <div class="body"><Body row />{foot}</div>
                </article>
            }
            .into_any()
        }
    }
}

#[component]
fn Mine(text: String, files: Vec<File>) -> impl IntoView {
    view! {
        {(!files.is_empty()).then(|| view! { <div class="files">{files.into_iter().map(|file| view! { <FileView file /> }).collect_view()}</div> })}
        {(!text.is_empty()).then(|| view! { <p class="bubble">{text}</p> })}
    }
}

/// A message that the server does not have yet.
#[component]
pub fn LetterView(letter: Letter) -> impl IntoView {
    let w = smidvi();
    view! {
        <article class="mine sending">
            <Mine text=letter.text files=letter.files />
            <footer>{move || if w.online.get() { "" } else { t("Wordt verstuurd zodra er verbinding is", "Goes out when there is a connection") }}</footer>
        </article>
    }
}
