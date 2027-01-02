//! Skills: the owner's list, the bundled library and safe imports, always shown before adding.

use leptos::prelude::*;
use leptos::task::spawn_local;
use smidvi_shared::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

use crate::parts::{Icon, Page, Sure};
use crate::state::{Place, smidvi};
use crate::words::{self, t};

async fn file_bytes(file: web_sys::File) -> Option<Vec<u8>> {
    let value = JsFuture::from(file.array_buffer()).await.ok()?;
    let arr = js_sys::Uint8Array::new(&value);
    Some(arr.to_vec())
}

async fn post_skill(kind: &str, bytes: Vec<u8>) -> Result<SkillPreview, Fault> {
    let arr = js_sys::Uint8Array::from(bytes.as_slice());
    let request = gloo_net::http::Request::post(&format!("/skills/import?kind={kind}"))
        .body(JsValue::from(arr))
        .map_err(|_| Fault::Other("offline".into()))?;
    let response = request
        .send()
        .await
        .map_err(|_| Fault::Other("offline".into()))?;
    if response.ok() {
        response
            .json::<SkillPreview>()
            .await
            .map_err(|_| Fault::Other("the preview could not be read".into()))
    } else {
        Err(response
            .json::<Fault>()
            .await
            .unwrap_or(Fault::Other("the import was refused".into())))
    }
}

#[component]
pub fn SkillsPage() -> impl IntoView {
    let w = smidvi();
    let query = RwSignal::new(String::new());
    let editing = RwSignal::new(None::<Skill>);
    let viewing = RwSignal::new(None::<Skill>);
    let pending = RwSignal::new(None::<SkillPreview>);
    let saving = RwSignal::new(false);
    let loading = RwSignal::new(false);
    let show_library = RwSignal::new(false);
    let library = RwSignal::new(None::<LibraryResult>);
    let lib_query = RwSignal::new(String::new());
    let lib_source = RwSignal::new(None::<usize>);

    let refresh = move || {
        spawn_local(async move {
            if let Some(Answer::Skills(l)) = w.ask(Ask::Skills).await {
                w.skills.try_set(l);
            }
        });
    };
    Effect::new(move || {
        if w.online.get() {
            refresh();
        }
    });

    let open = move |id: String| {
        spawn_local(async move {
            if let Some(Answer::Skill(s)) = w.ask(Ask::Skill { id }).await {
                viewing.try_set(Some(s));
                editing.try_set(None);
            }
        });
    };
    let edit = move |id: String| {
        spawn_local(async move {
            if let Some(Answer::Skill(s)) = w.ask(Ask::Skill { id }).await {
                editing.try_set(Some(s));
                viewing.try_set(None);
            }
        });
    };
    let search_library = move |q: String, source: Option<usize>| {
        loading.set(true);
        spawn_local(async move {
            let asked = q.clone();
            let answer = w.ask(Ask::SkillLibrary { query: q, source }).await;
            // While typing, only the answer to the latest search counts.
            if lib_query.try_get_untracked() != Some(asked)
                || lib_source.try_get_untracked() != Some(source)
            {
                return;
            }
            if let Some(Answer::Library(r)) = answer {
                library.try_set(Some(r));
            }
            loading.try_set(false);
        });
    };
    let toggle_library = move || {
        let open = !show_library.get_untracked();
        show_library.set(open);
        if open {
            search_library(lib_query.get_untracked(), lib_source.get_untracked());
        }
    };
    let preview_library = move |index: usize| {
        loading.set(true);
        spawn_local(async move {
            if let Some(Answer::SkillPreview(p)) = w.ask(Ask::SkillLibraryPreview { index }).await {
                pending.try_set(Some(p));
                viewing.try_set(None);
                editing.try_set(None);
            }
            loading.try_set(false);
        });
    };
    let pick_file = move |kind: &'static str, input: Option<web_sys::HtmlInputElement>| {
        let Some(input) = input else { return };
        let Some(file) = input.files().and_then(|l| l.get(0)) else {
            return;
        };
        input.set_value("");
        loading.set(true);
        spawn_local(async move {
            let Some(bytes) = file_bytes(file).await else {
                w.say(t(
                    "Het bestand kon niet worden gelezen.",
                    "The file could not be read.",
                ));
                loading.try_set(false);
                return;
            };
            match post_skill(kind, bytes).await {
                Ok(p) => {
                    pending.try_set(Some(p));
                    viewing.try_set(None);
                    editing.try_set(None);
                }
                Err(why) => w.say(words::fault(&why)),
            }
            loading.try_set(false);
        });
    };
    let add_pending = move || {
        let Some(p) = pending.get_untracked() else {
            return;
        };
        w.once(saving, async move {
            let skill = Skill {
                id: String::new(),
                name: p.name,
                description: p.description,
                body: p.body,
                on: true,
                all_agents: true,
                agents: vec![],
                at: 0,
                updated: 0,
            };
            if let Some(Answer::Skill(_)) = w.ask(Ask::SaveSkill(skill)).await {
                pending.try_set(None);
                w.say(t("Skill toegevoegd", "Skill added"));
            }
        });
    };
    let save_edit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(skill) = editing.get_untracked() else {
            return;
        };
        w.once(saving, async move {
            if let Some(Answer::Skill(_)) = w.ask(Ask::SaveSkill(skill)).await {
                editing.try_set(None);
                w.say(t("Bewaard", "Saved"));
            }
        });
    };
    let toggle_on = move |id: String, on: bool| {
        spawn_local(async move {
            if let Some(Answer::Skill(mut s)) = w.ask(Ask::Skill { id }).await {
                s.on = on;
                let _ = w.ask(Ask::SaveSkill(s)).await;
            }
        });
    };
    let set_target = move |ev: leptos::ev::Event| {
        let v = event_target_value(&ev);
        editing.update(|e| {
            if let Some(s) = e {
                s.all_agents = v == "all";
                if s.all_agents {
                    s.agents.clear();
                }
            }
        });
    };
    let toggle_agent = move |agent: String, on: bool| {
        editing.update(|e| {
            if let Some(s) = e {
                if on {
                    if !s.agents.contains(&agent) {
                        s.agents.push(agent);
                    }
                } else {
                    s.agents.retain(|a| a != &agent);
                }
            }
        });
    };

    let shown = Memo::new(move |_| {
        let words: Vec<String> = query
            .get()
            .to_lowercase()
            .split_whitespace()
            .map(String::from)
            .collect();
        let mut list: Vec<SkillInfo> = w.skills.with(|l| {
            l.iter()
                .filter(|s| {
                    let all = format!("{} {}", s.name.to_lowercase(), s.description.to_lowercase());
                    words.iter().all(|word| all.contains(word))
                })
                .cloned()
                .collect()
        });
        list.sort_by(|a, b| a.name.cmp(&b.name));
        list
    });
    let agents_text = move |s: &SkillInfo| {
        if s.all_agents {
            t("Alle agents", "All agents").to_string()
        } else if s.agents.is_empty() {
            t("Geen agents", "No agents").to_string()
        } else {
            s.agents
                .iter()
                .filter_map(|id| w.agent(id).map(|a| a.name))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };

    let preview_card = move || {
        pending.get().map(|p| {
            let pname = p.name.clone();
            let pdesc = p.description.clone();
            let psource = p.source.clone();
            let pfiles = p.files;
            let body = p.body.clone();
            view! {
                <div class="form card skill-preview">
                    <h2>{t("Zo ziet de skill eruit", "This is the skill")}</h2>
                    <p class="hint">{t("Kijk het na. Toevoegen bewaart alleen de tekst; er wordt niets uitgevoerd.", "Check it. Adding only saves the text; nothing is run.")}</p>
                    <p><b>{pname}</b></p>
                    <p>{pdesc}</p>
                    <p class="hint">{psource}{move || if pfiles > 1 { format!(", {} {}", pfiles, t("bestanden (alleen SKILL.md wordt bewaard)", "files (only SKILL.md is kept)")) } else { String::new() }}</p>
                    <pre class="skill-body">{body}</pre>
                    <div class="row end">
                        <button type="button" class="quiet" on:click=move |_| { pending.try_set(None); }>{t("Annuleer", "Cancel")}</button>
                        <button type="button" class="main" disabled=move || saving.get() on:click=move |_| add_pending()>{t("Toevoegen", "Add")}</button>
                    </div>
                </div>
            }
        })
    };

    let view_card = move || {
        viewing.get().map(|s| {
            let sname = s.name.clone();
            let sdesc = s.description.clone();
            let sbody = s.body.clone();
            let sid = s.id.clone();
            view! {
                <div class="form card skill-preview">
                    <h2>{sname}</h2>
                    <p>{sdesc}</p>
                    <pre class="skill-body">{sbody}</pre>
                    <div class="row end">
                        <button type="button" class="quiet" on:click=move |_| { viewing.try_set(None); }>{t("Sluit", "Close")}</button>
                        <button type="button" on:click={let id = sid.clone(); move |_| edit(id.clone())}>{t("Aanpassen", "Edit")}</button>
                    </div>
                </div>
            }
        })
    };

    let edit_card = move || {
        editing.get().map(|_| {
            view! {
                <form class="form card skill-edit" on:submit=save_edit>
                    <h2>{move || if editing.with(|e| e.as_ref().is_some_and(|s| s.id.is_empty())) { t("Nieuwe skill", "New skill") } else { t("Skill aanpassen", "Edit skill") }}</h2>
                    <label class="field"><span>{t("Naam", "Name")}</span>
                        <input type="text" required maxlength="64" autocomplete="off" placeholder=t("korte-naam", "short-name")
                            prop:value=move || editing.with(|e| e.as_ref().map(|s| s.name.clone()).unwrap_or_default())
                            on:input=move |ev| editing.update(|e| if let Some(s) = e { s.name = event_target_value(&ev) }) />
                    </label>
                    <label class="field"><span>{t("Korte beschrijving", "Short description")}</span>
                        <input type="text" required maxlength="300" autocomplete="off"
                            prop:value=move || editing.with(|e| e.as_ref().map(|s| s.description.clone()).unwrap_or_default())
                            on:input=move |ev| editing.update(|e| if let Some(s) = e { s.description = event_target_value(&ev) }) />
                    </label>
                    <label class="field"><span>{t("Tekst (Markdown)", "Text (Markdown)")}</span>
                        <textarea rows="12" required maxlength="200000"
                            prop:value=move || editing.with(|e| e.as_ref().map(|s| s.body.clone()).unwrap_or_default())
                            on:input=move |ev| editing.update(|e| if let Some(s) = e { s.body = event_target_value(&ev) })></textarea>
                    </label>
                    <label class="switch">
                        <span>{t("Aan", "On")}<small>{t("Uit betekent dat geen enkele agent deze skill ziet.", "Off means no agent sees this skill.")}</small></span>
                        <input type="checkbox" role="switch" prop:checked=move || editing.with(|e| e.as_ref().is_some_and(|s| s.on))
                            on:change=move |ev| { let on = event_target_checked(&ev); editing.update(|e| if let Some(s) = e { s.on = on }) } />
                    </label>
                    <label class="field"><span>{t("Voor wie", "For whom")}</span>
                        <select on:change=set_target>
                            <option value="all" selected=move || editing.with(|e| e.as_ref().is_some_and(|s| s.all_agents))>{t("Alle agents", "All agents")}</option>
                            <option value="some" selected=move || editing.with(|e| e.as_ref().is_some_and(|s| !s.all_agents))>{t("Bepaalde agents", "Certain agents")}</option>
                        </select>
                    </label>
                    <Show when=move || editing.with(|e| e.as_ref().is_some_and(|s| !s.all_agents))>
                        <div class="checks" role="group" aria-label=t("Kies agents", "Choose agents")>
                            <For each=move || w.agents.get() key=|a| a.id.clone() let:a>
                                {
                                    let aid = StoredValue::new(a.id.clone());
                                    let label = a.name.clone();
                                    view! {
                                        <label class="check"><input type="checkbox"
                                            prop:checked=move || editing.with(|e| e.as_ref().is_some_and(|s| s.agents.contains(&aid.get_value())))
                                            on:change=move |ev| toggle_agent(aid.get_value(), event_target_checked(&ev)) />
                                            <span>{label}</span></label>
                                    }
                                }
                            </For>
                        </div>
                    </Show>
                    <div class="row end">
                        <button type="button" class="quiet" on:click=move |_| { editing.try_set(None); }>{t("Annuleer", "Cancel")}</button>
                        <button class="main" disabled=move || saving.get()>{t("Bewaar", "Save")}</button>
                    </div>
                </form>
            }
        })
    };

    let one = move |s: SkillInfo| {
        let sid = StoredValue::new(s.id.clone());
        let id = s.id.clone();
        let name = s.name.clone();
        let desc = s.description.clone();
        let allow = agents_text(&s);
        view! {
            <div class="entry skill-row">
                <div class="open">
                    <b>{name}</b>
                    <small>{desc}</small>
                    <small>{allow}{" · "}{if s.on { t("Aan", "On") } else { t("Uit", "Off") }}</small>
                </div>
                <div class="row wrap">
                    <input type="checkbox" role="switch" aria-label=t("Aan", "On") prop:checked=s.on
                        on:change=move |ev| toggle_on(sid.get_value(), event_target_checked(&ev)) />
                    <button type="button" class="tool" title=t("Bekijken", "View") aria-label=t("Bekijken", "View") on:click={let id = id.clone(); move |_| open(id.clone())}><Icon name="search" /></button>
                    <button type="button" class="tool" title=t("Aanpassen", "Edit") aria-label=t("Aanpassen", "Edit") on:click={let id = id.clone(); move |_| edit(id.clone())}><Icon name="edit" /></button>
                    <Sure label=t("Verwijder", "Delete") ask=t("Zeker weten?", "Are you sure?") yes=move || {
                        let id = sid.get_value();
                        spawn_local(async move { if w.ask(Ask::DeleteSkill { id }).await.is_some() { viewing.try_set(None); editing.try_set(None); } });
                    } />
                </div>
            </div>
        }
    };

    let library_panel = move || {
        view! {
            <div class="form card library">
                <h2>{t("Bibliotheek", "Library")}</h2>
                <p class="hint">{move || match library.with(|l| l.clone()) {
                    Some(r) if !r.problem.is_empty() => words::fault(&Fault::Other(r.problem)),
                    Some(r) => format!("{} {} {} {}", r.matched, t("van", "of"), r.total, t("skills", "skills")),
                    None => t("De bibliotheek wordt geladen...", "Loading the library...").to_string(),
                }}</p>
                <div class="row wrap">
                    <input type="search" class="find" placeholder=t("Zoek in de bibliotheek", "Search the library") aria-label=t("Zoek in de bibliotheek", "Search the library")
                        prop:value=move || lib_query.get()
                        on:input=move |ev| { let q = event_target_value(&ev); lib_query.set(q.clone()); search_library(q, lib_source.get_untracked()); } />
                    <select aria-label=t("Bron", "Source") on:change=move |ev| {
                        let v = event_target_value(&ev);
                        let s = if v.is_empty() { None } else { v.parse::<usize>().ok() };
                        lib_source.set(s);
                        search_library(lib_query.get_untracked(), s);
                    }>
                        <option value="">{t("Alle bronnen", "All sources")}</option>
                        {move || library.with(|l| l.as_ref().map(|r| r.sources.iter().enumerate().map(|(i, s)| view! {
                            <option value=i.to_string() selected=lib_source.with(|c| *c == Some(i))>{s.name.clone()}</option>
                        }).collect_view()))}
                    </select>
                </div>
                {move || if loading.get() { view! { <p class="hint">{t("Bezig...", "Working...")}</p> }.into_any() } else { ().into_any() }}
                <div class="list library-list">
                    {move || library.with(|l| l.as_ref().map(|r| {
                        let sources = r.sources.clone();
                        r.skills.iter().map(|s| {
                            let idx = s.index;
                            let source = sources.get(s.source).map(|x| x.name.clone()).unwrap_or_default();
                            let name = s.name.clone();
                            let desc = s.description.clone();
                            view! {
                                <div class="entry">
                                    <div class="open"><b>{name}</b><small>{desc}</small><small>{source}</small></div>
                                    <button type="button" on:click=move |_| preview_library(idx)>{t("Bekijk", "View")}</button>
                                </div>
                            }
                        }).collect_view()
                    }))}
                </div>
            </div>
        }
    };

    view! {
        <Page title=t("Skills", "Skills") back=Place::Home>
            <p class="lead">{t("Een skill is een vaste werkwijze die je een agent kunt geven. Je kiest zelf welke agents hem zien; de agent leest de volledige tekst alleen als hij die nodig heeft.", "A skill is a reusable way of working you can give an agent. You choose which agents see it; an agent reads the full text only when it needs it.")}</p>
            <div class="row wrap">
                <button type="button" class="main" on:click=move |_| {
                    viewing.try_set(None);
                    pending.try_set(None);
                    editing.try_set(Some(Skill { on: true, all_agents: true, ..Default::default() }));
                }>{t("Nieuwe skill", "New skill")}</button>
                <label class="button file-button">
                    {t("SKILL.md kiezen", "Choose SKILL.md")}
                    <input type="file" accept=".md,.markdown,text/markdown" on:change=move |ev| pick_file("md", ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())) />
                </label>
                <label class="button file-button">
                    {t("Zip kiezen", "Choose zip")}
                    <input type="file" accept=".zip,application/zip" on:change=move |ev| pick_file("zip", ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())) />
                </label>
                <button type="button" aria-pressed=move || show_library.get().to_string() on:click=move |_| toggle_library()>{t("Bibliotheek", "Library")}</button>
            </div>
            <Show when=move || loading.get()><p class="hint" role="status">{t("Bezig...", "Working...")}</p></Show>

            <Show when=move || !w.proposals.with(Vec::is_empty)>
                <h2>{t("Voorstellen van agents", "Agent suggestions")}</h2>
                <p class="hint">{t("Deze skills gelden pas nadat je ze aanvaardt.", "These skills only count after you accept them.")}</p>
                <div class="list">
                    <For each=move || w.proposals.get() key=|p| (p.id.clone(), p.at) let:p>
                        {
                            let pid = StoredValue::new(p.id.clone());
                            let who = w.agent(&p.agent).map(|a| a.name).unwrap_or(p.agent.clone());
                            let target = p.target.as_ref().and_then(|id| w.skills.with(|l| l.iter().find(|s| &s.id == id).map(|s| s.name.clone())));
                            view! {
                                <div class="form card proposal">
                                    <p class="hint">{who}{" · "}{match target {
                                        Some(name) => format!("{} {}", t("verbetering van", "improvement of"), name),
                                        None => t("nieuwe skill", "new skill").to_string(),
                                    }}</p>
                                    <p><b>{p.name.clone()}</b></p>
                                    <p>{p.description.clone()}</p>
                                    {(!p.why.is_empty()).then(|| view! { <p class="hint">{p.why.clone()}</p> })}
                                    <pre class="skill-body">{p.body.clone()}</pre>
                                    <div class="row end">
                                        <button type="button" class="quiet" on:click=move |_| {
                                            let id = pid.get_value();
                                            spawn_local(async move { let _ = w.ask(Ask::KeepProposal { id, accept: false }).await; });
                                        }>{t("Afwijzen", "Reject")}</button>
                                        <button type="button" class="main" on:click=move |_| {
                                            let id = pid.get_value();
                                            spawn_local(async move { let _ = w.ask(Ask::KeepProposal { id, accept: true }).await; });
                                        }>{t("Aanvaarden", "Accept")}</button>
                                    </div>
                                </div>
                            }
                        }
                    </For>
                </div>
            </Show>

            {move || preview_card()}
            {move || view_card()}
            {move || edit_card()}

            <Show when=move || show_library.get()>{move || library_panel()}</Show>

            <h2>{t("Eigen skills", "Your skills")}</h2>
            <input type="search" class="find" placeholder=t("Zoek in je skills", "Search your skills") aria-label=t("Zoek in je skills", "Search your skills") on:input=move |ev| query.set(event_target_value(&ev)) />
            <Show when=move || shown.with(Vec::is_empty)>
                <p class="hint">{move || if query.with(|q| !q.trim().is_empty()) { t("Geen skills gevonden.", "No skills found.").to_string() } else { t("Nog geen skills. Maak er een, kies een SKILL.md, een zip of kijk in de bibliotheek.", "No skills yet. Make one, choose a SKILL.md, a zip or look in the library.").to_string() }}</p>
            </Show>
            <div class="list"><For each=move || shown.get() key=|s| (s.id.clone(), s.updated) let:s>{one(s)}</For></div>
        </Page>
    }
}
