//! Signing in another device with a short code, and the first steps in a new Smidvi.

use std::collections::HashSet;

use leptos::prelude::*;
use leptos::task::spawn_local;
use smidvi_shared::*;

use crate::accounts::first_choice;
use crate::parts::{Go, Icon, Page};
use crate::state::{Place, Smidvi, smidvi};
use crate::words::{self, t};

/// Whether this address only works on the computer itself.
fn only_here(host: &str) -> bool {
    let host = host.trim_matches(['[', ']']);
    host == "localhost" || host.ends_with(".localhost") || host == "::1" || host.starts_with("127.")
}

/// A code works only once, so it does not stay in the address or the history.
pub fn forget_link() {
    let place = window().location();
    if place
        .hash()
        .is_ok_and(|h| h.contains("pair=") || h.contains("code="))
    {
        let path = place.pathname().unwrap_or("/".into());
        let _ = window()
            .history()
            .and_then(|h| h.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&path)));
    }
}

/// The squares of a QR code as one path, with the quiet edge that scanners need.
fn squares(text: &str) -> Option<(i32, String)> {
    use qrcodegen::{QrCode, QrCodeEcc};
    const EDGE: i32 = 4;
    let code = QrCode::encode_text(text, QrCodeEcc::Medium).ok()?;
    let mut path = String::new();
    for y in 0..code.size() {
        for x in 0..code.size() {
            if code.get_module(x, y) {
                path.push_str(&format!("M{},{}h1v1h-1z", x + EDGE, y + EDGE));
            }
        }
    }
    Some((code.size() + 2 * EDGE, path))
}

async fn devices() -> Vec<Device> {
    match crate::line::ask(Ask::Devices).await {
        Ok(Answer::Devices(l)) => l,
        _ => Vec::new(),
    }
}

/// How often the page looks whether the new device is in.
const LOOK: u32 = 2_500;

#[component]
pub fn PairPage() -> impl IntoView {
    let w = smidvi();
    let place = window().location();
    // Opened on the computer itself, the address in the browser is of no use to a phone.
    let local = only_here(&place.hostname().unwrap_or_default());
    let near = w.about.with_untracked(|a| a.near.clone());
    let here = local && near.is_empty();
    let origin = StoredValue::new(if local {
        near
    } else {
        place.origin().unwrap_or_default()
    });
    let code = RwSignal::new(None::<Pairing>);
    let joined = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let make = move || {
        w.once(busy, async move {
            let known: HashSet<String> = devices().await.into_iter().map(|d| d.id).collect();
            let Some(Answer::Pairing(p)) = w.ask(Ask::Pair).await else {
                return;
            };
            joined.try_set(String::new());
            code.try_set(Some(p.clone()));
            spawn_local(async move {
                loop {
                    gloo_timers::future::TimeoutFuture::new(LOOK).await;
                    // Closed, or there is a newer code.
                    if code.try_get_untracked().flatten().as_ref() != Some(&p) {
                        return;
                    }
                    if let Some(new) = devices().await.into_iter().find(|d| !known.contains(&d.id))
                    {
                        joined.try_set(new.name);
                        code.try_set(None);
                        return;
                    }
                    if words::now() >= p.until {
                        code.try_set(None);
                        w.say(t(
                            "De koppelcode is verlopen.",
                            "The pairing code has expired.",
                        ));
                        return;
                    }
                }
            });
        })
    };
    let shown = move |p: Pairing| {
        let link = format!("{}/#pair={}", origin.get_value(), p.code);
        let (copy_link, copy_code) = (link.clone(), p.code.clone());
        view! {
            {squares(&link).map(|(size, path)| view! {
                <svg class="qr" viewBox=format!("0 0 {size} {size}") role="img" aria-label=t("QR-code om te koppelen", "QR code to pair") shape-rendering="crispEdges">
                    <rect width=size height=size fill="#fff" /><path d=path fill="#000" />
                </svg>
            })}
            <ol class="how">
                <li>{t("Telefoon: scan de QR-code met de camera en open de link.", "Phone: scan the QR code with the camera and open the link.")}</li>
                <li>{t("Desktop-app: kies \"Ik heb al een adres\" en plak de koppellink.", "Desktop app: choose \"I have an address\" and paste the pairing link.")}</li>
                <li>{t("Andere browser: open het adres hieronder, kies \"Koppelcode gebruiken\" en typ de code.", "Another browser: open the address below, choose \"Use a pairing code\" and type the code.")}</li>
            </ol>
            <div class="login-code"><span>{t("Adres", "Address")}</span><b class="address">{origin.get_value()}</b></div>
            <div class="login-code">
                <span>{t("Code", "Code")}</span><code>{p.code}</code>
                <button type="button" on:click=move |_| { crate::message::copy(&copy_code); w.say(t("Gekopieerd", "Copied")); }>{t("Kopieer code", "Copy code")}</button>
                <button type="button" class="main" on:click=move |_| { crate::message::copy(&copy_link); w.say(t("Gekopieerd", "Copied")); }>{t("Kopieer koppellink", "Copy pairing link")}</button>
            </div>
            <p class="hint">{format!("{} {}. {}", t("Werkt één keer, tot", "Works once, until"), words::clock(p.until), t("Deel de code met niemand: wie hem gebruikt, is ingelogd als jij.", "Do not share the code: whoever uses it is signed in as you."))}</p>
        }
    };
    view! {
        <Page title=t("Apparaat koppelen", "Pair a device") back=Place::Settings>
            {if here {
                view! {
                    <p class="lead">{t(
                        "Deze Smidvi draait alleen op deze computer. Andere apparaten kunnen er niet bij, en dat is veilig zo.",
                        "This Smidvi only runs on this computer. Other devices cannot reach it, which keeps it safe.",
                    )}</p>
                    {crate::pages::in_desktop().then(|| view! {
                        <p>{t(
                            "Wil je Smidvi thuis ook op je telefoon of een andere computer gebruiken? Kies \"Verbinding wijzigen\", vink \"Ook voor andere apparaten in mijn thuisnetwerk\" aan en start Smidvi opnieuw.",
                            "Do you want to use Smidvi at home on your phone or another computer too? Choose \"Change connection\", tick \"Also for other devices in my home network\" and start Smidvi again.",
                        )}</p>
                        <div class="row"><button type="button" class="main" on:click=move |_| crate::pages::desktop_action("wizard")>{t("Verbinding wijzigen...", "Change connection...")}</button></div>
                    })}
                    <p>{t(
                        "Wil je er overal bij, ook buitenshuis? Installeer Smidvi dan als server met een eigen webadres. Je leest hoe in de installatie-uitleg.",
                        "Do you want to reach it from anywhere, also away from home? Then install Smidvi as a server with its own web address. The installation guide explains how.",
                    )}</p>
                    <a class="button" href="https://github.com/Muirvik/smidvi#readme" target="_blank" rel="noopener noreferrer">{t("Installatie-uitleg openen", "Open the installation guide")}</a>
                }.into_any()
            } else {
                view! {
                    <p class="lead">{t(
                        "Log in op je telefoon of een andere computer zonder je wachtwoord te typen.",
                        "Sign in on your phone or another computer without typing your password.",
                    )}</p>
                    <p class="ok" role="status">{move || joined.with(|n| if n.is_empty() { String::new() } else { format!("{} {n}", t("Gekoppeld:", "Paired:")) })}</p>
                    {move || code.get().map(shown)}
                    <button type="button" class:main=move || code.with(Option::is_none) disabled=busy on:click=move |_| make()>{move || if code.with(Option::is_none) { t("Maak een koppelcode", "Make a pairing code") } else { t("Nieuwe code", "New code") }}</button>
                }.into_any()
            }}
        </Page>
    }
}

/// Whether an account is there that an agent can use.
fn linked(w: Smidvi) -> bool {
    w.brains.with(|b| {
        w.accounts.with(|a| {
            first_choice(b, a, "").is_some() || b.iter().any(|b| Service::of_brain(&b.id).is_none())
        })
    })
}

/// What to do in a Smidvi without agents.
#[component]
pub fn FirstSteps() -> impl IntoView {
    let w = smidvi();
    let linked = Memo::new(move |_| linked(w));
    let full = move || w.rights.get() == RightsMode::Full && !w.about.with(|a| a.container);
    view! {
        <h1>{format!("{} {}", t("Welkom bij", "Welcome to"), crate::brand::name())}</h1>
        <p>{move || if linked.get() {
            t("Je AI is gekoppeld. Controleer je instellingen en maak daarna je eerste agent.", "Your AI is connected. Check your settings and then create your first agent.")
        } else {
            t("Een agent is je AI-assistent. Kies eerst de AI die je wilt gebruiken.", "An agent is your AI assistant. First choose which AI to use.")
        }}</p>
        <ol class="begin">
            <li class:done=linked>
                <span class="mark" aria-hidden="true">{move || if linked.get() { view! { <Icon name="check" /> }.into_any() } else { "1".into_any() }}</span>
                <div>
                    <b>{t("Koppel een AI", "Connect an AI")}</b>
                    <small>{move || if linked.get() {
                        t("Er is een AI beschikbaar. Ga verder met stap 2.", "An AI is available. Continue to step 2.")
                    } else if full() {
                        t("Log in met je Claude-, ChatGPT- of Google-account, of vul een sleutel in. Werkt zo'n programma al op deze computer? Ga dan meteen naar stap 2.", "Sign in with your Claude, ChatGPT or Google account, or enter a key. Does such a program already work on this computer? Then go straight to step 2.")
                    } else {
                        t("Log in met je Claude-, ChatGPT- of Google-account, of vul een sleutel in.", "Sign in with your Claude, ChatGPT or Google account, or enter a key.")
                    }}</small>
                </div>
                <Go to=Place::Accounts class=Signal::derive(move || if linked.get() { "button".to_string() } else { "button main".to_string() })>{t("AI koppelen", "Connect AI")}</Go>
            </li>
            <li>
                <span class="mark" aria-hidden="true">"2"</span>
                <div>
                    <b>{t("Bekijk je instellingen en uitleg", "Check your settings and guide")}</b>
                    <small>{t("Stel taal, meldingen en voorkeuren in en lees kort hoe threads, kanalen, skills en routines werken.", "Set language, notifications and preferences and read how threads, channels, skills and routines work.")}</small>
                </div>
                <Go to=Place::Settings class=Signal::derive(move || if linked.get() { "button main".to_string() } else { "button".to_string() })>{t("Instellingen", "Settings")}</Go>
            </li>
            <li>
                <span class="mark" aria-hidden="true">"3"</span>
                <div>
                    <b>{t("Maak je eerste agent", "Make your first agent")}</b>
                    <small>{t("Geef je assistent een naam, kies de AI en sla je keuze op.", "Name your assistant, choose the AI and save your choice.")}</small>
                </div>
                <Go to=Place::Agent(String::new()) class="button">{t("Nieuwe agent", "New agent")}</Go>
            </li>
            <li>
                <span class="mark" aria-hidden="true">"4"</span>
                <div>
                    <b>{t("Koppel je telefoon of andere computer", "Pair your phone or another computer")}</b>
                    <small>{t("Optioneel. Deel de koppelcode met niemand.", "Optional. Keep the pairing code private.")}</small>
                </div>
                <Go to=Place::Pair class="button">{t("Koppelen", "Pair")}</Go>
            </li>
        </ol>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_addresses_only_work_here() {
        for host in ["localhost", "127.0.0.1", "[::1]", "smidvi.localhost"] {
            assert!(only_here(host), "{host}");
        }
        for host in [
            "smidvi.example.com",
            "192.168.1.20",
            "localhost.example.com",
        ] {
            assert!(!only_here(host), "{host}");
        }
    }

    #[test]
    fn a_link_becomes_squares() {
        let (size, path) = squares("https://smidvi.example.com/#pair=ABCD-2345").unwrap();
        assert!(size > 29 && path.starts_with("M4,4h1"));
    }
}
