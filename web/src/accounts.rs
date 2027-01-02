//! The AI accounts page: a panel that asks which AI to connect, the list of accounts, and
//! login cards with an https link, a large code and the raw output folded away.

use leptos::prelude::*;
use leptos::task::spawn_local;
use smidvi_shared::*;

use crate::parts::{Go, Page, Sure};
use crate::state::{Place, Smidvi, smidvi};
use crate::words::{self, t};

const PROVIDERS: [(&str, &str); 13] = [
    ("opencode", "OpenCode Zen"),
    ("openai", "OpenAI"),
    ("anthropic", "Anthropic"),
    ("google", "Google"),
    ("openrouter", "OpenRouter"),
    ("deepseek", "DeepSeek"),
    ("xai", "xAI"),
    ("groq", "Groq"),
    ("mistral", "Mistral"),
    ("together", "Together"),
    ("fireworks", "Fireworks"),
    ("cerebras", "Cerebras"),
    ("cohere", "Cohere"),
];

pub(crate) fn service_title(service: Service) -> &'static str {
    match service {
        Service::Claude => "Claude",
        Service::Codex => "Codex",
        Service::Antigravity => "Antigravity",
        Service::Opencode => "OpenCode",
        Service::Qwen => "Qwen",
        Service::QwenTokenPlan => "Qwen",
    }
}

/// One line in the list of AIs of an agent: a program together with the login it uses.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub value: String,
    pub label: String,
    /// There is no login for it yet.
    pub unlinked: bool,
}

const LOCAL: &str = "local";

impl Choice {
    fn value(brain: &str, account: &str) -> String {
        format!("{brain}|{account}")
    }

    pub fn of(a: &Agent) -> String {
        match &a.account {
            Some(id) => Choice::value(&a.brain, id),
            None if a.local_login => Choice::value(&a.brain, LOCAL),
            None => Choice::value(&a.brain, ""),
        }
    }

    pub fn of_model(m: &AgentModel) -> String {
        match &m.account {
            Some(id) => Choice::value(&m.brain, id),
            None if m.local_login => Choice::value(&m.brain, LOCAL),
            None => Choice::value(&m.brain, ""),
        }
    }

    /// The AI program, the account and whether it uses the login of this computer.
    pub fn read(value: &str) -> (String, Option<String>, bool) {
        let (brain, account) = value.rsplit_once('|').unwrap_or((value, ""));
        let local = account == LOCAL;
        let account = (!local && !account.is_empty()).then(|| account.to_string());
        (brain.to_string(), account, local)
    }
}

/// How much of each limit is used, and whether the pool leaves the account alone.
fn limits(w: Smidvi, a: &Account) -> impl IntoView + use<> {
    let id = StoredValue::new(a.id.clone());
    let rest = a.resting.map(|until| {
        let why = match a.rest_why.as_str() {
            "limit" => t("Limiet bereikt", "Limit reached"),
            "sign_in" => t("De AI weigerde deze login", "The AI refused this login"),
            _ => t("Werkte net niet", "Did not work just now"),
        };
        format!(
            "{why}, {} {}",
            t("rust tot", "rests until"),
            words::moment(until)
        )
    });
    let paused = a.paused;
    let bars = a
        .meters
        .iter()
        .filter_map(|m| {
            let used = m.used?.clamp(0.0, 100.0).round();
            let name = match m.window.as_str() {
                "PT5H" if !m.id.contains('/') => t("5 uur", "5 hours").to_string(),
                "P7D" if !m.id.contains('/') => t("Week", "Week").to_string(),
                _ => m.label.clone(),
            };
            let until = m
                .resets
                .map(|r| format!("{} {}", t("nieuw", "resets"), words::moment(r)));
            Some(view! {
                <span class="limit" class:full=m.full>
                    <span>{name}</span>
                    <meter min="0" max="100" value=used.to_string()></meter>
                    <span>{format!("{used}%")}</span>
                    {until.map(|u| view! { <small>" " {u}</small> })}
                </span>
            })
        })
        .collect_view();
    view! {
        {rest.map(|text| view! {
            <span class="row rests">
                <small class="bad">{text}</small>
                <button type="button" class="quiet" on:click=move |_| w.tell(Ask::WakeAccount { id: id.get_value() })>{t("Nu weer gebruiken", "Use it again now")}</button>
            </span>
        })}
        {paused.then(|| view! { <small>{t("De pool slaat dit account over.", "The pool skips this account.")}</small> })}
        {bars}
    }
}

/// "Claude (Werk)", but not "Claude (Claude 2)" or "Antigravity (Google Antigravity)".
fn choice_label(brain: &str, account: &str) -> String {
    if account.to_lowercase().contains(&brain.to_lowercase()) {
        account.to_string()
    } else {
        format!("{brain} ({account})")
    }
}

/// Every AI that an agent can use. What the agent has now is always in the list.
/// Connected accounts are the primary choices. A local login is only shown when it is
/// already in use or when there is no connected account yet, so the list stays short.
pub fn ai_choices(brains: &[Brain], accounts: &[Account], full: bool, now: &str) -> Vec<Choice> {
    let mut list = Vec::new();
    let has_qwen = brains.iter().any(|b| b.id == "qwen");
    for b in brains {
        // Older configurations kept Qwen Token Plan next to Qwen. They are one service now.
        if b.id == "qwen_token_plan" && has_qwen {
            continue;
        }
        let service = Service::of_brain(&b.id);
        let fits: Vec<&Account> = accounts
            .iter()
            .filter(|a| Some(a.service) == service)
            .collect();
        let mut linked = false;
        for a in fits {
            let value = Choice::value(&b.id, &a.id);
            let label = choice_label(&b.name, &a.name);
            if a.status == AccountStatus::Connected {
                linked = true;
                list.push(Choice {
                    value,
                    label,
                    unlinked: false,
                });
            } else if value == now {
                list.push(Choice {
                    value,
                    label: format!("{label}, {}", t("werkt nu niet", "does not work now")),
                    unlinked: true,
                });
            }
        }
        let pool = Choice::value(&b.id, POOL);
        if linked || pool == now {
            list.push(Choice {
                value: pool,
                label: format!(
                    "{} ({})",
                    b.name,
                    t("pool: alle accounts", "pool: all accounts")
                ),
                unlinked: !linked,
            });
        }
        let local = Choice::value(&b.id, LOCAL);
        let show_local = service.is_some() && (local == now || (full && !linked));
        if show_local {
            list.push(Choice {
                value: local,
                label: format!(
                    "{} ({})",
                    b.name,
                    t("login op deze computer", "login on this computer")
                ),
                unlinked: false,
            });
        }
        let none = Choice::value(&b.id, "");
        if service.is_none() {
            list.push(Choice {
                value: none,
                label: b.name.clone(),
                unlinked: false,
            });
        } else if (!linked && !show_local) || none == now {
            list.push(Choice {
                value: none,
                label: format!(
                    "{} ({})",
                    b.name,
                    t("nog niet gekoppeld", "not connected yet")
                ),
                unlinked: true,
            });
        }
        // The list of accounts comes in a moment after the page.
        if Choice::read(now).0 == b.id && !list.iter().any(|c| c.value == now) {
            list.push(Choice {
                value: now.to_string(),
                label: b.name.clone(),
                unlinked: false,
            });
        }
    }
    list
}

/// What a new agent starts with: the account that was asked for, or else the first that works.
pub fn first_choice(brains: &[Brain], accounts: &[Account], wanted: &str) -> Option<String> {
    let of = |a: &Account| {
        let brain = brains
            .iter()
            .find(|b| Service::of_brain(&b.id) == Some(a.service))?;
        Some(Choice::value(&brain.id, &a.id))
    };
    let works = |a: &&Account| a.status == AccountStatus::Connected;
    accounts
        .iter()
        .filter(works)
        .find(|a| a.id == wanted)
        .and_then(of)
        .or_else(|| {
            brains.iter().find_map(|b| {
                let service = Service::of_brain(&b.id)?;
                let a = accounts
                    .iter()
                    .filter(works)
                    .find(|a| a.service == service)?;
                Some(Choice::value(&b.id, &a.id))
            })
        })
}

/// Whether a newly connected account should take the user straight to Settings.
/// Only happens for the first connected AI while no agents exist yet, so connecting
/// several accounts in a row stays uninterrupted.
fn should_open_settings(before: &[String], accounts: &[Account], no_agents: bool) -> bool {
    before.is_empty() && no_agents && !new_connections(before, accounts).is_empty()
}

/// Connected accounts that were not there when this page opened.
fn new_connections(before: &[String], accounts: &[Account]) -> Vec<String> {
    accounts
        .iter()
        .filter(|a| a.status == AccountStatus::Connected && !before.contains(&a.id))
        .map(|a| a.id.clone())
        .collect()
}

/// "Claude", and then "Claude 2" for the next one.
fn free_name(accounts: &[Account], service: Service) -> String {
    let title = service_title(service);
    let taken = |name: &str| accounts.iter().any(|a| a.name.eq_ignore_ascii_case(name));
    if !taken(title) {
        return title.into();
    }
    (2..)
        .map(|n| format!("{title} {n}"))
        .find(|name| !taken(name))
        .unwrap_or_else(|| title.into())
}

/// The result of a check in plain words. The server keeps it in English.
fn plain_note(note: &str) -> String {
    if note.contains("confirmed the login") {
        t("Inloggen werkt.", "Signing in works.").into()
    } else if note.starts_with("Only the stored key was checked") {
        t(
            "De sleutel is bewaard. Of hij werkt, blijkt bij het eerste bericht.",
            "The key is kept. The first message shows whether it works.",
        )
        .into()
    } else if note.starts_with("Settings saved.") {
        t(
            "Instellingen opgeslagen. Klik op Controleren om het endpoint en de modellen te testen.",
            "Settings saved. Press Check to verify the endpoint and models.",
        )
        .into()
    } else if note.starts_with("Only the stored credential files") {
        t(
            "De login is bewaard. Of hij werkt, blijkt bij het eerste bericht.",
            "The login is kept. The first message shows whether it works.",
        )
        .into()
    } else if note == "The stored login was checked." {
        t("De login is gecontroleerd.", "The login was checked.").into()
    } else {
        note.into()
    }
}

fn can_login(service: Service) -> bool {
    service.canonical() != Service::Qwen
}

fn has_endpoint_config(service: Service) -> bool {
    service.canonical() == Service::Qwen
}

fn default_endpoint_placeholder(service: Service) -> &'static str {
    match service.canonical() {
        Service::Qwen => "https://coding-intl.dashscope.aliyuncs.com/v1",
        _ => "https://...",
    }
}

fn merge_model_list(list: &mut Vec<String>, items: &[String]) {
    for raw in items {
        let item = raw.trim();
        if !item.is_empty() && !list.iter().any(|m| m == item) {
            list.push(item.to_string());
        }
    }
}

// Keep a manually entered default even when it falls outside the first page.
fn model_selection(pool: &[String], default: &str, limit: usize) -> Vec<String> {
    let mut list: Vec<_> = pool.iter().take(limit).cloned().collect();
    let default = default.trim();
    if !default.is_empty() && !list.iter().any(|m| m == default) {
        list.insert(0, default.to_owned());
        list.truncate(limit);
    }
    list
}

#[allow(clippy::too_many_arguments)]
fn endpoint_model_fields(
    w: crate::state::Smidvi,
    service: Service,
    account_id: Option<String>,
    key: RwSignal<String>,
    base_url: RwSignal<String>,
    model: RwSignal<String>,
    selected_models: RwSignal<Vec<String>>,
    available_models: RwSignal<Vec<String>>,
    busy: RwSignal<bool>,
) -> impl IntoView {
    let fetching = RwSignal::new(false);
    let fetch_status = RwSignal::new(String::new());
    let fetch_bad = RwSignal::new(false);
    let custom_model = RwSignal::new(String::new());
    let filter = RwSignal::new(String::new());
    let acc_id = StoredValue::new(account_id);

    let do_fetch = move || {
        let url = base_url.get_untracked().trim().to_string();
        let entered_key = key.get_untracked().trim().to_string();
        let existing_id = acc_id.get_value();
        if url.is_empty() {
            fetch_bad.set(true);
            fetch_status.set(
                t(
                    "Vul eerst de endpoint-URL in.",
                    "Enter the endpoint URL first.",
                )
                .into(),
            );
            return;
        }
        if entered_key.is_empty() && existing_id.is_none() {
            fetch_bad.set(true);
            fetch_status.set(t("Vul eerst de API-sleutel in.", "Enter the API key first.").into());
            return;
        }
        w.once(fetching, async move {
            fetch_bad.set(false);
            fetch_status.set(t("Modellen ophalen...", "Fetching models...").into());
            match crate::line::ask(Ask::AccountModels {
                service,
                base_url: url,
                key: entered_key,
                account_id: existing_id,
            })
            .await
            {
                Ok(Answer::AccountModels(found)) => {
                    if found.is_empty() {
                        fetch_bad.set(false);
                        fetch_status.set(
                            t(
                                "Endpoint bereikbaar, maar er kwamen geen modellen terug. Voeg modellen hieronder handmatig toe.",
                                "Endpoint reached, but no models were returned. Add models manually below.",
                            )
                            .into(),
                        );
                    } else {
                        let count = found.len();
                        available_models.update(|list| merge_model_list(list, &found));
                        if selected_models.with_untracked(Vec::is_empty) {
                            let initial = model_selection(&found, &model.get_untracked(), 12);
                            if model.get_untracked().trim().is_empty()
                                && let Some(first) = initial.first()
                            {
                                model.try_set(first.clone());
                            }
                            selected_models.try_set(initial);
                        } else if model.get_untracked().trim().is_empty()
                            && let Some(first) = selected_models.with_untracked(|l| l.first().cloned())
                        {
                            model.try_set(first);
                        }
                        fetch_bad.set(false);
                        fetch_status.set(
                            t(
                                "{} modellen opgehaald. Vink hieronder aan welke je wilt gebruiken.",
                                "Fetched {} models. Check the ones you want to use below.",
                            )
                            .replace("{}", &count.to_string()),
                        );
                    }
                }
                Ok(_) => {
                    fetch_bad.set(true);
                    fetch_status.set(t("Onverwacht antwoord van de server.", "Unexpected server reply.").into());
                }
                Err(why) => {
                    fetch_bad.set(true);
                    fetch_status.set(crate::words::fault(&why));
                }
            }
        });
    };

    let add_custom = move || {
        let raw = custom_model.get_untracked();
        let added: Vec<String> = raw
            .split([',', '\n'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        if added.is_empty() {
            return;
        }
        let mut next = selected_models.get_untracked();
        merge_model_list(&mut next, &[model.get_untracked()]);
        merge_model_list(&mut next, &added);
        if next.len() > 100 {
            w.say(t(
                "Kies maximaal 100 modellen.",
                "Choose at most 100 models.",
            ));
            return;
        }
        available_models.update(|l| merge_model_list(l, &added));
        selected_models.set(next);
        if model.get_untracked().trim().is_empty()
            && let Some(first) = added.first()
        {
            model.try_set(first.clone());
        }
        custom_model.try_set(String::new());
    };

    let toggle_model = move |name: String, checked: bool| {
        selected_models.update(|list| {
            if checked {
                if !list.iter().any(|m| m == &name) {
                    list.push(name.clone());
                }
            } else {
                list.retain(|m| m != &name);
            }
        });
        let cur = model.get_untracked();
        let still_selected = selected_models.with_untracked(|l| l.iter().any(|m| m == &cur));
        if !still_selected {
            let next = selected_models
                .with_untracked(|l| l.first().cloned())
                .unwrap_or_default();
            model.try_set(next);
        }
    };

    let all_pool = Memo::new(move |_| {
        let mut pool = available_models.get();
        let sel = selected_models.get();
        merge_model_list(&mut pool, &sel);
        let cur = model.get();
        if !cur.trim().is_empty() {
            merge_model_list(&mut pool, &[cur]);
        }
        pool
    });
    let many_models = Memo::new(move |_| all_pool.with(|l| l.len() > 8));

    view! {
        <label class="field">
            <span>{t("Endpoint-URL", "Endpoint URL")}</span>
            <div class="row end">
                <input
                    type="url"
                    placeholder=default_endpoint_placeholder(service)
                    autocomplete="off"
                    bind:value=base_url
                />
                <button
                    type="button"
                    disabled=move || busy.get() || fetching.get()
                    on:click=move |_| do_fetch()
                >{move || if fetching.get() { t("Ophalen...", "Fetching...") } else { t("Modellen ophalen", "Fetch models") }}</button>
            </div>
            <small class="hint">{t(
                "OpenAI-compatible basisadres (bijv. https://coding-intl.dashscope.aliyuncs.com/v1 of je eigen endpoint).",
                "OpenAI-compatible base URL (e.g. https://coding-intl.dashscope.aliyuncs.com/v1 or your own endpoint)."
            )}</small>
        </label>
        <Show when=move || !fetch_status.with(String::is_empty)>
            <small class:bad=move || fetch_bad.get() class="hint">{move || fetch_status.get()}</small>
        </Show>
        <div class="field">
            <span>{move || {
                let count = selected_models.with(Vec::len);
                if count == 0 {
                    t("Modellen", "Models").to_string()
                } else {
                    format!("{} ({count})", t("Geselecteerde modellen", "Selected models"))
                }
            }}</span>
            <Show when=move || !all_pool.with(Vec::is_empty)>
                <div class="model-picker">
                    <Show when=move || many_models.get()>
                        <input
                            type="search"
                            placeholder=t("Filter modellen...", "Filter models...")
                            autocomplete="off"
                            bind:value=filter
                        />
                    </Show>
                    <div class="row">
                        <button type="button" class="quiet" on:click=move |_| {
                            let visible: Vec<String> = all_pool.get_untracked();
                            let capped = model_selection(&visible, &model.get_untracked(), 100);
                            if model.get_untracked().trim().is_empty()
                                && let Some(first) = capped.first()
                            {
                                model.try_set(first.clone());
                            }
                            selected_models.set(capped);
                        }>{t("Alles selecteren", "Select all")}</button>
                        <button type="button" class="quiet" on:click=move |_| {
                            selected_models.set(Vec::new());
                            model.set(String::new());
                        }>{t("Niets", "Clear")}</button>
                    </div>
                    <div class="model-check-list">
                        {move || {
                            let q = filter.get().trim().to_lowercase();
                            let picked = selected_models.get();
                            all_pool
                                .get()
                                .into_iter()
                                .filter(|m| q.is_empty() || m.to_lowercase().contains(&q))
                                .map(|m| {
                                    let is_checked = picked.iter().any(|p| p == &m);
                                    let at_limit = !is_checked && picked.len() >= 100;
                                    let name_for_cb = m.clone();
                                    view! {
                                        <label class="model-check">
                                            <input
                                                type="checkbox"
                                                disabled=at_limit
                                                prop:checked=is_checked
                                                on:change=move |e| toggle_model(name_for_cb.clone(), event_target_checked(&e))
                                            />
                                            <span>{m}</span>
                                        </label>
                                    }
                                })
                                .collect_view()
                        }}
                    </div>
                </div>
            </Show>
            <div class="row">
                <input
                    type="text"
                    placeholder=t("Model handmatig toevoegen (bijv. qwen3-coder-plus)", "Add model manually (e.g. qwen3-coder-plus)")
                    autocomplete="off"
                    bind:value=custom_model
                    on:keydown=move |e| {
                        if e.key() == "Enter" {
                            e.prevent_default();
                            add_custom();
                        }
                    }
                />
                <button type="button" on:click=move |_| add_custom()>{t("Toevoegen", "Add")}</button>
            </div>
        </div>
        <Show
            when=move || !selected_models.with(Vec::is_empty)
            fallback=move || view! {
                <label class="field">
                    <span>{t("Standaardmodel", "Default model")}</span>
                    <input type="text" placeholder="qwen3-coder-plus" autocomplete="off" bind:value=model />
                </label>
            }
        >
            <label class="field">
                <span>{t("Standaardmodel", "Default model")}</span>
                <select on:change=move |e| model.set(event_target_value(&e))>
                    {move || {
                        let cur = model.get();
                        selected_models
                            .get()
                            .into_iter()
                            .map(|m| {
                                let selected = m == cur;
                                let val = m.clone();
                                view! { <option value=val prop:selected=selected>{m}</option> }
                            })
                            .collect_view()
                    }}
                </select>
            </label>
        </Show>
    }
}

fn wants_code(service: Service) -> bool {
    matches!(service, Service::Claude | Service::Antigravity)
}

/// Finds the first https address in login output. Other schemes are never shown as a link.
pub fn login_link(detail: &str) -> Option<String> {
    let start = detail.find("https://")?;
    let rest = &detail[start..];
    let end = rest
        .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ')' | ']' | '>'))
        .unwrap_or(rest.len());
    let link = rest[..end].trim_end_matches(['.', ',', ';', ':']);
    (link.len() > "https://".len()).then(|| link.to_string())
}

/// Finds the one-time code that a login program shows, such as ABCD-1234.
pub fn login_code(detail: &str) -> Option<String> {
    for line in detail.lines() {
        for raw in line.split_whitespace() {
            let word = raw.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-');
            if word.len() < 4
                || word.len() > 64
                || word.contains("://")
                || !word.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                continue;
            }
            let has_digit = word.chars().any(|c| c.is_ascii_digit());
            let has_letter = word.chars().any(|c| c.is_ascii_alphabetic());
            let has_dash = word.contains('-');
            let upper = word.chars().any(|c| c.is_ascii_uppercase());
            if has_digit && has_letter && (has_dash || (upper && word.len() >= 6)) {
                return Some(word.to_string());
            }
        }
    }
    None
}

fn login_card(w: crate::state::Smidvi, a: Account) -> impl IntoView {
    let detail = a.detail.clone();
    let link = login_link(&detail);
    let code = login_code(&detail);
    view! {
        <div class="login-card">
            {link.map(|url| view! {
                <div class="row end">
                    <a class="button main" href=url target="_blank" rel="noopener noreferrer">{t("Inlogpagina openen", "Open sign-in page")}</a>
                </div>
            })}
            {code.map(|value| {
                let copy_value = value.clone();
                view! {
                    <div class="login-code">
                        <span>{t("Code", "Code")}</span>
                        <code>{value.clone()}</code>
                        <button type="button" on:click=move |_| {
                            crate::message::copy(&copy_value);
                            w.say(t("Gekopieerd", "Copied"));
                        }>{t("Kopieer", "Copy")}</button>
                    </div>
                }
            })}
        </div>
    }
}

fn account_row(w: crate::state::Smidvi, a: Account) -> impl IntoView {
    let id = StoredValue::new(a.id.clone());
    let code = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let pending = a.status == AccountStatus::Pending && a.kind == AccountKind::Login;
    // The AI itself refused this login, so the word "connected" would be wrong.
    let refused = a.status == AccountStatus::Connected && a.rest_why == "sign_in";
    let login_problem = a.status == AccountStatus::Problem && a.kind == AccountKind::Login;
    let status = match a.status {
        AccountStatus::Connected if refused => {
            t("Opnieuw inloggen nodig", "Needs to sign in again").to_string()
        }
        AccountStatus::Connected => t("Verbonden", "Connected").to_string(),
        AccountStatus::Pending => t("Bezig met inloggen", "Logging in").to_string(),
        AccountStatus::Problem => t("Er is een probleem", "There is a problem").to_string(),
    };
    let detail = a.detail.clone();
    let raw = a.detail.clone();
    let problem = if a.problem.is_empty() {
        String::new()
    } else {
        crate::words::fault(&Fault::Other(a.problem.clone()))
    };
    let note = plain_note(&a.note);
    let connected = a.status == AccountStatus::Connected;
    let service = a.service;
    let paused = a.paused;
    let first_name = StoredValue::new(a.name.clone());
    let editing = RwSignal::new(false);
    let new_name = RwSignal::new(a.name.clone());
    let name_input = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if editing.get()
            && let Some(input) = name_input.get()
        {
            let _ = input.focus();
            input.select();
        }
    });
    let rename = move || {
        w.once(busy, async move {
            let name = new_name.get_untracked().trim().to_string();
            if name == first_name.get_value() {
                editing.try_set(false);
                return;
            }
            if let Some(Answer::Account(a)) = w
                .ask(Ask::RenameAccount {
                    id: id.get_value(),
                    name,
                })
                .await
            {
                editing.try_set(false);
                w.hear(Event::Account(a));
                w.say(t("Naam aangepast", "Name changed"));
            }
        });
    };
    let users = Memo::new(move |_| {
        w.agents.with(|l| {
            l.iter()
                .filter(|a| {
                    a.account.as_deref() == Some(id.get_value().as_str())
                        || (!paused
                            && a.account.as_deref() == Some(POOL)
                            && Service::of_brain(&a.brain) == Some(service))
                })
                .map(|a| a.name.clone())
                .collect::<Vec<_>>()
        })
    });
    let usable = Memo::new(move |_| {
        w.brains
            .with(|l| l.iter().any(|b| Service::of_brain(&b.id) == Some(service)))
    });
    let generation = a.generation;
    let send = move || {
        w.once(busy, async move {
            let code_value = code.get_untracked().trim().to_string();
            if code_value.is_empty() {
                return;
            }
            if w.ask(Ask::AccountCode {
                id: id.get_value(),
                code: code_value,
            })
            .await
            .is_some()
            {
                code.try_set(String::new());
            }
        });
    };
    let check = move || {
        w.once(busy, async move {
            if let Some(Answer::Account(a)) = w.ask(Ask::CheckAccount { id: id.get_value() }).await
            {
                w.hear(Event::Account(a));
            }
        });
    };
    let retry = move || {
        w.once(busy, async move {
            if let Some(Answer::Account(a)) = w.ask(Ask::RetryAccount { id: id.get_value() }).await
            {
                w.hear(Event::Account(a));
            }
        });
    };
    let cancel = move || {
        w.once(busy, async move {
            if w.ask(Ask::CancelAccount { id: id.get_value() })
                .await
                .is_some()
            {
                w.accounts.update(|l| l.retain(|a| a.id != id.get_value()));
            }
        });
    };
    let is_key_account = a.kind == AccountKind::Key;
    let service = a.service.canonical();
    let edit_open = RwSignal::new(false);
    let edit_key = RwSignal::new(String::new());
    let edit_base_url = RwSignal::new(a.base_url.clone());
    let edit_model = RwSignal::new(a.model.clone());
    let edit_selected_models = RwSignal::new(a.models.clone());
    let edit_available_models = RwSignal::new(a.models.clone());
    let edit_provider = RwSignal::new(if a.provider.is_empty() {
        "openai".to_string()
    } else {
        a.provider.clone()
    });
    let init_url = StoredValue::new(a.base_url.clone());
    let init_model = StoredValue::new(a.model.clone());
    let init_models = StoredValue::new(a.models.clone());
    let init_provider = StoredValue::new(if a.provider.is_empty() {
        "openai".to_string()
    } else {
        a.provider.clone()
    });
    let save_edit = move || {
        w.once(busy, async move {
            let url = edit_base_url.get_untracked().trim().to_string();
            let chosen_model = edit_model.get_untracked().trim().to_string();
            let models = edit_selected_models.get_untracked();
            if service == Service::Qwen
                && (url.is_empty() || (chosen_model.is_empty() && models.is_empty()))
            {
                w.say(t(
                    "Vul voor Qwen een endpoint-URL en minstens een model in.",
                    "Enter an endpoint URL and at least one model for Qwen.",
                ));
                return;
            }
            if let Some(Answer::Account(updated)) = w
                .ask(Ask::UpdateAccountKey {
                    id: id.get_value(),
                    key: edit_key.get_untracked().trim().to_string(),
                    base_url: url,
                    model: chosen_model,
                    models,
                    provider: edit_provider.get_untracked(),
                })
                .await
            {
                w.hear(Event::Account(updated));
                edit_key.try_set(String::new());
                edit_open.try_set(false);
                w.say(t("Account bijgewerkt", "Account updated"));
            }
        });
    };
    let extra: Vec<String> = if a.kind == AccountKind::Key {
        let mut parts = Vec::new();
        if !a.provider.is_empty() {
            parts.push(format!("{}: {}", t("Aanbieder", "Provider"), a.provider));
        }
        if !a.base_url.is_empty() {
            parts.push(format!("{}: {}", t("Endpoint", "Endpoint"), a.base_url));
        }
        if !a.model.is_empty() {
            parts.push(format!(
                "{}: {}",
                t("Standaardmodel", "Default model"),
                a.model
            ));
        }
        if !a.models.is_empty() {
            let preview: Vec<&str> = a.models.iter().take(4).map(String::as_str).collect();
            let suffix = if a.models.len() > 4 {
                format!(" +{}", a.models.len() - 4)
            } else {
                String::new()
            };
            parts.push(format!(
                "{} ({}): {}{}",
                t("Modellen", "Models"),
                a.models.len(),
                preview.join(", "),
                suffix
            ));
        }
        parts
    } else {
        Vec::new()
    };
    view! {
        <div class="entry account-row">
            <div class="open">
                <Show when=move || editing.get() fallback=move || view! { <b>{first_name.get_value()}</b> }>
                    <form class="rename" on:submit=move |e| { e.prevent_default(); rename() }>
                        <label class="field"><span>{t("Naam van dit AI-account", "Name of this AI account")}</span>
                            <input node_ref=name_input type="text" required maxlength="60" autocomplete="off" bind:value=new_name
                                on:keydown=move |e| if e.key() == "Escape" { editing.set(false) } />
                        </label>
                        <div class="row">
                            <button class="main" disabled=move || busy.get()>{t("Bewaar", "Save")}</button>
                            <button type="button" class="quiet" on:click=move |_| editing.set(false)>{t("Annuleren", "Cancel")}</button>
                        </div>
                    </form>
                </Show>
                <small class="account-meta"><span>{status}</span>{(a.name != service_title(a.service)).then(|| view! { <span>{service_title(a.service)}</span> })}</small>
                {(a.kind == AccountKind::Key).then(|| view! {
                    <small>{t("Sleutel bewaard in de kluis", "Key kept in the vault")}</small>
                    {extra.into_iter().map(|line| view! { <small>{line}</small> }).collect_view()}
                })}
                {(!problem.is_empty()).then(|| view! { <small class="bad">{problem.clone()}</small> })}
                {(!note.is_empty()).then(|| view! { <small>{note.clone()}</small> })}
                {connected.then(|| limits(w, &a))}
                {connected.then(|| view! {
                    <small>{move || users.with(|l| if l.is_empty() {
                        t("Nog geen agent gebruikt dit account.", "No agent uses this account yet.").to_string()
                    } else {
                        format!("{} {}", t("Gebruikt door", "Used by"), l.join(", "))
                    })}</small>
                })}
                {(!detail.is_empty()).then(|| login_card(w, a.clone()))}
                {pending.then(|| view! {
                    {wants_code(a.service).then(|| view! {
                        <small>{t("Log in op de inlogpagina en plak daarna hier de code die je krijgt.", "Sign in on the sign-in page, then paste the code you get here.")}</small>
                        <div class="row end login-code-entry">
                            <input type="text" autocomplete="off" aria-label=t("Code uit de browser", "Code from the browser") placeholder=t("Code uit de browser", "Code from the browser") bind:value=code />
                            <button type="button" disabled=move || busy.get() on:click=move |_| send()>{t("Code versturen", "Send code")}</button>
                        </div>
                    })}
                })}
                {(!raw.is_empty()).then(|| view! {
                    <details class="raw-login">
                        <summary>{t("Ruwe uitvoer", "Raw output")}</summary>
                        <pre class="output">{raw.clone()}</pre>
                    </details>
                })}
                <Show when=move || is_key_account && edit_open.get()>
                    <div class="form account-edit">
                        <label class="field">
                            <span>{t("Nieuwe sleutel (leeg laten om huidige te bewaren)", "New key (leave blank to keep current)")}</span>
                            <input type="password" autocomplete="off" bind:value=edit_key />
                        </label>
                        {(service == Service::Opencode).then(|| view! {
                            <label class="field"><span>{t("Aanbieder", "Provider")}</span>
                                <select bind:value=edit_provider>
                                    {PROVIDERS.iter().map(|(value, name)| view! { <option value=*value>{*name}</option> }).collect_view()}
                                </select>
                            </label>
                        })}
                        {has_endpoint_config(service).then(|| endpoint_model_fields(
                            w,
                            service,
                            Some(id.get_value()),
                            edit_key,
                            edit_base_url,
                            edit_model,
                            edit_selected_models,
                            edit_available_models,
                            busy,
                        ))}
                        <div class="row end">
                            <button type="button" class="main" disabled=move || busy.get() on:click=move |_| save_edit()>{t("Bewaar", "Save")}</button>
                            <button type="button" class="quiet" on:click=move |_| edit_open.set(false)>{t("Annuleren", "Cancel")}</button>
                        </div>
                    </div>
                </Show>
            </div>
            <div class="actions">
                {(pending || login_problem).then(|| view! {
                    <button type="button" disabled=move || busy.get() on:click=move |_| retry()>{t("Opnieuw", "Retry")}</button>
                })}
                {pending.then(|| view! {
                    <button type="button" disabled=move || busy.get() on:click=move |_| cancel()>{t("Annuleren", "Cancel")}</button>
                })}
                {connected.then(|| view! {
                    <Show when=move || usable.get() && users.with(Vec::is_empty)>
                        <button type="button" class="main" on:click=move |_| {
                            w.begin_with.set(id.get_value());
                            w.go(Place::Agent(String::new()));
                        }>{t("Maak een agent hiermee", "Make an agent with it")}</button>
                    </Show>
                })}
                {(!pending && is_key_account).then(|| view! {
                    <button type="button" aria-expanded=move || edit_open.get().to_string() on:click=move |_| {
                        let opening = !edit_open.get_untracked();
                        if opening {
                            edit_key.set(String::new());
                            edit_base_url.set(init_url.get_value());
                            edit_model.set(init_model.get_value());
                            edit_selected_models.set(init_models.get_value());
                            edit_available_models.set(init_models.get_value());
                            edit_provider.set(init_provider.get_value());
                        }
                        edit_open.set(opening);
                    }>{t("Bewerken", "Edit")}</button>
                })}
                {(!pending).then(|| view! {
                    <button type="button" aria-expanded=move || editing.get().to_string() on:click=move |_| { new_name.set(first_name.get_value()); editing.update(|e| *e = !*e) }>{t("Naam aanpassen", "Change name")}</button>
                    <button type="button" disabled=move || busy.get() on:click=move |_| check()>{t("Controleren", "Check")}</button>
                })}
                {(!pending).then(|| view! {
                    <Sure label=t("Loskoppelen", "Disconnect") ask=t("Zeker?", "Sure?") yes=move || {
                        let id = id.get_value();
                        spawn_local(async move { w.ask(Ask::DeleteAccount { id }).await; });
                    } />
                })}
            </div>
            <span class="hide">{generation}</span>
        </div>
    }
}

#[component]
pub fn AccountsPage() -> impl IntoView {
    let w = smidvi();
    let loaded = RwSignal::new(false);
    let refresh = move || {
        spawn_local(async move {
            if let Some(Answer::Accounts(list)) = w.ask(Ask::Accounts).await {
                w.accounts.try_set(list);
                loaded.try_set(true);
            }
        });
    };
    Effect::new(move |_| {
        if w.online.get() {
            refresh();
        }
    });
    let seen = RwSignal::new(None::<Vec<String>>);
    let redirected = RwSignal::new(false);
    Effect::new(move |_| {
        if !loaded.get() {
            return;
        }
        let connected: Vec<String> = w.accounts.with(|l| {
            l.iter()
                .filter(|a| a.status == AccountStatus::Connected)
                .map(|a| a.id.clone())
                .collect()
        });
        let Some(before) = seen.get() else {
            seen.set(Some(connected));
            return;
        };
        let snapshot = w.accounts.with_untracked(Clone::clone);
        let added = new_connections(&before, &snapshot);
        if added.is_empty() {
            if connected != before {
                seen.set(Some(connected));
            }
            return;
        }
        seen.set(Some(connected));
        if !redirected.get()
            && should_open_settings(&before, &snapshot, w.agents.with_untracked(Vec::is_empty))
        {
            redirected.set(true);
            w.say(t(
                "Eerste AI gekoppeld. Bekijk nu de instellingen en uitleg; je kunt altijd terug om meer AI's te koppelen.",
                "First AI connected. Review your settings and guide now; you can always come back to connect more AIs.",
            ));
            w.go(Place::Settings);
        } else {
            w.say(t(
                "AI gekoppeld. Klaar met koppelen? Ga verder naar Instellingen.",
                "AI connected. Done connecting? Continue to Settings.",
            ));
        }
    });
    let any_connected = Memo::new(move |_| {
        w.accounts
            .with(|l| l.iter().any(|a| a.status == AccountStatus::Connected))
    });
    let adding = RwSignal::new(None::<Service>);
    let chooser = RwSignal::new(false);
    let key = RwSignal::new(String::new());
    let base_url = RwSignal::new(String::new());
    let model = RwSignal::new(String::new());
    let selected_models = RwSignal::new(Vec::<String>::new());
    let available_models = RwSignal::new(Vec::<String>::new());
    let provider = RwSignal::new("openai".to_string());
    let busy = RwSignal::new(false);
    let pick = move |service: Service| {
        chooser.set(false);
        adding.set(Some(service));
        key.try_set(String::new());
        base_url.try_set(String::new());
        model.try_set(String::new());
        selected_models.try_set(Vec::new());
        available_models.try_set(Vec::new());
        provider.try_set("openai".to_string());
    };
    let close = move || {
        adding.set(None);
        chooser.set(false);
    };
    let chosen_name = move |service: Service| w.accounts.with_untracked(|l| free_name(l, service));
    let start_login = move || {
        let Some(service) = adding.get_untracked() else {
            return;
        };
        w.once(busy, async move {
            let chosen = chosen_name(service);
            if let Some(Answer::Account(a)) = w
                .ask(Ask::StartAccountLogin {
                    service,
                    name: chosen,
                })
                .await
            {
                w.hear(Event::Account(a));
                adding.try_set(None);
                chooser.try_set(false);
                w.say(t("Login gestart", "Login started"));
            }
        });
    };
    let save_key = move || {
        let Some(service) = adding.get_untracked() else {
            return;
        };
        w.once(busy, async move {
            let value = key.get_untracked().trim().to_string();
            if value.is_empty() {
                w.say(t("Vul een sleutel in.", "Enter a key."));
                return;
            }
            let address = base_url.get_untracked().trim().to_string();
            let which_model = model.get_untracked().trim().to_string();
            let chosen_models = selected_models.get_untracked();
            if service == Service::Qwen
                && (address.is_empty() || (which_model.is_empty() && chosen_models.is_empty()))
            {
                w.say(t(
                    "Vul voor Qwen een endpoint-URL en minstens een model in.",
                    "Enter an endpoint URL and at least one model for Qwen.",
                ));
                return;
            }
            let chosen = chosen_name(service);
            if let Some(Answer::Account(a)) = w
                .ask(Ask::AccountKey {
                    service,
                    name: chosen,
                    key: value,
                    base_url: address,
                    model: which_model,
                    models: chosen_models,
                    provider: provider.get_untracked(),
                })
                .await
            {
                let connected = a.status == AccountStatus::Connected;
                w.hear(Event::Account(a));
                adding.try_set(None);
                chooser.try_set(false);
                key.try_set(String::new());
                base_url.try_set(String::new());
                model.try_set(String::new());
                selected_models.try_set(Vec::new());
                available_models.try_set(Vec::new());
                if !connected {
                    w.say(t("Sleutel bewaard in de kluis", "Key kept in the vault"));
                }
            }
        });
    };
    // Without any account there is only one thing to do here, so the question is there at once.
    let choosing = Memo::new(move |_| {
        adding.get().is_none() && (chooser.get() || loaded.get() && w.accounts.with(Vec::is_empty))
    });
    let form = move || {
        let Some(service) = adding.get() else {
            return ().into_any();
        };
        view! {
            <div class="add-account">
                <h2>{t("{} koppelen", "Connect {}").replace("{}", service_title(service))}</h2>
                <div class="form">
                    {can_login(service).then(|| view! {
                        <p class="hint">{t("Je logt in met je eigen account bij deze AI. Smidvi laat zien welke pagina je opent.", "You sign in with your own account for this AI. Smidvi shows which page to open.")}</p>
                        <div class="row end">
                            <button type="button" class="main" disabled=move || busy.get() on:click=move |_| start_login()>{t("Inloggen", "Sign in")}</button>
                        </div>
                    })}
                    {(!can_login(service)).then(|| view! {
                        <p class="hint">{t("Qwen koppel je met een sleutel. Die maak je op de website van Qwen.", "Connect Qwen with a key. You make one on the Qwen website.")}</p>
                    })}
                    <details class="raw-login" open=!can_login(service)>
                        <summary class:hide=!can_login(service)>{t("Liever een sleutel gebruiken", "Use a key instead")}</summary>
                        <div class="form">
                            <label class="field"><span>{t("Sleutel (wordt nooit meer getoond)", "Key (never shown again)")}</span>
                                <input type="password" autocomplete="off" bind:value=key />
                            </label>
                            {(service == Service::Opencode).then(|| view! {
                                <label class="field"><span>{t("Aanbieder", "Provider")}</span>
                                    <select bind:value=provider>
                                        {PROVIDERS.iter().map(|(value, name)| view! { <option value=*value>{*name}</option> }).collect_view()}
                                    </select>
                                </label>
                            })}
                            {has_endpoint_config(service).then(|| endpoint_model_fields(
                                w,
                                service,
                                None,
                                key,
                                base_url,
                                model,
                                selected_models,
                                available_models,
                                busy,
                            ))}
                            <div class="row end"><button type="button" disabled=move || busy.get() on:click=move |_| save_key()>{t("Sleutel bewaren", "Save key")}</button></div>
                        </div>
                    </details>
                    <div class="row end"><button type="button" class="quiet" on:click=move |_| close()>{t("Annuleren", "Cancel")}</button></div>
                </div>
            </div>
        }.into_any()
    };
    view! {
        <Page title=t("AI-accounts", "AI accounts")>
            <div class="accounts-page">
                <p class="lead">{t("Hier koppel je de AI's die je agents gebruiken, zoals Claude of Codex. Een account is dus geen agent: je kiest het daarna bij een agent.", "Here you connect the AIs that your agents use, such as Claude or Codex. An account is not an agent: you choose it for an agent afterwards.")}</p>
                <Show when=move || !choosing.get() && adding.get().is_none()>
                    <Show when=move || any_connected.get() && w.agents.with(Vec::is_empty)>
                        <div class="accounts-next">
                            <h2>{t("Volgende stap: instellingen en uitleg", "Next step: settings and guide")}</h2>
                            <p>{t("Klaar met AI's koppelen? Open Instellingen voor taal, meldingen en korte uitleg over threads, kanalen en skills, of maak meteen je eerste agent.", "Done connecting AIs? Open Settings for language, notifications and a short guide to threads, channels and skills, or make your first agent right away.")}</p>
                            <div class="row end">
                                <Go to=Place::Settings class="button main">{t("Naar instellingen en uitleg", "Go to settings and guide")}</Go>
                                <Go to=Place::Agent(String::new()) class="button">{t("Nieuwe agent maken", "Make a new agent")}</Go>
                            </div>
                        </div>
                    </Show>
                    <div class="row end">
                        <button type="button" class=move || if any_connected.get() && w.agents.with(Vec::is_empty) { "" } else { "main" } on:click=move |_| chooser.set(true)>{t("AI koppelen", "Connect an AI")}</button>
                        <Show when=move || any_connected.get() && !w.agents.with(Vec::is_empty)>
                            <Go to=Place::Settings class="button">{t("Verder naar instellingen", "Continue to settings")}</Go>
                        </Show>
                    </div>
                </Show>
                <Show when=move || choosing.get()>
                    <div class="add-account">
                        <h2>{t("Welke AI wil je koppelen?", "Which AI do you want to connect?")}</h2>
                        <div class="row end service-pick">
                            {[Service::Claude, Service::Codex, Service::Antigravity, Service::Opencode, Service::Qwen]
                                .into_iter()
                                .map(|s| view! {
                                    <button type="button" on:click=move |_| pick(s)>{service_title(s)}</button>
                                }).collect_view()}
                            <Show when=move || chooser.get()>
                                <button type="button" class="quiet" on:click=move |_| close()>{t("Annuleren", "Cancel")}</button>
                            </Show>
                        </div>
                    </div>
                </Show>
                {form}
                <div class="list"><For each=move || w.accounts.get() key=|a| (a.id.clone(), a.name.clone(), a.status, a.detail.clone(), a.problem.clone(), a.note.clone(), a.generation, a.base_url.clone(), a.model.clone(), a.models.clone(), a.provider.clone()) let:a>
                    {account_row(w, a)}
                </For></div>
            </div>
        </Page>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_selection_keeps_default_within_limit() {
        let pool: Vec<_> = (0..110).map(|i| format!("m{i}")).collect();
        let capped = model_selection(&pool, "m109", 100);
        assert_eq!(capped.len(), 100);
        assert_eq!(capped[0], "m109");
        assert_eq!(model_selection(&pool, "m4", 12), pool[..12]);
        assert_eq!(model_selection(&pool, "custom", 12)[0], "custom");
    }

    #[test]
    fn only_https_links_and_real_codes_are_found() {
        assert_eq!(
            login_link("Open https://example.invalid/claude and paste"),
            Some("https://example.invalid/claude".into())
        );
        assert_eq!(login_link("Open http://example.invalid/code"), None);
        assert_eq!(login_link("javascript:alert(1)"), None);
        assert_eq!(
            login_code("Open https://example.invalid/code\nCode ABCD-1234").as_deref(),
            Some("ABCD-1234")
        );
        assert_eq!(
            login_code("Enter code: OPEN-1234").as_deref(),
            Some("OPEN-1234")
        );
        assert_eq!(login_code("Paste code here if prompted"), None);
    }

    fn brain(id: &str, name: &str) -> Brain {
        Brain {
            id: id.into(),
            name: name.into(),
            ..Default::default()
        }
    }

    fn account(id: &str, name: &str, service: Service, status: AccountStatus) -> Account {
        Account {
            id: id.into(),
            name: name.into(),
            service,
            status,
            ..Default::default()
        }
    }

    fn values(list: &[Choice]) -> Vec<&str> {
        list.iter().map(|c| c.value.as_str()).collect()
    }

    #[test]
    fn an_ai_and_its_login_are_one_choice() {
        let brains = [brain("claude", "Claude"), brain("codex", "Codex")];
        let accounts = [
            account("a1", "Werk", Service::Claude, AccountStatus::Connected),
            account("a2", "Claude 2", Service::Claude, AccountStatus::Connected),
            account("a3", "Stuk", Service::Claude, AccountStatus::Problem),
        ];
        let list = ai_choices(&brains, &accounts, false, "claude|a1");
        assert_eq!(
            values(&list),
            ["claude|a1", "claude|a2", "claude|pool", "codex|"]
        );
        assert_eq!(list[0].label, "Claude (Werk)");
        assert_eq!(list[1].label, "Claude 2");
        assert!(list[3].unlinked && !list[2].unlinked && !list[0].unlinked);
        // Connected accounts stay clean: no extra local login for the same AI.
        let full = ai_choices(&brains, &accounts, true, "claude|a1");
        assert!(!values(&full).contains(&"claude|local"));
        // Without any connected account there is one usable choice, not two.
        let empty = ai_choices(&brains, &[], true, "");
        assert_eq!(values(&empty), ["claude|local", "codex|local"]);
        let shielded = ai_choices(&brains, &[], false, "");
        assert_eq!(values(&shielded), ["claude|", "codex|"]);
        // A local login is visible while it is selected.
        assert!(
            values(&ai_choices(&brains, &accounts, true, "claude|local")).contains(&"claude|local")
        );
        // What an agent has now never disappears from the list.
        for now in ["claude|", "claude|a3", "claude|gone", "claude|local"] {
            assert!(values(&ai_choices(&brains, &accounts, false, now)).contains(&now));
        }
    }

    #[test]
    fn legacy_qwen_brain_and_repeated_names_are_cleaned_up() {
        let brains = [
            brain("qwen", "Qwen"),
            brain("qwen_token_plan", "Qwen Token Plan"),
            brain("antigravity", "Antigravity"),
        ];
        let accounts = [account(
            "g1",
            "Google Antigravity",
            Service::Antigravity,
            AccountStatus::Connected,
        )];
        let list = ai_choices(&brains, &accounts, true, "antigravity|g1");
        assert_eq!(
            values(&list),
            ["qwen|local", "antigravity|g1", "antigravity|pool"]
        );
        assert_eq!(list[1].label, "Google Antigravity");
    }

    #[test]
    fn a_choice_is_read_back_as_it_was_written() {
        for (account, local_login) in [(None, false), (None, true), (Some("a1".to_string()), false)]
        {
            let a = Agent {
                brain: "my|claude".into(),
                account: account.clone(),
                local_login,
                ..Default::default()
            };
            assert_eq!(
                Choice::read(&Choice::of(&a)),
                ("my|claude".into(), account, local_login)
            );
        }
    }

    #[test]
    fn a_new_agent_starts_with_an_ai_that_works() {
        let brains = [brain("claude", "Claude"), brain("codex", "Codex")];
        let accounts = [
            account("a1", "Stuk", Service::Claude, AccountStatus::Problem),
            account("a2", "Codex", Service::Codex, AccountStatus::Connected),
            account("a3", "Codex 2", Service::Codex, AccountStatus::Connected),
        ];
        let first = |wanted| first_choice(&brains, &accounts, wanted);
        assert_eq!(first("").as_deref(), Some("codex|a2"));
        assert_eq!(first("a3").as_deref(), Some("codex|a3"));
        assert_eq!(first("a1").as_deref(), Some("codex|a2"));
        assert_eq!(first_choice(&brains, &[], ""), None);
    }

    #[test]
    fn a_new_connected_account_triggers_the_next_step() {
        let connected = account("a1", "Claude", Service::Claude, AccountStatus::Connected);
        let second = account("a2", "Codex", Service::Codex, AccountStatus::Connected);
        let pending = account(
            "a3",
            "Antigravity",
            Service::Antigravity,
            AccountStatus::Pending,
        );
        assert_eq!(
            new_connections(&[], std::slice::from_ref(&connected)),
            vec!["a1".to_string()]
        );
        assert!(new_connections(&["a1".to_string()], std::slice::from_ref(&connected)).is_empty());
        assert!(new_connections(&[], std::slice::from_ref(&pending)).is_empty());
        assert!(should_open_settings(
            &[],
            std::slice::from_ref(&connected),
            true
        ));
        assert!(!should_open_settings(
            &[],
            std::slice::from_ref(&connected),
            false
        ));
        assert!(!should_open_settings(
            &["a1".to_string()],
            &[connected, second],
            true
        ));
    }

    #[test]
    fn a_new_account_gets_a_free_name() {
        let mut list = vec![];
        assert_eq!(free_name(&list, Service::Claude), "Claude");
        list.push(account(
            "a",
            "Claude",
            Service::Claude,
            AccountStatus::Connected,
        ));
        list.push(account(
            "b",
            "Claude 3",
            Service::Claude,
            AccountStatus::Connected,
        ));
        assert_eq!(free_name(&list, Service::Claude), "Claude 2");
        assert_eq!(free_name(&list, Service::Codex), "Codex");
    }
}
