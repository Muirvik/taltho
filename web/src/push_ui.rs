//! Phone notification settings: explains the iPhone Home Screen step and talks to the push helper.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use smidvi_shared::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

use crate::state::smidvi;
use crate::words::{self, t};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PushInfo {
    pub ios: bool,
    pub standalone: bool,
    pub supported: bool,
    pub browser_supported: bool,
    pub secure: bool,
    pub permission: String,
}

fn helper() -> Option<JsValue> {
    js_sys::Reflect::get(&window().into(), &JsValue::from_str("__smidviPush")).ok()
}

fn helper_fn(name: &str) -> Option<(JsValue, js_sys::Function)> {
    let obj = helper()?;
    let value = js_sys::Reflect::get(&obj, &JsValue::from_str(name)).ok()?;
    let fun = value.dyn_into::<js_sys::Function>().ok()?;
    Some((obj, fun))
}

fn parse_answer(value: JsValue) -> Option<serde_json::Value> {
    let text = value.as_string()?;
    serde_json::from_str(&text).ok()
}

pub fn push_info() -> PushInfo {
    helper_fn("info")
        .and_then(|(obj, fun)| fun.call0(&obj).ok())
        .and_then(parse_answer)
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

pub fn push_warm() {
    if let Some((obj, fun)) = helper_fn("warm") {
        let _ = fun.call0(&obj);
    }
}

pub async fn push_unsubscribe_browser() {
    if let Some((obj, fun)) = helper_fn("unsubscribe")
        && let Ok(value) = fun.call0(&obj)
        && let Ok(promise) = value.dyn_into::<js_sys::Promise>()
    {
        let _ = JsFuture::from(promise).await;
    }
}

async fn push_call(name: &str, arg: &str) -> Option<serde_json::Value> {
    let (obj, fun) = helper_fn(name)?;
    let value = fun.call1(&obj, &JsValue::from_str(arg)).ok()?;
    let promise = value.dyn_into::<js_sys::Promise>().ok()?;
    let answer = JsFuture::from(promise).await.ok()?;
    parse_answer(answer)
}

fn push_problem(why: &str) -> String {
    match why {
        "" | "failed" | "bad_subscription" => t(
            "Meldingen aanzetten lukte niet. Probeer het opnieuw.",
            "Could not turn on notifications. Try again.",
        )
        .to_string(),
        "denied" => t(
            "Je browser heeft meldingen geweigerd. Zet ze aan bij de instellingen van je browser en probeer opnieuw.",
            "Your browser refused notifications. Turn them on in your browser settings and try again.",
        )
        .to_string(),
        "unsupported" => t(
            "Deze browser ondersteunt geen meldingen van websites.",
            "This browser does not support website notifications.",
        )
        .to_string(),
        other => words::fault(&Fault::Other(other.to_string())),
    }
}

#[component]
pub fn PushSettings() -> impl IntoView {
    let w = smidvi();
    let info = RwSignal::new(push_info());
    let problem = RwSignal::new(String::new());
    let result = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let testing = RwSignal::new(false);

    Effect::new(move || {
        if w.online.get() {
            info.try_set(push_info());
            push_warm();
        }
    });

    let enable = move || {
        w.once(busy, async move {
            problem.try_set(String::new());
            result.try_set(String::new());
            let key = w.push.with_untracked(|p| p.public_key.clone());
            if key.is_empty() {
                problem.try_set(words::fault(&Fault::Other(
                    w.push.with_untracked(|p| p.problem.clone()),
                )));
                return;
            }
            match push_call("subscribe", &key).await {
                Some(v) if v["ok"] == true => {
                    let endpoint = v["endpoint"].as_str().unwrap_or("").to_string();
                    let p256dh = v["p256dh"].as_str().unwrap_or("").to_string();
                    let auth = v["auth"].as_str().unwrap_or("").to_string();
                    let lang = words::language();
                    if let Some(Answer::PushState(p)) = w
                        .ask(Ask::PushSubscribe {
                            endpoint,
                            p256dh,
                            auth,
                            lang: lang.into(),
                        })
                        .await
                    {
                        w.push.try_set(p);
                        w.say(t("Meldingen staan aan", "Notifications are on"));
                    }
                }
                Some(v) => {
                    let why = v["problem"].as_str().unwrap_or("failed");
                    problem.try_set(push_problem(why));
                }
                None => {
                    problem.try_set(push_problem("failed"));
                }
            }
            info.try_set(push_info());
        });
    };
    let change_enabled = move |e: leptos::ev::Event| {
        let on = event_target_checked(&e);
        problem.try_set(String::new());
        result.try_set(String::new());
        spawn_local(async move {
            if let Some(Answer::PushState(p)) = w.ask(Ask::SetPushEnabled { on }).await {
                w.push.try_set(p);
            }
        });
    };
    let change_text = move |e: leptos::ev::Event| {
        let on = event_target_checked(&e);
        spawn_local(async move {
            if let Some(Answer::PushState(p)) = w.ask(Ask::SetNotifyText { on }).await {
                w.push.try_set(p);
            }
        });
    };
    let send_test = move || {
        if testing.get_untracked() {
            return;
        }
        testing.set(true);
        result.try_set(String::new());
        problem.try_set(String::new());
        spawn_local(async move {
            if let Some(Answer::PushResult(r)) = w.ask(Ask::TestPush).await {
                if r.ok {
                    result.try_set(t("Testmelding verstuurd.", "Test notification sent.").into());
                } else {
                    problem.try_set(format!(
                        "{} {}",
                        t(
                            "De testmelding is niet verstuurd.",
                            "The test notification was not sent."
                        ),
                        words::fault(&Fault::Other(r.problem))
                    ));
                    // An expired subscription is gone now, so show the button to turn it on again.
                    if let Some(Answer::PushState(p)) = w.ask(Ask::PushState).await {
                        w.push.try_set(p);
                    }
                }
            }
            testing.try_set(false);
        });
    };
    let forget = move || {
        w.once(busy, async move {
            push_unsubscribe_browser().await;
            if let Some(Answer::PushState(p)) = w.ask(Ask::PushUnsubscribe).await {
                w.push.try_set(p);
                w.say(t(
                    "Meldingen staan uit op dit toestel",
                    "Notifications are off on this device",
                ));
            }
            info.try_set(push_info());
        });
    };

    let iphone_steps = move || {
        view! {
            <div class="push-steps">
                <p>{t("Op de iPhone werken meldingen alleen als Smidvi op je beginscherm staat (iOS 16.4 of nieuwer).", "On iPhone notifications only work when Smidvi is on your Home Screen (iOS 16.4 or newer).")}</p>
                <ol>
                    <li>{t("Open deze site in Safari.", "Open this site in Safari.")}</li>
                    <li>{t("Tik op het deelpictogram: het vierkant met het pijltje omhoog.", "Tap the Share icon: the square with the arrow up.")}</li>
                    <li>{t("Kies \"Zet op beginscherm\".", "Choose \"Add to Home Screen\".")}</li>
                    <li>{t("Open Smidvi vanaf je beginscherm en zet meldingen daar aan.", "Open Smidvi from your Home Screen and turn notifications on there.")}</li>
                </ol>
            </div>
        }
    };

    view! {
        <h2>{t("Meldingen op je telefoon", "Phone notifications")}</h2>
        <div class="form push-settings">
            <p class="hint">{t("Je krijgt een melding als een agent antwoordt, iets vraagt of als een beurt of routine mislukt. Staat een gesprek zichtbaar open, dan krijg je daar geen melding van.", "You get a notification when an agent answers, asks something, or when a turn or routine fails. When a chat is visibly open, you do not get a notification for it.")}</p>
            {move || {
                let i = info.get();
                if !i.secure {
                    view! { <p class="hint">{t("Meldingen werken alleen via een beveiligde https-verbinding.", "Notifications only work over a secure https connection.")}</p> }.into_any()
                } else if i.ios && !i.standalone {
                    iphone_steps().into_any()
                } else if !i.supported {
                    let why = if i.ios {
                        t("Deze iPhone of deze iOS-versie kan nog geen meldingen van websites ontvangen. Werk iOS bij naar 16.4 of nieuwer en open Smidvi vanaf het beginscherm.", "This iPhone or iOS version cannot receive website notifications yet. Update iOS to 16.4 or newer and open Smidvi from the Home Screen.").to_string()
                    } else if !i.browser_supported {
                        t("Deze browser ondersteunt geen meldingen van websites. Gebruik een recente Chrome, Edge, Firefox of Safari, of zet Smidvi op je telefoon op het beginscherm.", "This browser does not support website notifications. Use a recent Chrome, Edge, Firefox or Safari, or add Smidvi to your phone's Home Screen.").to_string()
                    } else {
                        t("Meldingen werken hier niet. Open Smidvi via https.", "Notifications do not work here. Open Smidvi over https.").to_string()
                    };
                    view! { <p class="hint">{why}</p> }.into_any()
                } else if i.permission == "denied" {
                    view! { <p class="hint">{t("Je browser heeft meldingen voor deze site uitgezet. Zet ze aan bij de site-instellingen van je browser en probeer het opnieuw.", "Your browser has turned notifications off for this site. Allow them in your browser's site settings and try again.")}</p> }.into_any()
                } else if w.push.with(|p| p.subscribed) {
                    let enabled = move || w.push.with(|p| p.enabled);
                    view! {
                        <label class="switch">
                            <span>{t("Meldingen op dit toestel", "Notifications on this device")}<small>{move || if enabled() { t("Je krijgt meldingen van Smidvi op dit toestel.", "You get notifications from Smidvi on this device.") } else { t("Uit: je krijgt geen meldingen op dit toestel.", "Off: you get no notifications on this device.") }}</small></span>
                            <input type="checkbox" role="switch" prop:checked=enabled on:change=change_enabled />
                        </label>
                        <div class="row end">
                            <button type="button" disabled=move || testing.get() || !enabled() on:click=move |_| send_test()>
                                {move || if testing.get() { t("Bezig...", "Sending...") } else { t("Testmelding sturen", "Send test notification") }}
                            </button>
                            <button type="button" class="quiet" disabled=move || busy.get() on:click=move |_| forget()>
                                {t("Abonnement verwijderen", "Remove subscription")}
                            </button>
                        </div>
                    }.into_any()
                } else {
                    let can = move || !busy.get() && w.push.with(|p| p.problem.is_empty());
                    view! {
                        <p class="hint">{move || if w.push.with(|p| p.problem.is_empty()) {
                            t("Zet meldingen aan om op dit toestel een bericht te krijgen als een agent klaar is of iets vraagt.", "Turn on notifications to get a message on this device when an agent is done or asks something.").to_string()
                        } else {
                            format!("{} {}", t("Meldingen zijn nog niet ingesteld:", "Notifications are not set up yet:"), words::fault(&Fault::Other(w.push.with(|p| p.problem.clone()))))
                        }}</p>
                        <div class="row end">
                            <button type="button" class="main" disabled=move || !can() on:click=move |_| enable()>
                                {move || if busy.get() { t("Bezig...", "Working...") } else { t("Meldingen aanzetten", "Turn on notifications") }}
                            </button>
                        </div>
                    }.into_any()
                }
            }}
            <Show when=move || !w.member()>
            <label class="switch">
                <span>{t("Tekst van het antwoord in meldingen", "Answer text in notifications")}<small>{t("Staat dit uit, dan noemt de melding alleen de naam van de agent en wat er is.", "When off, the notification only names the agent and what happened.")}</small></span>
                <input type="checkbox" role="switch" prop:checked=move || w.push.with(|p| p.notify_text) on:change=change_text />
            </label>
            </Show>
            <p class="error" class:hidden=move || problem.with(String::is_empty) role="status">{move || problem.get()}</p>
            <p class="hint" class:hidden=move || result.with(String::is_empty) role="status">{move || result.get()}</p>
        </div>
    }
}
