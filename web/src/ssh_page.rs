//! SSH page: one own key per agent, servers with a pinned host key, and per-server
//! agent access with a connection test.

use leptos::prelude::*;
use leptos::task::spawn_local;
use smidvi_shared::*;

use crate::parts::{Page, Sure};
use crate::state::smidvi;
use crate::words::{self, t};

#[component]
fn AgentKey(agent: Agent) -> impl IntoView {
    let w = smidvi();
    let id = StoredValue::new(agent.id.clone());
    let key = RwSignal::new(None::<SshAgentKey>);
    let busy = RwSignal::new(false);
    let load = move || {
        w.once(busy, async move {
            if let Some(Answer::SshAgentKey(k)) = w
                .ask(Ask::SshAgentKey {
                    agent: id.get_value(),
                })
                .await
            {
                key.try_set(Some(k));
            }
        });
    };
    view! {
        <div class="entry ssh-key">
            <div class="open">
                <b>{agent.name.clone()}</b>
                {move || key.get().map(|k| {
                    let copy_value = k.public.clone();
                    view! {
                        <div class="login-card">
                            <small>{format!("{}: {}", t("Vingerafdruk", "Fingerprint"), k.fingerprint)}</small>
                            <pre class="output">{k.public.clone()}</pre>
                            <div class="row end">
                                <button type="button" on:click=move |_| {
                                    crate::message::copy(&copy_value);
                                    w.say(t("Gekopieerd", "Copied"));
                                }>{t("Kopieer sleutel", "Copy key")}</button>
                            </div>
                        </div>
                    }
                })}
            </div>
            <div class="actions">
                <button type="button" disabled=move || busy.get() on:click=move |_| load()>{t("Toon sleutel", "Show key")}</button>
            </div>
        </div>
    }
}

#[component]
fn RemovedKey(agent_id: String) -> impl IntoView {
    let w = smidvi();
    let key = RwSignal::new(None::<SshAgentKey>);
    Effect::new(move |_| {
        let id = agent_id.clone();
        spawn_local(async move {
            if let Some(Answer::SshAgentKey(k)) = w.ask(Ask::SshAgentKey { agent: id }).await {
                key.try_set(Some(k));
            }
        });
    });
    view! {
        {move || key.get().map(|k| view! {
            <div class="ssh-warning">
                <p>{t("De sleutel van deze agent blijft op de server geldig. Verwijder daar deze regel uit authorized_keys:", "The key of this agent stays valid on the server. Remove this line from authorized_keys there:")}</p>
                <pre>{k.public}</pre>
            </div>
        })}
    }
}

#[component]
fn ServerRow(server: SshServer, edit: Callback<SshServer>) -> impl IntoView {
    let w = smidvi();
    let sid = StoredValue::new(server.id.clone());
    let note = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let agents = server.agents.clone();
    let first = agents
        .iter()
        .find(|id| w.agent(id).is_some())
        .or_else(|| agents.first())
        .cloned()
        .unwrap_or_default();
    let edit_server = server.clone();
    let test = move || {
        if first.is_empty() {
            w.say(t(
                "Kies eerst een agent voor deze server.",
                "Choose an agent for this server first.",
            ));
            return;
        }
        let agent = first.clone();
        w.once(busy, async move {
            match crate::line::ask(Ask::SshTest {
                id: sid.get_value(),
                agent,
            })
            .await
            {
                Ok(Answer::SshTest(text)) => {
                    error.try_set(String::new());
                    let shown = text
                        .strip_prefix("Connection works: the server accepted the key of ")
                        .map(|rest| {
                            format!(
                                "{}{rest}",
                                t(
                                    "Verbinding werkt: de server aanvaardde de sleutel van ",
                                    "Connection works: the server accepted the key of "
                                )
                            )
                        })
                        .unwrap_or(text);
                    note.try_set(shown);
                }
                Ok(_) => {}
                Err(Fault::Other(raw)) => {
                    note.try_set(String::new());
                    error.try_set(raw);
                }
                Err(why) => {
                    note.try_set(String::new());
                    error.try_set(words::fault(&why));
                }
            }
        });
    };
    view! {
        <div class="entry account-row ssh-server">
            <div class="open">
                <b>{server.name.clone()}</b>
                <small>{format!("{}@{}:{}", server.user, server.host, server.port)}</small>
                {(server.verified && !server.fingerprint.is_empty()).then(|| view! {
                    <small>{format!("{}: {}", t("Vingerafdruk", "Fingerprint"), server.fingerprint)}</small>
                })}
                {(!server.verified).then(|| view! {
                    <small class="bad">{t("Sleutel nog niet gecontroleerd", "Key not checked yet")}</small>
                })}
                <small>{t("Toegestaan voor:", "Allowed for:")}{" "}{if agents.is_empty() { t("niemand", "nobody").to_string() } else {
                    let names: Vec<String> = agents.iter().filter_map(|id| w.agent(id).map(|a| a.name)).collect();
                    names.join(", ")
                }}</small>
                {move || (!note.get().is_empty()).then(|| view! { <small class="ok">{move || note.get()}</small> })}
                {move || (!error.get().is_empty()).then(|| {
                    let raw = error.get();
                    view! {
                        <div class="error-note">
                            <p>{words::plain_error(&raw)}</p>
                            <details class="permission-extra">
                                <summary>{t("Meer details", "More details")}</summary>
                                <pre>{raw}</pre>
                            </details>
                        </div>
                    }
                })}
            </div>
            <div class="actions">
                <button type="button" disabled=move || busy.get() on:click=move |_| test()>{t("Verbinding testen", "Test connection")}</button>
                <button type="button" on:click=move |_| edit.run(edit_server.clone())>{t("Bewerken", "Edit")}</button>
                <Sure label=t("Verwijderen", "Delete") ask=t("Zeker?", "Sure?") yes=move || {
                    let id = sid.get_value();
                    spawn_local(async move { w.ask(Ask::DeleteSshServer { id }).await; });
                } />
            </div>
        </div>
    }
}

#[component]
pub fn SshPage() -> impl IntoView {
    let w = smidvi();
    let editing = RwSignal::new(None::<SshServer>);
    let name = RwSignal::new(String::new());
    let host = RwSignal::new(String::new());
    let port = RwSignal::new("22".to_string());
    let user = RwSignal::new(String::new());
    let chosen = RwSignal::new(Vec::<String>::new());
    let host_key = RwSignal::new(String::new());
    let host_note = RwSignal::new(None::<SshHostKey>);
    let busy = RwSignal::new(false);
    let start_edit = move |s: Option<SshServer>| {
        let Some(server) = s else {
            editing.set(Some(SshServer {
                port: 22,
                ..Default::default()
            }));
            name.set(String::new());
            host.set(String::new());
            port.set("22".into());
            user.set(String::new());
            chosen.set(Vec::new());
            host_key.set(String::new());
            host_note.set(None);
            return;
        };
        editing.set(Some(server.clone()));
        name.set(server.name);
        host.set(server.host);
        port.set(server.port.to_string());
        user.set(server.user);
        chosen.set(server.agents);
        host_key.set(server.host_key);
        host_note.set(None);
    };
    let check_host = move || {
        w.once(busy, async move {
            let h = host.get_untracked().trim().to_string();
            let p: u16 = port.get_untracked().trim().parse().unwrap_or(0);
            if h.is_empty() || p == 0 {
                w.say(t(
                    "Vul een adres en poort in.",
                    "Enter an address and port.",
                ));
                return;
            }
            if let Some(Answer::SshHostKey(k)) = w.ask(Ask::SshHostKey { host: h, port: p }).await {
                host_key.try_set(k.host_key.clone());
                host_note.try_set(Some(k));
            }
        });
    };
    let save = move || {
        let Some(base) = editing.get_untracked() else {
            return;
        };
        let p: u16 = match port.get_untracked().trim().parse() {
            Ok(p) if p > 0 => p,
            _ => {
                w.say(t("De poort is niet geldig.", "The port is not valid."));
                return;
            }
        };
        let mut server = base;
        server.name = name.get_untracked().trim().to_string();
        server.host = host.get_untracked().trim().to_string();
        server.port = p;
        server.user = user.get_untracked().trim().to_string();
        server.agents = chosen.get_untracked();
        server.host_key = host_key.get_untracked();
        if server.name.is_empty() || server.host.is_empty() || server.user.is_empty() {
            w.say(t(
                "Vul een naam, adres en gebruiker in.",
                "Enter a name, address and user.",
            ));
            return;
        }
        w.once(busy, async move {
            if let Some(Answer::SshServer(saved)) = w.ask(Ask::SaveSshServer(server)).await {
                w.hear(Event::SshServer(saved));
                editing.try_set(None);
                w.say(t("SSH-server bewaard.", "SSH server saved."));
            }
        });
    };
    let form = move || {
        editing.get().map(|_| view! {
        <div class="add-account">
            <h2>{t("SSH-server", "SSH server")}</h2>
            <div class="form">
                <label class="field"><span>{t("Naam", "Name")}</span>
                    <input type="text" maxlength="60" autocomplete="off" bind:value=name />
                </label>
                <label class="field"><span>{t("Adres", "Address")}</span>
                    <input type="text" autocomplete="off" placeholder="server.example" bind:value=host />
                </label>
                <label class="field"><span>{t("Poort", "Port")}</span>
                    <input type="number" min="1" max="65535" bind:value=port />
                </label>
                <label class="field"><span>{t("Gebruiker", "User")}</span>
                    <input type="text" maxlength="64" autocomplete="off" bind:value=user />
                </label>
                <div class="row end">
                    <button type="button" disabled=move || busy.get() on:click=move |_| check_host()>{t("Sleutel van server ophalen", "Fetch server key")}</button>
                </div>
                {move || host_note.get().map(|k| view! {
                    <p class="hint">{t("Controleer deze vingerafdruk voordat je bewaart:", "Check this fingerprint before saving:")}<br /><code>{k.fingerprint}</code></p>
                })}
                <fieldset>
                    <legend>{t("Welke agents mogen deze server gebruiken?", "Which agents may use this server?")}</legend>
                    <div class="form">
                        {move || w.agents.get().into_iter().map(|a| {
                            let id = a.id.clone();
                            view! {
                                <label class="switch">
                                    <span>{a.name}</span>
                                    <input type="checkbox" role="switch"
                                        prop:checked={let id = id.clone(); move || chosen.with(|l| l.contains(&id))}
                                        on:change=move |e| chosen.update(|l| {
                                            if event_target_checked(&e) {
                                                if !l.contains(&id) { l.push(id.clone()); }
                                            } else {
                                                l.retain(|x| x != &id);
                                            }
                                        }) />
                                </label>
                            }
                        }).collect_view()}
                    </div>
                </fieldset>
                {move || {
                    let Some(base) = editing.get() else { return ().into_any() };
                    let removed: Vec<String> = base.agents.iter()
                        .filter(|id| !chosen.with(|l| l.contains(*id)))
                        .cloned()
                        .collect();
                    if removed.is_empty() {
                        return ().into_any();
                    }
                    view! {
                        <div>
                            <p class="hint">{t("Als je een agent weghaalt, blijft zijn sleutel op de server geldig. Verwijder daar de regel van de sleutel:", "When you remove an agent, its key stays valid on the server. Remove its key line there:")}</p>
                            {removed.into_iter().map(|id| view! { <RemovedKey agent_id=id /> }).collect_view()}
                        </div>
                    }.into_any()
                }}
                <div class="row end">
                    <button type="button" class="quiet" on:click=move |_| editing.set(None)>{t("Annuleren", "Cancel")}</button>
                    <button type="button" class="main" disabled=move || busy.get() on:click=move |_| save()>{t("Bewaren", "Save")}</button>
                </div>
            </div>
        </div>
    })
    };
    view! {
        <Page title="SSH">
            <div class="accounts-page">
                <p class="lead">{t("Elke agent heeft een eigen SSH-sleutel. Voeg servers toe, controleer de vingerafdruk van de server en kies per server welke agents hem mogen gebruiken.", "Each agent has its own SSH key. Add servers, check the server fingerprint, and choose per server which agents may use it.")}</p>
                <h2>{t("Sleutels van agents", "Agent keys")}</h2>
                <div class="list">
                    <For each=move || w.agents.get() key=|a| a.id.clone() let:a><AgentKey agent=a /></For>
                </div>
                <Show when=move || w.agents.with(Vec::is_empty)><p class="hint">{t("Nog geen agents.", "No agents yet.")}</p></Show>
                <h2>{t("Servers", "Servers")}</h2>
                <div class="row end">
                    <button type="button" class="main" on:click=move |_| start_edit(None)>{t("Server toevoegen", "Add server")}</button>
                </div>
                <div class="list">
                    <For each=move || w.ssh_servers.get() key=|s| (s.id.clone(), s.name.clone(), s.host.clone(), s.port, s.user.clone(), s.host_key.clone(), s.agents.clone(), s.verified, s.updated) let:s>
                        <ServerRow server=s edit=Callback::new(move |s| start_edit(Some(s))) />
                    </For>
                </div>
                <Show when=move || w.ssh_servers.with(Vec::is_empty)><p class="hint">{t("Nog geen SSH-servers.", "No SSH servers yet.")}</p></Show>
                {form}
            </div>
        </Page>
    }
}
