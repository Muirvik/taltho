//! All files with search, kind, chat and agent filters, a preview for images, PDF
//! and text, a download link and deletion with confirmation.

use leptos::prelude::*;
use leptos::task::spawn_local;
use smidvi_shared::*;

use crate::line::address;
use crate::parts::{Go, Icon, Page, Sure};
use crate::state::{Place, smidvi};
use crate::words::{self, t};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FileKind {
    Image,
    Pdf,
    Text,
    Other,
}

/// What kind of preview one file can have, from its mime type or its name.
pub fn kind_of(file: &File) -> FileKind {
    let mime = file.mime.to_lowercase();
    let lower = file.name.to_lowercase();
    if mime.starts_with("image/")
        || [".png", ".jpg", ".jpeg", ".gif", ".webp", ".avif"]
            .iter()
            .any(|e| lower.ends_with(e))
    {
        FileKind::Image
    } else if mime == "application/pdf" || (mime.is_empty() && lower.ends_with(".pdf")) {
        FileKind::Pdf
    } else if mime.starts_with("text/")
        || [".txt", ".md", ".csv", ".json", ".log"]
            .iter()
            .any(|e| lower.ends_with(e))
    {
        FileKind::Text
    } else {
        FileKind::Other
    }
}

fn kind_name(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Image => t("Afbeelding", "Image"),
        FileKind::Pdf => "PDF",
        FileKind::Text => t("Tekst", "Text"),
        FileKind::Other => t("Overig", "Other"),
    }
}

/// A name that people can read, also for old files without a stored name.
pub fn display_name(name: &str) -> String {
    if name.trim().is_empty() {
        t("Bestand zonder naam", "Unnamed file").to_string()
    } else {
        name.to_string()
    }
}

/// Chat title and agent name once each, so "Koen · Koen" never appears.
pub fn name_line(chat_title: &str, agent_name: Option<&str>) -> Vec<String> {
    let mut parts = Vec::new();
    if !chat_title.is_empty() {
        parts.push(chat_title.to_string());
    }
    if let Some(agent) = agent_name
        && !agent.is_empty()
        && !parts.iter().any(|p| p == agent)
    {
        parts.push(agent.to_string());
    }
    parts
}

#[component]
fn TextPreview(entry: FileEntry) -> impl IntoView {
    let text = RwSignal::new(None::<String>);
    let error = RwSignal::new(false);
    let to = address(&entry.file);
    let whole = entry.file.size > 65536;
    Effect::new(move |_| {
        let to = to.clone();
        spawn_local(async move {
            match gloo_net::http::Request::get(&to)
                .header("Range", "bytes=0-65535")
                .send()
                .await
            {
                Ok(r) if r.ok() => match r.text().await {
                    Ok(body) => text.set(Some(body)),
                    Err(_) => error.set(true),
                },
                _ => error.set(true),
            }
        });
    });
    view! {
        {move || if error.get() {
            view! { <p class="hint">{t("Het voorbeeld kon niet worden geladen.", "The preview could not be loaded.")}</p> }.into_any()
        } else {
            match text.get() {
                None => view! { <p class="hint">{t("Voorbeeld laden...", "Loading preview...")}</p> }.into_any(),
                Some(body) if body.is_empty() => view! { <p class="hint">{t("Dit bestand is leeg.", "This file is empty.")}</p> }.into_any(),
                Some(body) => view! {
                    <pre class="output file-text">{body}</pre>
                    {whole.then(|| view! { <small>{t("Alleen het begin van dit grote bestand is getoond.", "Only the beginning of this large file is shown.")}</small> })}
                }.into_any(),
            }
        }}
    }
}

#[component]
fn Preview(entry: FileEntry, on_delete: Callback<()>, on_back: Callback<()>) -> impl IntoView {
    let w = smidvi();
    let file = entry.file.clone();
    let to = address(&file);
    let kind = kind_of(&file);
    let meta = {
        let agent_name = entry.agent.as_ref().map(|agent| {
            w.agent(agent)
                .map(|a| a.name)
                .unwrap_or_else(|| agent.clone())
        });
        let mut parts = name_line(&entry.chat_title, agent_name.as_deref());
        if entry.chat.is_none() {
            parts.insert(
                0,
                t("Niet in een gesprek verstuurd", "Not sent in a chat").into(),
            );
        }
        parts.push(words::size(file.size));
        parts.push(words::moment(entry.at));
        parts.join(" | ")
    };
    let id = StoredValue::new(file.id.clone());
    let chat = entry.chat.clone();
    let title = display_name(&file.name);
    view! {
        <aside class="file-preview">
            <div class="file-preview-head">
                <button type="button" class="quiet back-mobile" on:click=move |_| on_back.run(())><Icon name="back" />{t("Terug", "Back")}</button>
                <b>{title.clone()}</b>
                <span class="gap"></span>
            </div>
            <small>{meta}</small>
            {match kind {
                FileKind::Image => view! { <img src=to.clone() alt=title.clone() /> }.into_any(),
                FileKind::Pdf => view! { <iframe src=to.clone() title=title.clone()></iframe> }.into_any(),
                FileKind::Text => view! { <TextPreview entry=entry.clone() /> }.into_any(),
                FileKind::Other => view! { <p class="hint">{t("Voor dit soort bestand is geen voorbeeld. Download het bestand om het te openen.", "There is no preview for this kind of file. Download it to open it.")}</p> }.into_any(),
            }}
            <div class="filters-row">
                <a class="button" href=to download=title.clone()>{t("Downloaden", "Download")}</a>
                {chat.map(|chat| view! {
                    <Go to=Place::Chat(chat) class="button">{t("Naar gesprek", "Go to chat")}</Go>
                })}
                <span class="gap"></span>
                <Sure label=t("Verwijderen", "Delete") ask=t("Zeker?", "Sure?") yes=move || {
                    let id = id.get_value();
                    spawn_local(async move {
                        if w.ask(Ask::DeleteFile { id }).await.is_some() {
                            on_delete.run(());
                        }
                    });
                } />
            </div>
        </aside>
    }
}

#[component]
pub fn FilesPage() -> impl IntoView {
    let w = smidvi();
    let files = RwSignal::new(Vec::<FileEntry>::new());
    let loading = RwSignal::new(true);
    let search = RwSignal::new(String::new());
    let kind = RwSignal::new("all".to_string());
    let chat = RwSignal::new(String::new());
    let agent = RwSignal::new(String::new());
    let selected = RwSignal::new(String::new());
    let refresh = move || {
        spawn_local(async move {
            if let Some(Answer::Files(list)) = w.ask(Ask::Files).await {
                files.try_set(list);
            }
            loading.try_set(false);
        });
    };
    Effect::new(move |_| {
        if w.online.get() {
            refresh();
        }
    });
    let chat_choices = move || {
        let mut list: Vec<(String, String)> = Vec::new();
        for e in files.get() {
            if let Some(id) = e.chat {
                let title = if e.chat_title.is_empty() {
                    t("Zonder titel", "Untitled").to_string()
                } else {
                    e.chat_title
                };
                if !list.iter().any(|(x, _)| x == &id) {
                    list.push((id, title));
                }
            }
        }
        list.sort_by_key(|a| a.1.to_lowercase());
        list
    };
    let agent_choices = move || {
        let mut list: Vec<(String, String)> = Vec::new();
        for e in files.get() {
            if let Some(id) = e.agent {
                let name = w.agent(&id).map(|a| a.name).unwrap_or_else(|| id.clone());
                if !list.iter().any(|(x, _)| x == &id) {
                    list.push((id, name));
                }
            }
        }
        list.sort_by_key(|a| a.1.to_lowercase());
        list
    };
    let shown = move || {
        let needle = search.get().trim().to_lowercase();
        let k = kind.get();
        let c = chat.get();
        let a = agent.get();
        files
            .get()
            .into_iter()
            .filter(|e| {
                let fk = match kind_of(&e.file) {
                    FileKind::Image => "image",
                    FileKind::Pdf => "pdf",
                    FileKind::Text => "text",
                    FileKind::Other => "other",
                };
                if k != "all" && k != fk {
                    return false;
                }
                if !c.is_empty() && e.chat.as_deref() != Some(c.as_str()) {
                    return false;
                }
                if !a.is_empty() && e.agent.as_deref() != Some(a.as_str()) {
                    return false;
                }
                if !needle.is_empty() {
                    let agent_name = e
                        .agent
                        .as_ref()
                        .and_then(|id| w.agent(id))
                        .map(|x| x.name.to_lowercase())
                        .unwrap_or_default();
                    let hay = format!(
                        "{} {} {} {}",
                        e.file.name.to_lowercase(),
                        e.chat_title.to_lowercase(),
                        agent_name,
                        e.file.mime.to_lowercase()
                    );
                    if !hay.contains(&needle) {
                        return false;
                    }
                }
                true
            })
            .collect::<Vec<_>>()
    };
    view! {
        <Page title=t("Bibliotheek", "Library")>
            <div class="files-page">
                <p class="lead">{t("Alle bestanden uit je gesprekken. Zoek op naam, kies een soort, gesprek of agent, bekijk een voorbeeld en download of verwijder het bestand.", "All files from your chats. Search by name, choose a kind, chat or agent, preview a file and download or delete it.")}</p>
                <div class="files-filters">
                    <label class="field"><span>{t("Zoeken", "Search")}</span>
                        <input type="search" placeholder=t("Bestandsnaam", "File name") bind:value=search />
                    </label>
                    <label class="field"><span>{t("Soort", "Kind")}</span>
                        <select bind:value=kind>
                            <option value="all">{t("Alle soorten", "All kinds")}</option>
                            <option value="image">{t("Afbeeldingen", "Images")}</option>
                            <option value="pdf">PDF</option>
                            <option value="text">{t("Tekst", "Text")}</option>
                            <option value="other">{t("Overig", "Other")}</option>
                        </select>
                    </label>
                    <label class="field"><span>{t("Gesprek", "Chat")}</span>
                        <select bind:value=chat>
                            <option value="">{t("Alle gesprekken", "All chats")}</option>
                            {move || chat_choices().into_iter().map(|(id, title)| view! { <option value=id>{title}</option> }).collect_view()}
                        </select>
                    </label>
                    <label class="field"><span>{t("Agent", "Agent")}</span>
                        <select bind:value=agent>
                            <option value="">{t("Alle agents", "All agents")}</option>
                            {move || agent_choices().into_iter().map(|(id, name)| view! { <option value=id>{name}</option> }).collect_view()}
                        </select>
                    </label>
                </div>
                {move || {
                    let list = shown();
                    if loading.get() {
                        return view! { <p class="hint">{t("Bestanden laden...", "Loading files...")}</p> }.into_any();
                    }
                    if files.get().is_empty() {
                        return view! { <p class="hint">{t("Nog geen bestanden.", "No files yet.")}</p> }.into_any();
                    }
                    let current = selected.with(|s| s.clone());
                    let sel = if list.iter().any(|e| e.file.id == current) {
                        files.get().into_iter().find(|e| e.file.id == current)
                    } else {
                        None
                    };
                    if list.is_empty() {
                        return view! { <p class="hint">{t("Geen bestanden gevonden met deze filters.", "No files match these filters.")}</p> }.into_any();
                    }
                    let has_selection = sel.is_some();
                    view! {
                        <div class=if has_selection { "files-layout has-selection" } else { "files-layout" }>
                            <div class="files-list">
                                {list.into_iter().map(|e| {
                                    let id = e.file.id.clone();
                                    let id_click = id.clone();
                                    let file = e.file.clone();
                                    let shown_name = display_name(&file.name);
                                    let meta = {
                                        let mut bits = vec![kind_name(kind_of(&file)).to_string(), words::size(file.size)];
                                        let agent_name = e.agent.as_ref().map(|a| w.agent(a).map(|x| x.name).unwrap_or_else(|| a.clone()));
                                        bits.extend(name_line(&e.chat_title, agent_name.as_deref()));
                                        if e.chat.is_none() { bits.push(t("Niet in een gesprek verstuurd", "Not sent in a chat").into()); }
                                        bits.join(" · ")
                                    };
                                    view! {
                                        <div class=move || format!("file-row{}", if selected.with(|s| s == &id) { " here" } else { "" }) role="button" tabindex="0" on:click={let id = id_click.clone(); move |_| selected.set(id.clone())} on:keydown=move |ev| { if ev.key() == "Enter" || ev.key() == " " { ev.prevent_default(); selected.set(id_click.clone()); } }>
                                            <div class="file-info">
                                                <b>{shown_name}</b>
                                                <small>{meta}</small>
                                            </div>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                            {match sel {
                                Some(e) => view! { <Preview entry=e on_delete=Callback::new(move |_| { selected.try_set(String::new()); refresh(); }) on_back=Callback::new(move |_| { selected.try_set(String::new()); }) /> }.into_any(),
                                None => view! { <aside class="file-preview"><p class="hint">{t("Kies een bestand om het te bekijken.", "Choose a file to preview it.")}</p></aside> }.into_any(),
                            }}
                        </div>
                    }.into_any()
                }}
                <Show when=move || files.with(|f| !f.is_empty())>
                    <p class="hint">{move || format!("{} {}", shown().len(), t("bestanden", "files"))}</p>
                </Show>
            </div>
        </Page>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_names_do_not_repeat_and_unnamed_files_explain_themselves() {
        assert_eq!(name_line("Koen", Some("Koen")), vec!["Koen"]);
        assert_eq!(
            name_line("Algemeen", Some("Koen")),
            vec!["Algemeen", "Koen"]
        );
        assert_eq!(name_line("", Some("Koen")), vec!["Koen"]);
        assert_ne!(display_name(""), "file-0a91d269");
        assert!(
            display_name("").to_lowercase().contains("naam")
                || display_name("").to_lowercase().contains("name")
        );
        assert_eq!(display_name("notes.txt"), "notes.txt");
    }

    #[test]
    fn file_kinds_come_from_mime_or_name() {
        let f = |name: &str, mime: &str| File {
            name: name.into(),
            mime: mime.into(),
            ..Default::default()
        };
        assert_eq!(kind_of(&f("a.png", "image/png")), FileKind::Image);
        assert_eq!(kind_of(&f("doc.pdf", "application/pdf")), FileKind::Pdf);
        assert_eq!(kind_of(&f("doc.pdf", "")), FileKind::Pdf);
        assert_eq!(
            kind_of(&f("doc.pdf", "application/octet-stream")),
            FileKind::Other
        );
        assert_eq!(kind_of(&f("notes.md", "text/markdown")), FileKind::Text);
        assert_eq!(kind_of(&f("data.csv", "")), FileKind::Text);
        assert_eq!(kind_of(&f("x.zip", "application/zip")), FileKind::Other);
    }
}
