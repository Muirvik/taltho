//! The pages beside the chats: making agents, channels and routines, and the settings.

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::wasm_bindgen::JsCast;
use smidvi_shared::*;

use crate::accounts::{Choice, ai_choices, first_choice};
use crate::chat::new_id;
use crate::face::{COLORS, Face, SHAPES, WARDROBE, color, tint, worn};
use crate::line;
use crate::parts::{Go, Icon, Page, Settings, Sure};
use crate::push_ui::{PushSettings, push_unsubscribe_browser};
use crate::state::{Place, smidvi};
use crate::words::{self, t};

pub fn known_brain(brains: &[Brain], id: &str) -> bool {
    !id.is_empty() && brains.iter().any(|b| b.id == id)
}

/// The arrow keys walk through a group of choices. Gives the next one and moves the focus there.
fn walk(e: &leptos::ev::KeyboardEvent, at: usize, many: usize) -> Option<usize> {
    let step = match e.key().as_str() {
        "ArrowRight" | "ArrowDown" => 1,
        "ArrowLeft" | "ArrowUp" => many - 1,
        _ => return None,
    };
    e.prevent_default();
    let next = (at + step) % many;
    if let Some(b) = e
        .current_target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        .and_then(|g| g.children().item(next as u32))
        .and_then(|b| b.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = b.focus();
    }
    Some(next)
}

/// Who the agent is: a character to start from, its own voice, and how it deals with you.
#[component]
fn Character(a: RwSignal<Agent>) -> impl IntoView {
    // A saved voice is user content. Recognise every translation without rewriting it.
    let own = move |p: &Persona| {
        !p.voice.trim().is_empty() && !STARTERS.iter().any(|s| words::starter_matches(s, &p.voice))
    };
    // A text of your own is never lost by looking at another character.
    let before = RwSignal::new(None::<Persona>);
    let pick = move |p: Persona| {
        let now = a.with_untracked(|a| a.persona.clone());
        if own(&now) {
            before.set(Some(now));
        }
        a.update(|a| a.persona = p);
    };
    let chosen = Memo::new(move |_| {
        a.with(|a| {
            STARTERS
                .iter()
                .position(|s| words::starter_matches(s, &a.persona.voice))
        })
    });
    let plain = Memo::new(move |_| a.with(|a| a.persona == Persona::default()));
    view! {
        <fieldset class="character">
            <legend>{t("Karakter", "Character")}</legend>
            <p class="hint">{t(
                "Geef je agent een eigen stem. Kies een begin en schrijf erin wat je wilt. Rechten en veiligheid veranderen er niet door.",
                "Give your agent a voice of its own. Pick a start and write in it what you like. It does not change permissions or safety."
            )}</p>
            <div class="starters">
                <button type="button" aria-pressed=move || plain.get().to_string() on:click=move |_| pick(Persona::default())>
                    <b>{t("Neutraal", "Neutral")}</b><small>{t("Geen eigen karakter, zoals het altijd was.", "No character of its own, as it always was.")}</small>
                </button>
                {STARTERS.iter().enumerate().map(|(i, s)| view! {
                    <button type="button" aria-pressed=move || (chosen.get() == Some(i)).to_string() on:click=move |_| pick(s.persona(t))>
                        <b>{t(s.nl, s.en)}</b><small>{t(s.says_nl, s.says_en)}</small>
                    </button>
                }).collect_view()}
            </div>
            <Show when=move || before.with(Option::is_some)>
                <button type="button" class="quiet" on:click=move |_| if let Some(p) = before.get_untracked() { before.set(None); a.update(|a| a.persona = p) }>{t("Mijn eigen tekst terugzetten", "Bring back my own text")}</button>
            </Show>
            <label class="field"><span>{t("Stem en karakter", "Voice and character")}</span>
                <textarea rows="5" maxlength="6000" placeholder=t("Hoe praat deze agent, waar geeft die om, en wat vindt die vreselijk?", "How does this agent talk, what does it care about, and what can it not stand?")
                    prop:value=move || a.with(|a| a.persona.voice.clone()) on:input=move |e| a.update(|a| a.persona.voice = event_target_value(&e))></textarea>
            </label>
            <label class="field"><span>{t("Humor", "Humour")}</span>
                <select on:change=move |e| a.update(|a| a.persona.humor = match event_target_value(&e).as_str() { "some" => Humor::Some, "lots" => Humor::Lots, _ => Humor::None })>
                    {[(Humor::None, "none", t("Geen", "None")), (Humor::Some, "some", t("Af en toe", "Now and then")), (Humor::Lots, "lots", t("Vaak", "Often"))].map(|(h, value, name)| view! {
                        <option value=value prop:selected=move || a.with(|a| a.persona.humor == h)>{name}</option>
                    }).collect_view()}
                </select>
                <small class="hint">{t("Bij verlies van gegevens, storingen of zorgen blijven grappen altijd weg.", "Jokes always stay out when data is lost, something is down or you are worried.")}</small>
            </label>
            <label class="switch">
                <span>{t("Spreekt tegen", "Speaks up")}<small>{t("Zegt het als die het oneens is, met een reden en een ander voorstel. Jij beslist.", "Says so when it disagrees, with a reason and another proposal. You decide.")}</small></span>
                <input type="checkbox" role="switch" prop:checked=move || a.with(|a| a.persona.candid) on:change=move |e| a.update(|a| a.persona.candid = event_target_checked(&e)) />
            </label>
            <label class="switch">
                <span>{t("Groeit met je mee", "Grows with you")}<small>{t("Onthoudt zelf besluiten, correcties en blijvende voorkeuren. Je ziet en wist ze onder Geheugen.", "Remembers decisions, corrections and lasting preferences by itself. See and erase them under Memory.")}</small></span>
                <input type="checkbox" role="switch" prop:checked=move || a.with(|a| a.persona.grow) on:change=move |e| a.update(|a| a.persona.grow = event_target_checked(&e)) />
            </label>
        </fieldset>
    }
}

#[component]
pub fn AgentPage(id: String) -> impl IntoView {
    let w = smidvi();
    let new = id.is_empty();
    let start_parent = if new {
        w.begin_parent
            .try_update(std::mem::take)
            .unwrap_or_default()
    } else {
        String::new()
    };
    let Some(start) = (if new {
        let brain = w
            .brains
            .with_untracked(|b| b.first().map(|b| b.id.clone()).unwrap_or_default());
        // The id only picks the face, until the server gives the real one.
        Some(Agent {
            brain,
            parent: (!start_parent.is_empty()).then_some(start_parent),
            ..Default::default()
        })
    } else {
        untrack(|| w.agent(&id))
    }) else {
        return view! { <Gone /> }.into_any();
    };
    let look = StoredValue::new(new_id());
    let a = RwSignal::new(start);
    let name_input = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if new && let Some(input) = name_input.get() {
            let _ = input.focus();
        }
    });
    let saving = RwSignal::new(false);
    let computer = RwSignal::new(None::<Computer>);
    let box_busy = RwSignal::new(false);
    let aid = StoredValue::new(id.clone());
    let refresh_box = move || {
        let agent = aid.get_value();
        if agent.is_empty() || box_busy.get_untracked() {
            return;
        }
        box_busy.set(true);
        spawn_local(async move {
            if let Some(Answer::Computer(c)) = w.ask(Ask::Computer { agent }).await {
                computer.try_set(Some(c));
            }
            box_busy.try_set(false);
        });
    };
    let restart_box = move || {
        let agent = aid.get_value();
        if agent.is_empty() || box_busy.get_untracked() {
            return;
        }
        box_busy.set(true);
        spawn_local(async move {
            if let Some(Answer::Computer(c)) = w.ask(Ask::BoxRestart { agent }).await {
                computer.try_set(Some(c));
                w.say(t("Opnieuw gestart", "Restarted"));
            }
            box_busy.try_set(false);
        });
    };
    let clear_box = move || {
        let agent = aid.get_value();
        if agent.is_empty() || box_busy.get_untracked() {
            return;
        }
        box_busy.set(true);
        spawn_local(async move {
            if let Some(Answer::Computer(c)) = w.ask(Ask::BoxClear { agent }).await {
                computer.try_set(Some(c));
                w.say(t("Leeggemaakt", "Emptied"));
            }
            box_busy.try_set(false);
        });
    };
    // What this agent works with, as it is filled in now.
    let full =
        move || w.rights.get() == RightsMode::Full && (!w.per_agent.get() || a.with(|a| a.full));
    Effect::new(move |_| {
        if w.online.get() && (w.rights.get() == RightsMode::Shielded || w.per_agent.get()) {
            refresh_box();
        }
    });
    let shown = Signal::derive(move || {
        let mut a = a.get();
        if a.id.is_empty() {
            a.id = look.get_value();
        }
        a
    });
    let chat_of = move |id: &str| {
        w.chats
            .with_untracked(|l| {
                l.iter()
                    .find(|c| {
                        c.kind == ChatKind::Direct && c.members.first().is_some_and(|m| m == id)
                    })
                    .map(|c| Place::Chat(c.id.clone()))
            })
            .unwrap_or(Place::Home)
    };
    let save = move || {
        w.once(saving, async move {
            let mut asked = a.get_untracked();
            // The colour on the screen is the one that you get.
            asked.color = shown.with_untracked(color);
            if let Some(Answer::Agent(saved)) = w.ask(Ask::SaveAgent(asked)).await {
                if let Some(parent_id) = saved.parent {
                    w.say(t("Sub-agent bewaard", "Sub-agent saved"));
                    w.go(Place::Agent(parent_id));
                } else {
                    w.go(chat_of(&saved.id));
                }
            }
        });
    };
    let turn = move |e: leptos::ev::KeyboardEvent| {
        let now = shown.with_untracked(color);
        let at = COLORS.iter().position(|c| c.0 == now).unwrap_or(0);
        if let Some(next) = walk(&e, at, COLORS.len()) {
            a.update(|a| a.color = COLORS[next].0.into());
        }
    };
    let dress = move |e: leptos::ev::KeyboardEvent| {
        let now = a.with_untracked(worn);
        let at = WARDROBE.iter().position(|c| (c.0, c.1) == now).unwrap_or(0);
        if let Some(next) = walk(&e, at, WARDROBE.len()) {
            a.update(|a| (a.accessory, a.hat) = (WARDROBE[next].0, WARDROBE[next].1));
        }
    };
    // Automatic first, then every figure by name.
    let figures: Vec<(Figure, &str, &str)> =
        std::iter::once((Figure::Auto, "Automatisch", "Automatic"))
            .chain(SHAPES.iter().map(|s| (s.figure, s.nl, s.en)))
            .collect();
    let figures = StoredValue::new(figures);
    let shape_it = move |e: leptos::ev::KeyboardEvent| {
        let now = a.with_untracked(|a| a.figure);
        figures.with_value(|all| {
            let at = all.iter().position(|c| c.0 == now).unwrap_or(0);
            if let Some(next) = walk(&e, at, all.len()) {
                a.update(|a| a.figure = all[next].0);
            }
        });
    };
    let has_brain = Memo::new(move |_| w.brains.with(|l| a.with(|a| known_brain(l, &a.brain))));
    // One choice for the AI and the login it uses, so nobody has to pick the same thing twice.
    let choice = Memo::new(move |_| a.with(Choice::of));
    let choices = Memo::new(move |_| {
        w.brains
            .with(|b| w.accounts.with(|l| ai_choices(b, l, full(), &choice.get())))
    });
    let touched = StoredValue::new(false);
    let take = move |value: &str| {
        let (brain, account, local_login) = Choice::read(value);
        a.update(|a| {
            // Another login of the same AI keeps the chosen model.
            if a.brain != brain {
                a.options.clear();
            }
            (a.brain, a.account, a.local_login) = (brain, account, local_login);
        });
    };
    let choose = move |value: String| {
        touched.set_value(true);
        take(&value);
    };
    // A new agent starts with an AI that works. The accounts can come in after the page.
    let wanted = StoredValue::new(if new {
        w.begin_with.try_update(std::mem::take).unwrap_or_default()
    } else {
        String::new()
    });
    Effect::new(move |_| {
        if !new || touched.get_value() {
            return;
        }
        let preferred = w.agent_defaults.with(|v| v.0.clone());
        let first = w.brains.with(|b| {
            w.accounts.with(|l| {
                let wanted = wanted.get_value();
                // Never opt into this computer's credentials on behalf of the owner.
                if wanted.is_empty()
                    && !preferred.is_empty()
                    && let Some(c) = ai_choices(b, l, false, "")
                        .into_iter()
                        .find(|c| !c.unlinked && Choice::read(&c.value).0 == preferred)
                {
                    return Some(c.value);
                }
                first_choice(b, l, &wanted)
            })
        });
        if let Some(value) = first
            && new
            && !touched.get_value()
        {
            take(&value);
        }
    });
    let has_children = Memo::new(move |_| {
        !new && w.agents.with(|l| {
            l.iter()
                .any(|other| other.parent.as_deref() == Some(aid.get_value().as_str()))
        })
    });
    let parent_options = Memo::new(move |_| {
        let current = aid.get_value();
        w.agents.with(|l| {
            l.iter()
                .filter(|other| other.parent.is_none() && other.id != current)
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let add_fallback = move |_| {
        let current_choice = choice.get_untracked();
        let list = choices.get_untracked();
        let picked = list
            .iter()
            .find(|c| !c.unlinked && c.value != current_choice)
            .or_else(|| list.iter().find(|c| !c.unlinked))
            .or_else(|| list.first())
            .map(|c| c.value.clone())
            .unwrap_or_default();
        let (brain, account, local_login) = Choice::read(&picked);
        a.update(|agent| {
            if agent.fallbacks.len() < 8 {
                agent.fallbacks.push(AgentModel {
                    brain,
                    options: Options::new(),
                    account,
                    local_login,
                });
            }
        });
    };
    let back = if let Some(pid) = a.with_untracked(|x| x.parent.clone()) {
        Place::Agent(pid)
    } else if new {
        Place::Home
    } else {
        chat_of(&id)
    };
    let page_title = Signal::derive(move || {
        let is_sub = a.with(|x| x.parent.is_some());
        if new {
            if is_sub {
                t("Nieuwe sub-agent", "New sub-agent").to_string()
            } else {
                t("Nieuwe agent", "New agent").to_string()
            }
        } else if is_sub {
            t("Sub-agent aanpassen", "Edit sub-agent").to_string()
        } else {
            t("Agent aanpassen", "Edit agent").to_string()
        }
    });
    view! {
        <Page title=page_title back>
            <form class="form" on:submit=move |e| { e.prevent_default(); save() }>
                <section class="portrait" aria-label=t("Uiterlijk", "Appearance")>
                    <div class="stage"><Face agent=shown /></div>
                    <div class="looks">
                        <div class="field">
                            <span id="look-color">{t("Kleur", "Colour")}</span>
                            <div class="colors" role="radiogroup" aria-labelledby="look-color" on:keydown=turn>
                                {COLORS.iter().map(|(c, nl, en, _)| view! {
                                    <button type="button" role="radio" tabindex=move || if shown.with(color) == *c { "0" } else { "-1" } style=tint(c) aria-checked=move || (shown.with(color) == *c).to_string() aria-label=t(nl, en) title=t(nl, en)
                                        on:click=move |_| a.update(|a| a.color = c.to_string())></button>
                                }).collect_view()}
                            </div>
                        </div>
                        <div class="field">
                            <span id="look-figure">{t("Figuur", "Figure")}<small>{move || {
                                let now = a.with(|a| a.figure);
                                figures.with_value(|l| l.iter().find(|x| x.0 == now).map(|x| t(x.1, x.2)))
                            }}</small></span>
                            <div class="wardrobe" role="radiogroup" aria-labelledby="look-figure" on:keydown=shape_it>
                                {figures.get_value().into_iter().map(|(what, nl, en)| {
                                    let on = Memo::new(move |_| a.with(|a| a.figure == what));
                                    let sample = Signal::derive(move || Agent {
                                        figure: what,
                                        accessory: Accessory::None,
                                        hat: Hat::None,
                                        glow: false,
                                        ..shown.get()
                                    });
                                    view! {
                                        <button type="button" role="radio" class:auto=what == Figure::Auto tabindex=move || if on.get() { "0" } else { "-1" } aria-checked=move || on.get().to_string() aria-label=t(nl, en) title=t(nl, en)
                                            on:click=move |_| a.update(|a| a.figure = what)><Face agent=sample /></button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                        <div class="field">
                            <span id="look-worn">{t("Accessoire", "Accessory")}<small>{move || {
                                let now = a.with(worn);
                                WARDROBE.iter().find(|x| (x.0, x.1) == now).map(|x| t(x.2, x.3))
                            }}</small></span>
                            <div class="wardrobe" role="radiogroup" aria-labelledby="look-worn" on:keydown=dress>
                                {WARDROBE.into_iter().map(|(what, hat, nl, en)| {
                                    let on = Memo::new(move |_| a.with(|a| worn(a) == (what, hat)));
                                    let sample = Signal::derive(move || Agent {
                                        accessory: what,
                                        hat,
                                        glow: false,
                                        ..shown.get()
                                    });
                                    view! {
                                        <button type="button" role="radio" tabindex=move || if on.get() { "0" } else { "-1" } aria-checked=move || on.get().to_string() aria-label=t(nl, en) title=t(nl, en)
                                            on:click=move |_| a.update(|a| (a.accessory, a.hat) = (what, hat))><Face agent=sample /></button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                        <label class="switch">
                            <span>{t("Gloed", "Glow")}<small>{t("Een zacht licht in de eigen kleur. Feller als de agent werkt.", "A soft light in its own colour. Brighter while the agent works.")}</small></span>
                            <input type="checkbox" role="switch" prop:checked=move || a.with(|a| a.glow) on:change=move |e| a.update(|a| a.glow = event_target_checked(&e)) />
                        </label>
                    </div>
                </section>
                <label class="field"><span>{t("Naam", "Name")}</span>
                    <input node_ref=name_input type="text" required maxlength="40" autocomplete="off" prop:value=move || a.with(|a| a.name.clone()) on:input=move |e| a.update(|a| a.name = event_target_value(&e)) />
                </label>
                <label class="field"><span>{t("Waarvoor", "What for")}</span>
                    <input type="text" maxlength="200" autocomplete="off" placeholder=t("Bijvoorbeeld: helpt met de boekhouding", "For example: helps with the books")
                        prop:value=move || a.with(|a| a.role.clone()) on:input=move |e| a.update(|a| a.role = event_target_value(&e)) />
                </label>
                <label class="field"><span>{t("Rol in team", "Team role")}</span>
                    <select
                        disabled=move || has_children.get()
                        on:change=move |e| {
                            let val = event_target_value(&e);
                            a.update(|a| a.parent = (!val.is_empty()).then_some(val));
                        }
                    >
                        <option value="" prop:selected=move || a.with(|a| a.parent.is_none())>
                            {t("Hoofdagent (eigen gesprek)", "Main agent (own chat)")}
                        </option>
                        {move || {
                            let current_parent = a.with(|a| a.parent.clone().unwrap_or_default());
                            parent_options
                                .get()
                                .into_iter()
                                .map(|p| {
                                    let pid = p.id.clone();
                                    let label = format!("{} {}", t("Sub-agent van", "Sub-agent of"), p.name);
                                    view! { <option value=pid.clone() prop:selected=pid == current_parent>{label}</option> }
                                })
                                .collect_view()
                        }}
                    </select>
                    <small class="hint">{move || {
                        if has_children.get() {
                            t("Deze hoofdagent heeft sub-agents en kan zelf geen sub-agent worden.", "This main agent has sub-agents and cannot become a sub-agent itself.")
                        } else if a.with(|a| a.parent.is_some()) {
                            t("Sub-agents draaien op hun eigen (bijv. goedkopere) model en worden aangestuurd door hun hoofdagent.", "Sub-agents run on their own (e.g. cheaper) model and are steered by their main agent.")
                        } else {
                            t("Kies een hoofdagent om hier een sub-agent van te maken met een eigen, eventueel goedkoper model.", "Choose a main agent to turn this into a sub-agent with its own, optionally cheaper model.")
                        }
                    }}</small>
                </label>
                <Character a />
                <label class="field"><span>{t("Instructies", "Instructions")}</span>
                    <textarea rows="6" maxlength="60000" placeholder=t("Hoe werkt deze agent, en waar moet die op letten?", "How does this agent work, and what should it watch for?")
                        prop:value=move || a.with(|a| a.instructions.clone()) on:input=move |e| a.update(|a| a.instructions = event_target_value(&e))></textarea>
                </label>
                <label class="field"><span>{t("AI", "AI")}</span>
                    <select required on:change=move |e| choose(event_target_value(&e))>
                        {move || (!has_brain.get()).then(|| view! {
                            <option value="" selected=true disabled=true>{t("Kies een AI", "Choose an AI")}</option>
                        })}
                        {move || {
                            let now = choice.get();
                            choices.get().into_iter().map(|c| view! { <option value=c.value.clone() prop:selected=c.value == now>{c.label}</option> }).collect_view()
                        }}
                    </select>
                </label>
                {move || {
                    let (_, link) = choices.with(|l| l.iter().find(|c| choice.with(|now| c.value == *now)).map(|c| (c.value.clone(), c.unlinked)))?;
                    link.then(|| view! {
                        <p class="hint">{t("Deze AI moet je eerst koppelen. Dat doe je bij ", "Connect this AI first, under ")}<Go to=Place::Accounts>{t("AI-accounts", "AI accounts")}</Go>"."</p>
                    })
                }}
                <Show
                    when=move || has_brain.get()
                    fallback=|| view! {
                        <p class="hint bad">{t(
                            "Deze agent heeft nog geen geldige AI. Kies er hierboven een.",
                            "This agent has no valid AI yet. Choose one above."
                        )}</p>
                    }
                >
                    <Settings
                        new_agent=new
                        brain=Memo::new(move |_| a.with(|a| a.brain.clone()))
                        account=Memo::new(move |_| a.with(|a| a.account.clone()))
                        options=Memo::new(move |_| a.with(|a| a.options.clone()))
                        change=move |o| a.update(|a| a.options = o)
                    />
                </Show>
                <div class="field">
                    <span>{t("Reservemodellen (failover)", "Backup models (failover)")}</span>
                    <small class="hint">{t(
                        "Valt het hoofdmodel uit door een fout, limiet of storing? Dan probeert Smidvi deze modellen op volgorde.",
                        "If the primary model fails due to an error, limit or outage, Smidvi tries these models in order."
                    )}</small>
                    <div class="fallback-list">
                        <For
                            each=move || 0..a.with(|x| x.fallbacks.len())
                            key=|idx| *idx
                            let:idx
                        >
                            {
                                let fb_brain = Memo::new(move |_| {
                                    a.with(|x| x.fallbacks.get(idx).map(|f| f.brain.clone()).unwrap_or_default())
                                });
                                let fb_options = Memo::new(move |_| {
                                    a.with(|x| x.fallbacks.get(idx).map(|f| f.options.clone()).unwrap_or_default())
                                });
                                let fb_choice = Memo::new(move |_| {
                                    a.with(|x| x.fallbacks.get(idx).map(Choice::of_model).unwrap_or_default())
                                });
                                let fb_choices = Memo::new(move |_| {
                                    w.brains.with(|b| {
                                        w.accounts.with(|l| {
                                            ai_choices(b, l, full(), &fb_choice.get())
                                        })
                                    })
                                });
                                let fb_has_brain = Memo::new(move |_| {
                                    w.brains.with(|l| fb_brain.with(|id| known_brain(l, id)))
                                });
                                let is_last = move || idx + 1 >= a.with(|x| x.fallbacks.len());
                                view! {
                                    <div class="fallback-card">
                                        <div class="fallback-head">
                                            <span class="pill">{format!("{} #{}", t("Reserve", "Backup"), idx + 1)}</span>
                                            <span class="gap"></span>
                                            <button
                                                type="button"
                                                class="quiet"
                                                disabled=move || idx == 0
                                                aria-label=t("Omhoog", "Move up")
                                                on:click=move |_| a.update(|x| {
                                                    if idx > 0 && idx < x.fallbacks.len() {
                                                        x.fallbacks.swap(idx - 1, idx);
                                                    }
                                                })
                                            >"↑"</button>
                                            <button
                                                type="button"
                                                class="quiet"
                                                disabled=is_last
                                                aria-label=t("Omlaag", "Move down")
                                                on:click=move |_| a.update(|x| {
                                                    if idx + 1 < x.fallbacks.len() {
                                                        x.fallbacks.swap(idx, idx + 1);
                                                    }
                                                })
                                            >"↓"</button>
                                            <button
                                                type="button"
                                                class="quiet"
                                                aria-label=t("Verwijder reservemodel", "Remove backup model")
                                                on:click=move |_| a.update(|x| {
                                                    if idx < x.fallbacks.len() {
                                                        x.fallbacks.remove(idx);
                                                    }
                                                })
                                            >"×"</button>
                                        </div>
                                        <label class="field">
                                            <span>{t("AI", "AI")}</span>
                                            <select on:change=move |e| {
                                                let (brain, account, local_login) = Choice::read(&event_target_value(&e));
                                                a.update(|x| {
                                                    if let Some(f) = x.fallbacks.get_mut(idx) {
                                                        if f.brain != brain {
                                                            f.options.clear();
                                                        }
                                                        (f.brain, f.account, f.local_login) = (brain, account, local_login);
                                                    }
                                                });
                                            }>
                                                {move || (!fb_has_brain.get()).then(|| view! {
                                                    <option value="" selected=true disabled=true>{t("Kies een AI", "Choose an AI")}</option>
                                                })}
                                                {move || {
                                                    let now = fb_choice.get();
                                                    fb_choices
                                                        .get()
                                                        .into_iter()
                                                        .map(|c| view! { <option value=c.value.clone() prop:selected=c.value == now>{c.label}</option> })
                                                        .collect_view()
                                                }}
                                            </select>
                                        </label>
                                        {move || {
                                            let unlinked = fb_choices.with(|l| {
                                                l.iter()
                                                    .find(|c| fb_choice.with(|now| c.value == *now))
                                                    .is_some_and(|c| c.unlinked)
                                            });
                                            unlinked.then(|| view! {
                                                <p class="hint">{t("Koppel deze AI eerst onder AI-accounts.", "Connect this AI first under AI accounts.")}</p>
                                            })
                                        }}
                                        <Show when=move || fb_has_brain.get()>
                                            <Settings
                                                brain=fb_brain
                                                account=Memo::new(move |_| a.with(|x| x.fallbacks.get(idx).and_then(|f| f.account.clone())))
                                                options=fb_options
                                                change=move |o| a.update(|x| {
                                                    if let Some(f) = x.fallbacks.get_mut(idx) {
                                                        f.options = o;
                                                    }
                                                })
                                            />
                                        </Show>
                                    </div>
                                }
                            }
                        </For>
                    </div>
                    <Show when=move || a.with(|x| x.fallbacks.len() < 8)>
                        <div class="row">
                            <button type="button" on:click=add_fallback>
                                {t("+ Reservemodel toevoegen", "+ Add backup model")}
                            </button>
                        </div>
                    </Show>
                </div>
                <Show when=move || w.rights.get() == RightsMode::Full && w.per_agent.get()>
                    <label class="switch">
                        <span>{t("Volledige rechten", "Full rights")}<small>{t("Uit geeft de agent een eigen werkruimte. Aan geeft toegang tot bestanden en programma’s op de server.", "Off gives the agent a separate workspace. On grants access to files and programs on the server.")}</small></span>
                        <input type="checkbox" role="switch" prop:checked=move || a.with(|a| a.full) on:change=move |e| a.update(|a| a.full = event_target_checked(&e)) />
                    </label>
                </Show>
                <Show when=full>
                    <label class="field"><span>{t("Sudo op deze computer", "Sudo on this computer")}</span>
                        <select on:change=move |e| a.update(|a| a.sudo_mode = match event_target_value(&e).as_str() {
                            "ask" => SudoMode::Ask,
                            "always" => SudoMode::Always,
                            _ => SudoMode::Never,
                        })>
                            <option value="never" selected=a.with_untracked(|a| a.sudo_mode == SudoMode::Never)>{t("Nooit", "Never")}</option>
                            <option value="ask" selected=a.with_untracked(|a| a.sudo_mode == SudoMode::Ask)>{t("Elke keer vragen", "Ask every time")}</option>
                            <option value="always" selected=a.with_untracked(|a| a.sudo_mode == SudoMode::Always)>{t("Altijd toestaan", "Always allow")}</option>
                        </select>
                        <small class="hint">{t("De agent ziet je wachtwoord nooit. Bij vragen toont Smidvi de precieze opdracht. Let op: bij volledige rechten draait de agent als jouw gebruiker en kan hij de sleutel van de kluis lezen. Vraag het eerst is dan een afspraak, geen slot.", "The agent never sees your password. When asking, Smidvi shows the exact command. Note: with full rights the agent runs as your user and can read the vault key. Ask every time is then an agreement, not a lock.")}</small>
                    </label>
                </Show>
                <label class="switch">
                    <span>{t("Mag alles zonder te vragen", "May do everything without asking")}<small>{t("Uit: je krijgt een vraag voordat de agent iets uitvoert dat toestemming nodig heeft.", "Off: you get a question before the agent does something that needs permission.")}</small></span>
                    <input type="checkbox" role="switch" prop:checked=move || a.with(|a| a.trust == Trust::Allow) on:change=move |e| a.update(|a| a.trust = if event_target_checked(&e) { Trust::Allow } else { Trust::Ask }) />
                </label>
                <Show when=move || w.about.with(|s| s.workspace_limits)>
                    <label class="switch">
                        <span>{t("Bijlagen", "Attachments")}<small>{t("Foto’s, video’s, GIF’s en bestanden delen in de chat. Eerdere bestanden blijven bewaard.", "Share photos, videos, GIFs and files in chat. Existing files are kept.")}</small></span>
                        <input type="checkbox" role="switch" prop:checked=move || a.with(|x| !x.limits.as_ref().is_some_and(|l|l.no_files)) on:change=move |e| a.update(|x| {
                            x.limits.get_or_insert_with(Default::default).no_files = !event_target_checked(&e);
                        }) />
                    </label>
                </Show>
                <Show when=move || !full()>
                    <Show when=move || w.about.with(|s| s.workspace_limits)>
                        <label class="switch">
                            <span>{t("Internet", "Internet")}<small>{t("Geeft de werkruimte internet. Zonder internet werken sommige AI-diensten niet.", "Connect the workspace to the internet. Some AI services need this to work.")}</small></span>
                            <input type="checkbox" role="switch" prop:checked=move || a.with(|x| !x.limits.as_ref().is_some_and(|l|l.offline)) on:change=move |e| a.update(|x| {
                                x.limits.get_or_insert_with(Default::default).offline = !event_target_checked(&e);
                                if !event_target_checked(&e){x.network=false;}
                            }) />
                        </label>
                    </Show>
                    <label class="switch">
                        <span>{t("Thuisnetwerk", "Local network")}<small>{move || if a.with(|x| x.limits.as_ref().is_some_and(|l| l.offline)) { t("Schakel eerst Internet in.", "Turn on Internet first.") } else { t("Geeft ook toegang tot apparaten op je netwerk. Laat dit normaal uit.", "Also allow access to devices on your network. Usually best left off.") }}</small></span>
                        <input type="checkbox" role="switch" prop:disabled=move || a.with(|x|x.limits.as_ref().is_some_and(|l|l.offline)) prop:checked=move || a.with(|x|x.network) on:change=move |e| a.update(|x|x.network=event_target_checked(&e)) />
                    </label>
                </Show>
                <div class="row end">
                    {(!new).then(|| {
                        let id = id.clone();
                        view! { <Sure label=t("Verwijder agent", "Delete agent") ask=t("Ook alle berichten. Zeker?", "All messages too. Sure?") yes=move || {
                            let id = id.clone();
                            spawn_local(async move { if w.ask(Ask::DeleteAgent { id }).await.is_some() { w.go(Place::Home) } });
                        } /> }
                    })}
                    <span class="gap"></span>
                    <button class="main" disabled=saving>{if new { t("Maak agent", "Make agent") } else { t("Bewaar", "Save") }}</button>
                </div>
            </form>
            {move || match if full() { RightsMode::Full } else { RightsMode::Shielded } {
                RightsMode::Full => view! {
                    <div class="form">
                        <h2>{t("Rechten", "Rights")}</h2>
                        <p class="hint">{if w.about.with(|a| a.container) {
                            t("Volledige rechten in Docker: deze agent draait in deze container en kan bestanden en programma's in de container gebruiken, niet op je echte computer.", "Full rights in Docker: this agent runs in this container and can use files and programs in the container, not on your real computer.")
                        } else {
                            t("Volledige rechten: deze agent draait op deze computer als jij en kan je bestanden, programma's en netwerk gebruiken.", "Full rights: this agent runs on this computer as you and can use your files, programs and network.")
                        }}</p>
                    </div>
                }.into_any(),
                RightsMode::Shielded => view! {
                    <div class="form">
                        <h2>{t("Eigen computer", "Own computer")}</h2>
                        <p class="hint">{t("Afgeschermd: deze agent draait in een eigen computer en kan niet bij je gesprekken, sleutels of andere agents.", "Shielded: this agent runs in its own computer and cannot reach your chats, keys or other agents.")}</p>
                        {if new {
                            view! { <p class="hint">{t("De eigen computer wordt gemaakt zodra je de agent opslaat en het eerste bericht stuurt.", "The own computer is created after you save the agent and send the first message.")}</p> }.into_any()
                        } else {
                            (move || match computer.get() {
                                None => view! { <p class="hint">{t("Status ophalen...", "Getting status...")}</p> }.into_any(),
                                Some(c) => {
                                    let (state, used) = if !c.problem.is_empty() {
                                        let (means, detail) = words::notice(&c.problem);
                                        (format!("{means} {detail}"), String::new())
                                    } else {
                                        let state = if !c.exists {
                                            t("Nog geen computer. Hij wordt gemaakt bij het eerste bericht.", "No computer yet. It is made at the first message.").to_string()
                                        } else if c.running {
                                            t("Staat aan", "Is on").to_string()
                                        } else {
                                            t("Staat uit", "Is off").to_string()
                                        };
                                        let used = if c.limit_bytes > 0 {
                                            format!("{} {} {} {}", t("Ruimte:", "Space:"), words::size(c.used_bytes), t("van", "of"), words::size(c.limit_bytes))
                                        } else {
                                            format!("{} {}", t("Ruimte:", "Space:"), words::size(c.used_bytes))
                                        };
                                        (state, used)
                                    };
                                    view! {
                                        <p class="hint" class:bad=!c.problem.is_empty()>{state}</p>
                                        {(!used.is_empty()).then(|| view! { <p class="hint">{used}</p> })}
                                    }.into_any()
                                }
                            }).into_any()
                        }}
                        {(!new).then(|| view! {
                            <div class="row end">
                                <button type="button" disabled=move || box_busy.get() on:click=move |_| restart_box()>{t("Opnieuw starten", "Restart")}</button>
                                <Sure label=t("Leegmaken", "Empty") ask=t("Alle bestanden van deze computer gaan weg. Zeker?", "All files of this computer are gone. Sure?") yes=move || clear_box() />
                                <button type="button" class="quiet" disabled=move || box_busy.get() on:click=move |_| refresh_box()>{t("Ververs", "Refresh")}</button>
                            </div>
                        })}
                    </div>
                }.into_any(),
            }}
            <Show when=move || !new && a.with(|x| x.parent.is_none())>
                <div class="form">
                    <h2>{t("Sub-agents", "Sub-agents")}</h2>
                    <p class="hint">{t(
                        "Sub-agents draaien op een eigen (bijv. goedkoper of sneller) model. Deze hoofdagent kan ze zelf aanroepen en aansturen voor deeltaken.",
                        "Sub-agents run on their own (e.g. cheaper or faster) model. This main agent can call and steer them for subtasks."
                    )}</p>
                    {move || {
                        let parent_id = aid.get_value();
                        let subs: Vec<Agent> = w.agents.with(|l| {
                            l.iter()
                                .filter(|s| s.parent.as_deref() == Some(parent_id.as_str()))
                                .cloned()
                                .collect()
                        });
                        if subs.is_empty() {
                            view! { <p class="hint">{t("Nog geen sub-agents voor deze hoofdagent.", "No sub-agents for this main agent yet.")}</p> }.into_any()
                        } else {
                            view! {
                                <div class="list">
                                    {subs.into_iter().map(|s| {
                                        let sid = s.id.clone();
                                        let brain_name = w.brains.with(|bs| {
                                            bs.iter()
                                                .find(|b| b.id == s.brain)
                                                .map(|b| b.name.clone())
                                                .unwrap_or_else(|| s.brain.clone())
                                        });
                                        let model_name = s
                                            .options
                                            .get("model")
                                            .and_then(|v| v.as_str())
                                            .filter(|m| !m.is_empty())
                                            .map(|m| format!("{brain_name} / {m}"))
                                            .unwrap_or(brain_name);
                                        let fb_count = s.fallbacks.len();
                                        view! {
                                            <div class="entry">
                                                <Face agent=s.clone() />
                                                <Go to=Place::Agent(sid) class="open">
                                                    <b>{s.name}</b>
                                                    {(!s.role.is_empty()).then(|| view! { <small>{s.role}</small> })}
                                                    <div class="sub-meta">
                                                        <span class="pill">{model_name}</span>
                                                        {(fb_count > 0).then(|| view! {
                                                            <span class="pill">{format!("+{fb_count} {}", t("reserve", "backup"))}</span>
                                                        })}
                                                    </div>
                                                </Go>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any()
                        }
                    }}
                    <div class="row">
                        <button
                            type="button"
                            on:click=move |_| {
                                w.begin_parent.set(aid.get_value());
                                w.go(Place::Agent(String::new()));
                            }
                        >{t("+ Nieuwe sub-agent", "+ New sub-agent")}</button>
                    </div>
                </div>
            </Show>
            <div class="form">
                <h2>{t("Skills", "Skills")}</h2>
                <p class="hint">{t("Deze skills heeft deze agent. Alleen namen en korte beschrijvingen gaan mee; de volledige tekst haalt hij op als hij die nodig heeft.", "These are the skills this agent has. Only names and short descriptions go with it; the full text is fetched when the agent needs it.")}</p>
                {move || {
                    let agent = aid.get_value();
                    let list: Vec<SkillInfo> = w.skills.with(|l| {
                        l.iter()
                            .filter(|s| s.on && (s.all_agents || s.agents.contains(&agent)))
                            .cloned()
                            .collect()
                    });
                    if list.is_empty() {
                        view! { <p class="hint">{t("Nog geen skills voor deze agent.", "No skills for this agent yet.")}</p> }.into_any()
                    } else {
                        view! { <div class="list">{list.into_iter().map(|s| view! {
                            <div class="entry"><div class="open"><b>{s.name}</b><small>{s.description}</small></div></div>
                        }).collect_view()}</div> }.into_any()
                    }
                }}
                <div class="row"><Go to=Place::Skills class="button">{t("Skills beheren", "Manage skills")}</Go></div>
            </div>
        </Page>
    }
    .into_any()
}

#[component]
fn Gone() -> impl IntoView {
    view! { <Page title=t("Niet gevonden", "Not found")><p>{t("Dit bestaat niet meer.", "This no longer exists.")}</p></Page> }
}

#[component]
pub fn RoomPage(id: String) -> impl IntoView {
    let w = smidvi();
    let new = id.is_empty();
    let Some(start) = (if new {
        Some(Chat {
            kind: ChatKind::Room,
            ..Default::default()
        })
    } else {
        untrack(|| w.chat(&id))
    }) else {
        return view! { <Gone /> }.into_any();
    };
    let c = RwSignal::new(start);
    let saving = RwSignal::new(false);
    let save = move || {
        w.once(saving, async move {
            if let Some(Answer::Chat(c)) = w.ask(Ask::SaveChat(c.get_untracked())).await {
                w.go(Place::Chat(c.id));
            }
        });
    };
    let person = move |a: Agent| {
        let id = StoredValue::new(a.id.clone());
        let place = move || c.with(|c| c.members.iter().position(|m| *m == id.get_value()));
        let parent_note = a
            .parent
            .as_deref()
            .and_then(|pid| untrack(|| w.agent(pid)))
            .map(|p| format!("{} {}", t("Sub-agent van", "Sub-agent of"), p.name));
        let role = a.role.clone();
        view! {
            <label class="pick">
                <Face agent=a.clone() />
                <span>{a.name}<small>{move || {
                    if place() == Some(0) {
                        t("Antwoordt als je niemand noemt", "Answers when you name nobody").to_string()
                    } else if let Some(note) = &parent_note {
                        if role.is_empty() { note.clone() } else { format!("{note} ({role})") }
                    } else {
                        role.clone()
                    }
                }}</small></span>
                <input type="checkbox" prop:checked=move || place().is_some() on:change=move |e| c.update(|c| {
                    c.members.retain(|m| *m != id.get_value());
                    if event_target_checked(&e) { c.members.push(id.get_value()) }
                }) />
            </label>
        }
    };
    let back = if new {
        Place::Home
    } else {
        Place::Chat(id.clone())
    };
    view! {
        <Page title=if new { t("Nieuw kanaal", "New channel") } else { t("Kanaal aanpassen", "Edit channel") } back>
            <p class="lead">{t("Een kanaal is een groepsgesprek met meerdere agents. Gebruik @naam om iemand aan te spreken; zonder naam antwoordt de eerste geselecteerde agent.", "A channel is a group conversation with several agents. Use @name to address someone; without a name the first selected agent answers.")}</p>
            <form class="form" on:submit=move |e| { e.prevent_default(); save() }>
                <label class="field"><span>{t("Naam", "Name")}</span>
                    <input type="text" required maxlength="80" autocomplete="off" prop:value=move || c.with(|c| c.title.clone()) on:input=move |e| c.update(|c| c.title = event_target_value(&e)) />
                </label>
                <fieldset>
                    <legend>{t("Wie doen er mee?", "Who takes part?")}</legend>
                    {untrack(|| w.agents.get()).into_iter().map(person).collect_view()}
                </fieldset>
                <div class="row end">
                    {(!new).then(|| {
                        let id = id.clone();
                        view! { <Sure label=t("Verwijder kanaal", "Delete channel") ask=t("Ook alle berichten. Zeker?", "All messages too. Sure?") yes=move || {
                            let id = id.clone();
                            spawn_local(async move { if w.ask(Ask::DeleteChat { id }).await.is_some() { w.go(Place::Home) } });
                        } /> }
                    })}
                    <span class="gap"></span>
                    <button class="main" disabled=move || saving.get() || c.with(|c| c.members.is_empty() || c.title.trim().is_empty())>{if new { t("Maak kanaal", "Make channel") } else { t("Bewaar", "Save") }}</button>
                </div>
            </form>
        </Page>
    }
    .into_any()
}

const DAYS: [(&str, &str); 7] = [
    ("ma", "Mon"),
    ("di", "Tue"),
    ("wo", "Wed"),
    ("do", "Thu"),
    ("vr", "Fri"),
    ("za", "Sat"),
    ("zo", "Sun"),
];

fn when(w: &When) -> String {
    match w {
        When::Every { minutes } if minutes % 1440 == 0 => match minutes / 1440 {
            1 => t("Elke dag", "Every day").into(),
            n => format!("{} {n} {}", t("Elke", "Every"), t("dagen", "days")),
        },
        When::Every { minutes } if minutes % 60 == 0 => match minutes / 60 {
            1 => t("Elk uur", "Every hour").into(),
            n => format!("{} {n} {}", t("Elke", "Every"), t("uur", "hours")),
        },
        When::Every { minutes } => format!(
            "{} {minutes} {}",
            t("Elke", "Every"),
            t("minuten", "minutes")
        ),
        When::Daily { hour, minute, days } => {
            let mut days = days.clone();
            days.sort();
            let days = match days.as_slice() {
                [] | [1, 2, 3, 4, 5, 6, 7] => t("Elke dag", "Every day").to_string(),
                [1, 2, 3, 4, 5] => t("Werkdagen", "Weekdays").into(),
                some => some
                    .iter()
                    .filter_map(|d| DAYS.get(*d as usize - 1))
                    .map(|d| t(d.0, d.1))
                    .collect::<Vec<_>>()
                    .join(", "),
            };
            format!("{days} {} {hour:02}:{minute:02}", t("om", "at"))
        }
        When::Once { at } => words::moment_in(*at, &smidvi().about.with(|a| a.zone.clone())),
        When::Called => t(
            "Als een ander programma het vraagt",
            "When another program asks",
        )
        .into(),
    }
}

#[component]
pub fn RoutinesPage() -> impl IntoView {
    let w = smidvi();
    let one = move |id: String| {
        let id = StoredValue::new(id);
        let r = Memo::new(move |_| {
            w.routines
                .with(|l| l.iter().find(|r| r.id == id.get_value()).cloned())
                .unwrap_or_default()
        });
        view! {
            <div class="entry">
                <Go to=Place::Routine(id.get_value()) class="open">
                    <b>{move || r.with(|r| r.name.clone())}</b>
                    <small>{move || r.with(|r| format!("{}, {}", w.agent(&r.agent).map(|a| a.name).unwrap_or_default(), lower(&when(&r.when))))}</small>
                </Go>
                <input type="checkbox" role="switch" aria-label=t("Aan", "On") prop:checked=move || r.with(|r| r.on)
                    on:change=move |e| { let mut r = r.get_untracked(); r.on = event_target_checked(&e); w.tell(Ask::SaveRoutine(r)) } />
            </div>
        }
    };
    let ids = Memo::new(move |_| {
        let mut l: Vec<(String, String)> = w.routines.with(|l| {
            l.iter()
                .map(|r| (r.name.to_lowercase(), r.id.clone()))
                .collect()
        });
        l.sort();
        l.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
    });
    view! {
        <Page title=t("Routines","Routines")>
            <p class="lead">{t("Werk dat een agent vanzelf doet, op vaste tijden of als een ander programma het vraagt.", "Work that an agent does by itself, at set times or when another program asks.")}</p>
            <div class="list"><For each=move || ids.get() key=|id| id.clone() let:id>{one(id)}</For></div>
            <Show when=move || !w.agents.with(Vec::is_empty) fallback=|| view! { <p class="hint">{t("Maak eerst een agent.", "Make an agent first.")}</p> }>
                <Go to=Place::Routine(String::new()) class="button">{t("Nieuwe routine", "New routine")}</Go>
            </Show>
        </Page>
    }
}

fn lower(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

#[component]
pub fn RoutinePage(id: String) -> impl IntoView {
    let w = smidvi();
    let new = id.is_empty();
    let first = move || {
        w.agents
            .with_untracked(|a| a.first().map(|a| a.id.clone()).unwrap_or_default())
    };
    let Some(start) = (if new {
        Some(Routine {
            agent: first(),
            on: true,
            ..Default::default()
        })
    } else {
        w.routines
            .with_untracked(|l| l.iter().find(|r| r.id == id).cloned())
    }) else {
        return view! { <Gone /> }.into_any();
    };
    let r = RwSignal::new(start);
    // Keep the webhook key in sync when RenewHook publishes an updated routine event.
    Effect::new(move || {
        let current_id = r.with_untracked(|r| r.id.clone());
        if current_id.is_empty() {
            return;
        }
        if let Some(fresh_hook) = w.routines.with(|l| {
            l.iter()
                .find(|x| x.id == current_id)
                .and_then(|x| x.hook.clone())
        }) {
            r.maybe_update(|r| {
                if r.hook.as_ref() != Some(&fresh_hook) {
                    r.hook = Some(fresh_hook);
                    true
                } else {
                    false
                }
            });
        }
    });
    let kind = Memo::new(move |_| {
        r.with(|r| match r.when {
            When::Daily { .. } => "daily",
            When::Every { .. } => "every",
            When::Once { .. } => "once",
            When::Called => "called",
        })
    });
    let choose = move |e| {
        let to = match event_target_value(&e).as_str() {
            "every" => When::Every { minutes: 60 },
            "once" => When::Once {
                at: words::now() + 3_600_000,
            },
            "called" => When::Called,
            _ => When::default(),
        };
        r.update(|r| r.when = to);
    };
    let saving = RwSignal::new(false);
    let save = move |then: Option<Place>| {
        w.once(saving, async move {
            if let Some(Answer::Routine(saved)) = w.ask(Ask::SaveRoutine(r.get_untracked())).await {
                if saved.when == When::Called && then.is_none() {
                    // The address is made by the server, and has to be seen.
                    w.go(Place::Routine(saved.id.clone()));
                    r.try_set(saved);
                    w.say(t("Bewaard", "Saved"));
                } else {
                    w.go(then.unwrap_or(Place::Routines));
                }
            }
        });
    };
    let time = move || {
        r.with(|r| {
            if let When::Daily { hour, minute, .. } = r.when {
                format!("{hour:02}:{minute:02}")
            } else {
                String::new()
            }
        })
    };
    let set_time = move |e| {
        let v = event_target_value(&e);
        if let Some((h, m)) = v
            .split_once(':')
            .and_then(|(h, m)| Some((h.parse().ok()?, m.get(..2)?.parse().ok()?)))
        {
            r.update(|r| {
                if let When::Daily { hour, minute, .. } = &mut r.when {
                    (*hour, *minute) = (h, m)
                }
            });
        }
    };
    // Every time on this page is a time where Smidvi is, also when you are travelling.
    let zone = move || w.about.with(|a| a.zone.clone());
    let timing = move || {
        match kind.get() {
        "daily" => view! {
            <label class="field"><span>{t("Tijd", "Time")}</span><input type="time" required prop:value=time on:change=set_time /></label>
            <div class="days" role="group" aria-label=t("Dagen", "Days")>
                {(1u8..=7).map(|d| {
                    let on = move || r.with(|r| matches!(&r.when, When::Daily { days, .. } if days.is_empty() || days.contains(&d)));
                    let press = move |_| r.update(|r| if let When::Daily { days, .. } = &mut r.when {
                        if days.is_empty() { *days = (1..=7).collect() }
                        if days.contains(&d) { days.retain(|x| *x != d) } else { days.push(d) }
                        if days.len() == 7 { days.clear() }
                    });
                    view! { <button type="button" aria-pressed=move || on().to_string() on:click=press>{t(DAYS[d as usize - 1].0, DAYS[d as usize - 1].1)}</button> }
                }).collect_view()}
            </div>
        }.into_any(),
        "every" => view! {
            <label class="field"><span>{t("Aantal minuten ertussen", "Minutes in between")}</span>
                <input type="number" min="1" max="525600" required prop:value=move || r.with(|r| if let When::Every { minutes } = r.when { minutes.to_string() } else { String::new() })
                    on:input=move |e| if let Ok(n) = event_target_value(&e).parse() { r.update(|r| r.when = When::Every { minutes: n }) } />
            </label>
        }.into_any(),
        "once" => view! {
            <label class="field"><span>{t("Wanneer", "When")}</span>
                <input type="datetime-local" required prop:value=move || r.with(|r| if let When::Once { at } = r.when { words::field(at, &zone()) } else { String::new() })
                    on:change=move |e| if let Some(at) = words::from_field(&event_target_value(&e), &zone()) { r.update(|r| r.when = When::Once { at }) } />
            </label>
        }.into_any(),
        _ => (move || match r.with(|r| r.hook.clone()) {
            Some(key) => {
                let address = format!("{}/hooks/{key}", window().location().origin().unwrap_or_default());
                let copied = address.clone();
                view! {
                    <label class="field"><span>{t("Adres. Wie het kent, kan deze routine starten.", "Address. Whoever knows it can start this routine.")}</span>
                        <span class="with"><input type="text" readonly value=address /><button type="button" on:click=move |_| { crate::message::copy(&copied); w.say(t("Gekopieerd", "Copied")) }>{t("Kopieer", "Copy")}</button></span>
                    </label>
                    <div class="row"><Sure label=t("Nieuw adres", "New address") ask=t("Het oude werkt dan niet meer. Zeker?", "The old one stops working. Sure?") yes=move || {
                        let id = r.with_untracked(|r| r.id.clone());
                        spawn_local(async move {
                            if w.ask(Ask::RenewHook { id: id.clone() }).await.is_some() {
                                let hook = w.routines.with_untracked(|l| l.iter().find(|r| r.id == id).and_then(|r| r.hook.clone()));
                                r.try_update(|r| r.hook = hook);
                            }
                        });
                    } /></div>
                }.into_any()
            }
            None => view! { <p class="hint">{t("Na het bewaren krijg je een adres dat het andere programma met POST aanroept.", "After saving you get an address that the other program calls with POST.")}</p> }.into_any(),
        }).into_any(),
    }
    };
    let chat = move || r.with(|r| r.chat.clone()).filter(|c| w.chat(c).is_some());
    view! {
        <Page title=if new { t("Nieuwe routine", "New routine") } else { t("Routine aanpassen", "Edit routine") } back=Place::Routines>
            <form class="form" on:submit=move |e| { e.prevent_default(); save(None) }>
                <label class="field"><span>{t("Naam", "Name")}</span>
                    <input type="text" required maxlength="80" autocomplete="off" prop:value=move || r.with(|r| r.name.clone()) on:input=move |e| r.update(|r| r.name = event_target_value(&e)) />
                </label>
                <label class="field"><span>{t("Agent", "Agent")}</span>
                    <select on:change=move |e| r.update(|r| r.agent = event_target_value(&e))>
                        {untrack(|| w.agents.get()).into_iter().map(|a| view! { <option value=a.id.clone() selected=r.with_untracked(|r| r.agent == a.id)>{a.name}</option> }).collect_view()}
                    </select>
                </label>
                <label class="field"><span>{t("Opdracht", "Task")}</span>
                    <textarea rows="5" required maxlength="20000" prop:value=move || r.with(|r| r.prompt.clone()) on:input=move |e| r.update(|r| r.prompt = event_target_value(&e))></textarea>
                </label>
                <label class="field"><span>{t("Start", "Starts")}</span>
                    <select on:change=choose prop:value=kind>
                        {[("daily", t("Op vaste dagen", "On set days")), ("every", t("Steeds opnieuw", "Again and again")), ("once", t("Eén keer", "Once")), ("called", t("Als een ander programma het vraagt", "When another program asks"))]
                            .map(|(v, n)| view! { <option value=v selected=kind.get_untracked() == v>{n}</option> }).collect_view()}
                    </select>
                </label>
                {timing}
                <p class="hint">{move || match r.with(|r| (r.on, r.next)) {
                    (true, Some(at)) if !new => format!("{} {} ({})", t("Volgende keer:", "Next time:"), words::moment_in(at, &zone()), zone()),
                    _ if matches!(kind.get(), "daily" | "once") => format!("{} {}", t("Tijdzone:", "Time zone:"), zone()),
                    _ => String::new(),
                }}</p>
                <div class="row end">
                    {(!new).then(|| {
                        let (a, b) = (id.clone(), id.clone());
                        view! {
                            <Sure label=t("Verwijder", "Delete") ask=t("Zeker weten?", "Are you sure?") yes=move || {
                                let id = a.clone();
                                spawn_local(async move { if w.ask(Ask::DeleteRoutine { id }).await.is_some() { w.go(Place::Routines) } });
                            } />
                            <button type="button" on:click=move |_| {
                                let id = b.clone();
                                w.once(saving, async move {
                                    if w.ask(Ask::RunRoutine { id: id.clone() }).await.is_none() { return }
                                    // The chat is there by now: that is where the answer comes.
                                    let chat = w.routines.with_untracked(|l| l.iter().find(|r| r.id == id).and_then(|r| r.chat.clone()));
                                    if let Some(chat) = chat { w.go(Place::Chat(chat)) }
                                    w.say(t("Gestart", "Started"));
                                });
                            } disabled=saving>{t("Start nu", "Start now")}</button>
                        }
                    })}
                    {move || chat().map(|c| view! { <Go to=Place::Chat(c) class="button">{t("Antwoorden", "Answers")}</Go> })}
                    <span class="gap"></span>
                    <button class="main" disabled=saving>{t("Bewaar", "Save")}</button>
                </div>
            </form>
        </Page>
    }
    .into_any()
}

#[component]
pub fn MemoryPage() -> impl IntoView {
    let w = smidvi();
    let list = RwSignal::new(Vec::<Memory>::new());
    let loaded = RwSignal::new(false);
    let load = move || {
        spawn_local(async move {
            if let Some(Answer::Memories(mut l)) = w.ask(Ask::Memories).await {
                l.sort_by_key(|m| -m.at);
                list.try_set(l);
                loaded.try_set(true);
            }
        });
    };
    Effect::new(move || {
        if w.online.get() {
            load()
        }
    });
    // The one that is being changed. An empty id is a new one.
    let edit = RwSignal::new(None::<Memory>);
    let saving = RwSignal::new(false);
    let save = move || {
        let Some(m) = edit.get_untracked() else {
            return;
        };
        w.once(saving, async move {
            if w.ask(Ask::SaveMemory(m)).await.is_some() {
                edit.try_set(None);
                load();
            }
        });
    };
    let form = move || {
        view! {
            <form class="form entry" on:submit=move |e| { e.prevent_default(); save() }>
                <label class="field"><span>{t("Wat onthouden?", "Remember what?")}</span>
                    <textarea rows="3" required maxlength="4000" prop:value=move || edit.with(|m| m.as_ref().map(|m| m.text.clone()).unwrap_or_default())
                        on:input=move |e| edit.update(|m| if let Some(m) = m { m.text = event_target_value(&e) })></textarea>
                </label>
                <label class="field"><span>{t("Voor wie", "For whom")}</span>
                    <select on:change=move |e| edit.update(|m| if let Some(m) = m { m.agent = Some(event_target_value(&e)).filter(|a| !a.is_empty()) })>
                        <option value="">{t("Alle agents", "All agents")}</option>
                        {untrack(|| w.agents.get()).into_iter().map(|a| view! { <option value=a.id.clone() selected=edit.with_untracked(|m| m.as_ref().is_some_and(|m| m.agent.as_ref() == Some(&a.id)))>{a.name}</option> }).collect_view()}
                    </select>
                </label>
                <div class="row end"><button type="button" class="quiet" on:click=move |_| edit.set(None)>{t("Annuleer", "Cancel")}</button><button class="main" disabled=saving>{t("Bewaar", "Save")}</button></div>
            </form>
        }
    };
    let changing = Memo::new(move |_| edit.with(|m| m.as_ref().map(|m| m.id.clone())));
    let one = move |m: Memory| {
        let (id, mine) = (m.id.clone(), StoredValue::new(m.clone()));
        let who = m
            .agent
            .as_ref()
            .map(|a| w.agent(a).map(|a| a.name).unwrap_or_default())
            .unwrap_or(t("Alle agents", "All agents").into());
        let row = move || {
            let id = mine.with_value(|m| m.id.clone());
            view! {
                <div class="entry">
                    <div class="open"><p>{mine.with_value(|m| m.text.clone())}</p><small>{who.clone()}", "{words::short(mine.with_value(|m| m.at))}</small></div>
                    <button type="button" class="tool" on:click=move |_| edit.set(Some(mine.get_value())) aria-label=t("Aanpassen", "Edit") title=t("Aanpassen", "Edit")><Icon name="edit" /></button>
                    <Sure label=t("Vergeet", "Forget") ask=t("Zeker?", "Sure?") yes=move || {
                        let id = id.clone();
                        spawn_local(async move { if w.ask(Ask::DeleteMemory { id }).await.is_some() { load() } });
                    } />
                </div>
            }
        };
        move || {
            if changing.get().as_ref() == Some(&id) {
                form().into_any()
            } else {
                row().into_any()
            }
        }
    };
    view! {
        <Page title=t("Geheugen", "Memory")>
            <p class="lead">{t("Wat je agents onthouden tussen gesprekken. Ze schrijven er zelf in, en jij kunt alles aanpassen.", "What your agents remember between conversations. They write in it themselves, and you can change everything.")}</p>
            {move || if changing.get().is_some_and(|c| c.is_empty()) { form().into_any() } else {
                view! { <button type="button" on:click=move |_| edit.set(Some(Memory::default()))>{t("Iets toevoegen", "Add something")}</button> }.into_any()
            }}
            <div class="list"><For each=move || list.get() key=|m| (m.id.clone(), m.text.clone(), m.agent.clone()) let:m>{one(m)}</For></div>
            <Show when=move || loaded.get() && list.with(Vec::is_empty)><p class="hint">{t("Nog niets onthouden.", "Nothing remembered yet.")}</p></Show>
        </Page>
    }
}

#[component]
pub fn SearchPage() -> impl IntoView {
    let w = smidvi();
    let text = RwSignal::new(String::new());
    let found = RwSignal::new(None::<Vec<Found>>);
    let turn = StoredValue::new(0u32);
    let field = NodeRef::<leptos::html::Input>::new();
    Effect::new(move || {
        if let Some(f) = field.get() {
            let _ = f.focus();
        }
    });
    let look = move |e| {
        text.set(event_target_value(&e));
        let now = turn.get_value() + 1;
        turn.set_value(now);
        spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(150).await;
            let Some(asked) = text
                .try_get_untracked()
                .filter(|_| turn.try_get_value() == Some(now))
            else {
                return;
            };
            if asked.trim().len() < 2 {
                found.set(None);
            } else if let Some(Answer::Found(l)) = w.ask(Ask::Search { text: asked }).await
                && turn.try_get_value() == Some(now)
            {
                found.set(Some(l));
            }
        });
    };
    let one = move |f: Found| {
        let who = match &f.author {
            Author::Owner => t("Jij", "You").to_string(),
            Author::Agent(id) => w.agent(id).map(|a| a.name).unwrap_or_default(),
            Author::Smidvi => crate::brand::name().into(),
        };
        let chat = w.chat(&f.chat);
        let place = chat.as_ref().map(|c| w.title(c)).unwrap_or_default();
        let goal = f.message;
        view! {
            // On the way down, so that the chat knows it before it opens.
            <div class="entry" on:click:capture=move |_| w.goal.set(goal.clone())>
                <Go to=Place::Chat(f.chat) class="open"><small>{if place == who { who } else { format!("{who}, {place}") }}", "{words::short(f.at)}</small><p>{f.text}</p></Go>
            </div>
        }
    };
    view! {
        <Page title=t("Zoeken", "Search")>
            <input node_ref=field type="search" class="find" placeholder=t("Zoek in alle berichten", "Search all messages") aria-label=t("Zoek in alle berichten", "Search all messages") on:input=look />
            {move || found.get().map(|l| if l.is_empty() { view! { <p class="hint">{t("Niets gevonden.", "Nothing found.")}</p> }.into_any() } else { view! { <div class="list">{l.into_iter().map(one).collect_view()}</div> }.into_any() })}
        </Page>
    }
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    let w = smidvi();
    let devices = RwSignal::new(Vec::<Device>::new());
    let load = move || {
        spawn_local(async move {
            if let Some(Answer::Devices(mut l)) = w.ask(Ask::Devices).await {
                l.sort_by_key(|d| (!d.this, -d.seen));
                devices.try_set(l);
            }
        })
    };
    Effect::new(move || {
        if w.online.get() {
            load()
        }
    });
    let checking = RwSignal::new(Vec::<String>::new());
    let checked = RwSignal::new(Vec::<(String, Time)>::new());
    let check = move |id: String| {
        checking.update(|l| l.push(id.clone()));
        spawn_local(async move {
            let answer = w
                .ask(Ask::Brain {
                    id: id.clone(),
                    options: Options::new(),
                    account: None,
                })
                .await;
            if let Some(Answer::Brain(b)) = answer {
                checked.try_update(|l| {
                    l.retain(|(c, _)| *c != id);
                    if b.problem.is_empty() {
                        l.push((id.clone(), words::now()));
                    }
                });
                w.hear(Event::Brain(b));
            }
            checking.try_update(|l| l.retain(|c| *c != id));
        });
    };
    let brain = move |b: Brain| {
        let id = StoredValue::new(b.id);
        let busy = move || checking.with(|l| l.contains(&id.get_value()));
        let (means, detail) = if b.problem.is_empty() {
            (String::new(), String::new())
        } else {
            words::notice(&b.problem)
        };
        let bad = !means.is_empty();
        view! {
            <div class="entry">
                <div class="open"><b>{b.name}</b><small class:bad=bad role="status">{move || {
                    let works = checked.with(|l| l.iter().find(|(c, _)| *c == id.get_value()).map(|(_, at)| *at));
                    match works {
                        _ if busy() => t("Wordt gecontroleerd, dit kan een halve minuut duren.", "Checking, this can take half a minute.").to_string(),
                        _ if !means.is_empty() => format!("{means} {detail}"),
                        Some(at) => format!("{} {}", t("Werkt, gecontroleerd om", "Works, checked at"), words::clock(at)),
                        None => String::new(),
                    }
                }}</small></div>
                <button type="button" disabled=busy on:click=move |_| check(id.get_value())>{move || if busy() { t("Bezig", "Busy") } else { t("Controleer", "Check") }}</button>
            </div>
        }
    };
    let changing_rights = RwSignal::new(false);
    let sudo_pw = RwSignal::new(String::new());
    let changing_sudo = RwSignal::new(false);
    let save_sudo = move || {
        if changing_sudo.get_untracked() {
            return;
        }
        let pw = sudo_pw.get_untracked();
        if pw.is_empty() {
            w.say(t("Vul een wachtwoord in.", "Enter a password."));
            return;
        }
        changing_sudo.set(true);
        spawn_local(async move {
            if w.ask(Ask::SetSudoPassword { password: pw }).await.is_some() {
                sudo_pw.try_set(String::new());
                w.about.update(|a| a.sudo_set = true);
                w.say(t("Sudo-wachtwoord bewaard.", "Sudo password saved."));
            }
            changing_sudo.try_set(false);
        });
    };
    let put_rights = move |mode: RightsMode| {
        if changing_rights.get_untracked() {
            return;
        }
        changing_rights.set(true);
        spawn_local(async move {
            if w.ask(Ask::SetRights { mode }).await.is_some() {
                w.rights.try_set(mode);
                w.say(t("Rechten zijn veranderd.", "Rights changed."));
            }
            changing_rights.try_set(false);
        });
    };
    let put_per_agent = move |on: bool| {
        if changing_rights.get_untracked() {
            return;
        }
        changing_rights.set(true);
        spawn_local(async move {
            if w.ask(Ask::SetPerAgent { on }).await.is_some() {
                w.per_agent.try_set(on);
                w.say(t("Rechten zijn veranderd.", "Rights changed."));
            }
            changing_rights.try_set(false);
        });
    };
    let set_shielded = move || put_rights(RightsMode::Shielded);
    let set_full = move || put_rights(RightsMode::Full);
    view! {
        <Page title=t("Apparaten en beveiliging", "Devices and security") back=Place::Settings>
            <h2>{t("Rechten", "Rights")}</h2>
            <div class="form">
                <p class="lead">{move || match w.rights.get() {
                    RightsMode::Shielded => t(
                        "Afgeschermd: elke AI draait in een eigen computer. Een AI-programma kan niet bij je gesprekken, sleutels of andere computers. Hiervoor zijn Docker en smidvi boxes nodig.",
                        "Shielded: each AI runs in its own computer. An AI program cannot reach your chats, keys or other computers. This needs Docker and smidvi boxes.",
                    ),
                    RightsMode::Full if w.about.with(|a| a.container) => t(
                        "Volledige rechten in Docker: AI-programma's draaien als de gebruiker van deze container en kunnen bestanden en programma's in de container gebruiken, niet op je echte computer. Voor lokale bestanden en programma's gebruik je de desktop-app of start je Smidvi rechtstreeks.",
                        "Full rights in Docker: AI programs run as the user of this container and can use files and programs in the container, not on your real computer. For local files and programs use the desktop app or run Smidvi directly.",
                    ),
                    RightsMode::Full => t(
                        "Volledige rechten: AI-programma's draaien als jij op deze computer en kunnen je bestanden en programma's gebruiken. Kies dit alleen voor programma's die je vertrouwt.",
                        "Full rights: AI programs run as you on this computer and can use your files and programs. Choose this only for programs you trust.",
                    ),
                }}</p>
                <div class="row end">
                    <button type="button" class:main=move || w.rights.get() == RightsMode::Shielded aria-pressed=move || (w.rights.get() == RightsMode::Shielded).to_string() disabled=move || changing_rights.get() || w.rights.get() == RightsMode::Shielded on:click=move |_| set_shielded()>{t("Afgeschermd", "Shielded")}</button>
                    {move || if w.rights.get() == RightsMode::Shielded {
                        view! { <Sure label=t("Volledige rechten", "Full rights") ask=t("Zeker? AI-programma's krijgen dan jouw rechten op deze computer.", "Sure? AI programs then get your rights on this computer.") yes=move || set_full() /> }.into_any()
                    } else {
                        view! { <button type="button" class="main" aria-pressed="true" disabled=true>{t("Volledige rechten", "Full rights")}</button> }.into_any()
                    }}
                </div>
                <Show when=move || w.rights.get() == RightsMode::Full>
                    <label class="switch">
                        <span>{t("Elke agent een eigen computer", "A computer of its own for each agent")}<small>{t("Aan: elke agent werkt apart, met internet. Volledige rechten zet je daarna per agent aan. Hiervoor zijn Docker en smidvi boxes nodig.", "On: each agent works apart, with internet. You then turn on full rights per agent. This needs Docker and smidvi boxes.")}</small></span>
                        <input type="checkbox" role="switch" prop:checked=move || w.per_agent.get() disabled=move || changing_rights.get() on:change=move |e| {
                            let on = event_target_checked(&e);
                            // It shows the new choice only when the server took it.
                            event_target::<web_sys::HtmlInputElement>(&e).set_checked(!on);
                            put_per_agent(on);
                        } />
                    </label>
                </Show>
                <p class="hint">{t("De eigenaar kan dit altijd wijzigen. Agents, gasten en ingevoerde gegevens kunnen het nooit.", "The owner can always change this. Agents, guests and imported data can never change it.")}</p>
            </div>
            <a class="button" href="/settings/preferences" on:click=move |e| {
                if !e.meta_key() && !e.ctrl_key() && !e.shift_key() && !e.alt_key() && e.button() == 0 {
                    e.prevent_default();
                    w.go_path("/settings/preferences");
                }
            }>{t("Taal en uiterlijk", "Language and appearance")}</a>
            {move || in_desktop().then(|| {
                let notify_text = RwSignal::new(desktop_notify_text());
                view! {
                    <div class="form desktop-settings">
                        <h2>{t("Desktop-app", "Desktop app")}</h2>
                        <p class="hint">{t("Je gebruikt Smidvi in de desktop-app. Hier kun je de verbinding wijzigen of een melding instellen.", "You are using Smidvi in the desktop app. Here you can change the connection or set a notification option.")}</p>
                        <div class="row"><button type="button" on:click=move |_| desktop_action("wizard")>{t("Verbinding wijzigen...", "Change connection...")}</button></div>
                        <label class="switch">
                            <span>{t("Tekst van het antwoord in meldingen", "Answer text in notifications")}<small>{t("Staat dit uit, dan noemt de melding alleen de naam van de agent.", "When off, the notification only names the agent.")}</small></span>
                            <input type="checkbox" role="switch" prop:checked=move || notify_text.get() on:change=move |e| {
                                let on = event_target_checked(&e);
                                notify_text.set(on);
                                let _ = js_sys::Reflect::set(&window(), &"__SMIDVI_DESKTOP_NOTIFY_TEXT__".into(), &on.into());
                                desktop_action(&format!("setting/notify_text?value={}", if on { 1 } else { 0 }));
                            } />
                        </label>
                    </div>
                }
            })}
            <Show when=move || !in_desktop()><PushSettings /></Show>
            <h2>{t("AI-modellen", "AI models")}</h2>
            <div class="list">{move || w.brains.get().into_iter().map(brain).collect_view()}</div>
            <h2>{t("Sudo-wachtwoord", "Sudo password")}</h2>
            <form class="form" on:submit=move |e| { e.prevent_default(); save_sudo() }>
                <p class="hint">{move || if w.about.with(|a| a.sudo_set) {
                    t("Er is een sudo-wachtwoord bewaard. Alleen Smidvi gebruikt het voor goedgekeurde opdrachten; agents zien het nooit.", "A sudo password is stored. Only Smidvi uses it for approved commands; agents never see it.")
                } else {
                    t("Nog geen sudo-wachtwoord bewaard. Nodig als je agents met volledige rechten sudo laat gebruiken.", "No sudo password stored yet. Needed if you let agents with full rights use sudo.")
                }}</p>
                <label class="field"><span>{t("Sudo-wachtwoord (wordt nooit meer getoond)", "Sudo password (never shown again)")}</span>
                    <input type="password" autocomplete="off" bind:value=sudo_pw />
                </label>
                <div class="row end"><button type="submit" disabled=changing_sudo>{t("Sudo-wachtwoord bewaren", "Save sudo password")}</button></div>
            </form>
            <h2>{t("Apparaten", "Devices")}</h2>
            <div class="list"><For each=move || devices.get() key=|d| d.id.clone() let:d>
                <div class="entry">
                    <div class="open"><b>{d.name}</b><small>{if d.this { t("Dit apparaat", "This device").to_string() } else { format!("{} {}", t("Laatst gebruikt", "Last used"), words::moment(d.seen)) }}</small></div>
                    {(!d.this).then(|| { let id = d.id.clone(); view! { <Sure label=t("Log uit", "Sign out") ask=t("Zeker?", "Sure?") yes=move || {
                        let id = id.clone();
                        spawn_local(async move { if w.ask(Ask::DropDevice { id }).await.is_some() { load() } });
                    } /> } })}
                </div>
            </For></div>
            <Go to=Place::Pair class="button">{t("Apparaat koppelen", "Pair a device")}</Go>
            <PasswordForm reload=Callback::new(move |_| load()) />
            <div class="row bottom"><SignOut /><span class="gap"></span><small>{move || w.about.with(|a| format!("{} {}", crate::brand::name(), a.version))}</small></div>
        </Page>
    }
}

fn device() -> String {
    let agent = window().navigator().user_agent().unwrap_or_default();
    let what = ["iPhone", "iPad", "Android", "Windows", "Mac OS", "Linux"]
        .into_iter()
        .find(|n| agent.contains(n))
        .unwrap_or("");
    let with = [
        ("Edg/", "Edge"),
        ("Firefox/", "Firefox"),
        ("Chrome/", "Chrome"),
        ("CriOS/", "Chrome"),
        ("Safari/", "Safari"),
    ]
    .into_iter()
    .find(|(n, _)| agent.contains(n))
    .map(|n| n.1)
    .unwrap_or("");
    let what = if what == "Mac OS" { "Mac" } else { what };
    [what, with]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Reads one key from the `#key=value&...` part that the desktop app adds.
pub fn hash_param(hash: &str, key: &str) -> String {
    let text = hash.trim().strip_prefix('#').unwrap_or(hash.trim());
    for part in text.split('&') {
        if let Some((name, value)) = part.split_once('=')
            && name.trim() == key
        {
            return value.trim().to_string();
        }
    }
    String::new()
}

/// Reads the one-time start code that the desktop app puts in the link.
pub fn start_code_from_hash(hash: &str) -> String {
    hash_param(hash, "code")
        .chars()
        .take_while(|c| c.is_ascii_hexdigit())
        .take(64)
        .collect()
}

/// The rights chosen in the desktop app, so the web app does not ask again.
pub fn rights_from_hash(hash: &str) -> Option<RightsMode> {
    match hash_param(hash, "rights").as_str() {
        "shielded" => Some(RightsMode::Shielded),
        "full" => Some(RightsMode::Full),
        _ => None,
    }
}

/// Whether this page runs inside the Smidvi desktop app.
pub fn in_desktop() -> bool {
    js_sys::Reflect::get(&window(), &"__SMIDVI_DESKTOP__".into())
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

/// Whether the desktop setting for notification text is on.
pub fn desktop_notify_text() -> bool {
    js_sys::Reflect::get(&window(), &"__SMIDVI_DESKTOP_NOTIFY_TEXT__".into())
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

/// Asks the desktop shell to do one safe action through the intercepted link.
pub fn desktop_action(path: &str) {
    let _ = window()
        .location()
        .set_href(&format!("https://smidvi-notify.invalid/{path}"));
}

#[component]
fn PasswordForm(#[prop(optional)] reload: Option<Callback<()>>) -> impl IntoView {
    let w = smidvi();
    let (old, new) = (RwSignal::new(String::new()), RwSignal::new(String::new()));
    let changing = RwSignal::new(false);
    let change = move || {
        w.once(changing, async move {
            let result = w
                .ask(Ask::Password {
                    old: old.get_untracked(),
                    new: new.get_untracked(),
                })
                .await;
            old.try_set(String::new());
            new.try_set(String::new());
            if result.is_some() {
                w.say(t(
                    "Je wachtwoord is veranderd. Andere apparaten zijn uitgelogd.",
                    "Your password was changed. Other devices were signed out.",
                ));
                if let Some(done) = reload {
                    done.run(());
                }
            }
        })
    };
    view! {
            <h2>{t("Wachtwoord", "Password")}</h2>
            <p class="hint">{t("Kies minstens 10 tekens. Je andere apparaten worden uitgelogd.", "Use at least 10 characters. Your other devices will be signed out.")}</p>
            <form class="form" on:submit=move |e| { e.prevent_default(); change() }>
                <input type="text" autocomplete="username" hidden prop:value=move || w.about.with(|a| a.member.as_ref().map(|m| m.name.clone()).unwrap_or_else(|| a.owner.clone())) />
                <label class="field"><span>{t("Huidig wachtwoord", "Current password")}</span><input type="password" autocomplete="current-password" required bind:value=old /></label>
                <label class="field"><span>{t("Nieuw wachtwoord", "New password")}</span><input type="password" autocomplete="new-password" required minlength="10" bind:value=new /></label>
                <div class="row end"><button disabled=changing>{t("Verander wachtwoord", "Change password")}</button></div>
            </form>
    }
}

#[component]
fn SignOut(#[prop(default = false)] member: bool) -> impl IntoView {
    let busy = RwSignal::new(false);
    let error = RwSignal::new("");
    let out = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set("");
        spawn_local(async move {
            if line::post("/api/logout", &SignIn::default()).await.is_err() {
                error.try_set(t(
                    "Je bent mogelijk nog ingelogd. Controleer je verbinding en probeer opnieuw.",
                    "You may still be signed in. Check your connection and try again.",
                ));
                busy.try_set(false);
                return;
            }
            line::end_session();
            spawn_local(push_unsubscribe_browser());
            let _ = window().location().replace("/");
        });
    };
    view! {
        <button type="button" disabled=busy on:click=out>{move || if busy.get(){t("Uitloggen...", "Signing out...")}else if member {t("Uitloggen", "Sign out")} else {t("Log uit", "Sign out")}}</button>
        <span class="bad" role="alert">{error}</span>
    }
}

#[component]
pub fn MemberDevice() -> impl IntoView {
    let w = smidvi();
    view! {
        <Page title=t("Dit apparaat", "This device")>
            <p>{move || w.about.with(|s| s.member.as_ref().map(|m| m.name.clone()))}</p>
            <PasswordForm />
            <SignOut member=true />
            <Show when=move || !in_desktop()><PushSettings /></Show>
        </Page>
    }
}

/// Signing in, and the very first time making the account.
#[component]
pub fn Door(
    setup: bool,
    default_rights: RightsMode,
    #[prop(default = false)] container: bool,
    #[prop(into)] done: Callback<()>,
) -> impl IntoView {
    let hash = window().location().hash().unwrap_or_default();
    let pair_code = if setup {
        String::new()
    } else {
        hash_param(&hash, "pair")
    };
    let with_link = !pair_code.is_empty();
    let start_code = if setup {
        start_code_from_hash(&hash)
    } else {
        pair_code
    };
    let pairing = RwSignal::new(with_link);
    let joining = RwSignal::new(false);
    let prefilled = setup && !start_code.is_empty();
    let code_step = RwSignal::new(setup && !prefilled);
    let initial_language = words::language();
    let language = RwSignal::new(initial_language);
    let temporary = RwSignal::new(false);
    let focus = |selector: &'static str| {
        request_animation_frame(move || {
            if let Ok(Some(el)) = document().query_selector(selector)
                && let Ok(el) = el.dyn_into::<web_sys::HtmlElement>()
            {
                let _ = el.focus();
            }
        })
    };
    let fixed_rights = rights_from_hash(&hash);
    if setup || with_link || !hash_param(&hash, "code").is_empty() {
        crate::pair::forget_link();
    }
    let form = RwSignal::new(SignIn {
        device: device(),
        code: start_code,
        ..Default::default()
    });
    let rights = RwSignal::new(fixed_rights.unwrap_or(default_rights));
    // Full access must be chosen by the installer or explicitly in this form.
    let chosen = RwSignal::new(fixed_rights.is_some() || default_rights == RightsMode::Shielded);
    let (wrong, busy) = (RwSignal::new(String::new()), RwSignal::new(false));
    let enter = move || {
        if busy.get_untracked() {
            return;
        }
        wrong.set(String::new());
        if code_step.get_untracked() {
            if form.with_untracked(|f| f.code.trim().is_empty()) {
                wrong.set(t("Vul je startcode in.", "Enter your setup code.").into());
                focus(".door .setup-code");
                return;
            }
            code_step.set(false);
            focus(".door [autocomplete=username]");
            return;
        }
        if setup && !chosen.get_untracked() {
            wrong.set(
                t(
                    "Kies eerst de toegang voor je AI.",
                    "Choose access for your AI first.",
                )
                .into(),
            );
            focus(".door [name=rights]");
            return;
        }
        busy.set(true);
        if setup {
            form.update(|f| f.mode = Some(rights.get_untracked()));
        }
        spawn_local(async move {
            let path = match (setup, pairing.get_untracked()) {
                (true, _) => "/api/setup",
                (_, true) => "/api/pair",
                _ if joining.get_untracked() => "/api/join",
                _ => "/api/login",
            };
            match line::post(path, &form.get_untracked()).await {
                Ok(())
                    if language.get_untracked() != initial_language
                        && !temporary.get_untracked() =>
                {
                    // Reinitialize settings modules with the selected language after sign-in.
                    crate::pair::forget_link();
                    let _ = window().location().replace("/");
                }
                Ok(()) => done.run(()),
                Err(why) => {
                    let msg = match why {
                        Fault::WrongPassword if setup => {
                            form.update(|f| f.code.clear());
                            code_step.set(true);
                            focus(".door .setup-code");
                            t("De startcode klopt niet. Open de nieuwste startlink of vul de code opnieuw in.", "That setup code did not work. Open the latest setup link or enter the code again.").into()
                        }
                        Fault::Gone if setup => t("Er is al een eigenaar. Herlaad de pagina om in te loggen.", "An owner already exists. Reload the page to sign in.").into(),
                        Fault::BadCode if path=="/api/join" => t("Controleer de uitnodigingscode of vraag om een nieuwe.", "Check your invitation code or ask for a new one.").into(),
                        Fault::Other(ref why) if why=="offline" => t("Controleer je verbinding en probeer opnieuw. Je invoer blijft hier staan.", "Check your connection and try again. Your entries are still here.").into(),
                        _ => words::fault(&why),
                    };
                    wrong.set(msg);
                }
            }
            busy.try_set(false);
        });
    };
    if with_link {
        enter();
    }
    // Redraw just the form. Its mode and typed values never go into the URL or storage.
    move || {
        language.track();
        let first = code_step.get();
        request_animation_frame(|| {
            if let Ok(print) = js_sys::Reflect::get(&window().into(), &"__smidviPrint".into())
                && let Ok(print) = print.dyn_into::<js_sys::Function>()
            {
                let _ = print.call0(&leptos::wasm_bindgen::JsValue::NULL);
            }
        });
        view! {
            <main class="door" class:setup=setup>
                <form class="form" on:submit=move |e| { e.prevent_default(); enter() }>
                    <div class="door-head">
                        <span class="herald" aria-hidden="true" style:--gold=crate::brand::color()></span>
                        <div class="door-language" role="group" aria-label=t("Taal", "Language")>
                            {words::LANGUAGES.into_iter().map(|lang| view! {
                                <button type="button" lang=lang disabled=move || busy.get()
                                    aria-pressed=if lang == words::language() { "true" } else { "false" }
                                    on:click=move |_| {
                                        words::keep("language", lang);
                                        temporary.set(words::kept("language").as_deref()!=Some(lang));
                                        words::select(lang);
                                        wrong.set(String::new());
                                        language.set(lang);
                                        focus(".door-language [aria-pressed=true]");
                                    }>{match lang {"nl"=>"Nederlands","de"=>"Deutsch","fr"=>"Français","es"=>"Español",_=>"English"}}</button>
                            }).collect_view()}
                        </div>
                    </div>
                    <Show when=move || temporary.get()>
                        <p class="hint" role="status">{t("Je browser blokkeert opslag. Deze taal geldt tot je de pagina herlaadt.", "Your browser blocks storage. This language lasts until you reload.")}</p>
                    </Show>
                    <h1>{if first {t("Welkom bij Smidvi", "Welcome to Smidvi")} else if setup { t("Maak je beheerdersaccount", "Create your owner account") } else {crate::brand::name()}}</h1>
                    {first.then(|| view! {
                        <p class="step">{t("Stap 1 van 2 · Startcode", "Step 1 of 2 · Setup code")}</p>
                        <p>{t("Met de startlink van de installatie vul je de code automatisch in. Houd die link privé. De eerste gebruiker beheert deze Smidvi.", "Open the link from installation to fill in the code automatically. Keep the link private. The first person to sign up controls this Smidvi.")}</p>
                        <label class="field"><span>{t("Startcode", "Setup code")}</span><input class="setup-code" type="password" required autocomplete="off" spellcheck="false" prop:value=form.with_untracked(|f| f.code.clone()) on:input=move |e| form.update(|f| f.code = event_target_value(&e).trim().into()) /></label>
                        <details><summary>{t("Waar vind ik de code?", "Where is my code?")}</summary><p>{t("Voer op de server dit commando uit om de startlink te zien.", "Run this command on the server to see the setup link.")} " "<code>"smidvi link"</code></p><p>{t("Je vindt de code ook in het bestand setup-code in de gegevensmap.", "You can also find the code in the setup-code file in the data folder.")}</p></details>
                    })}
                    {(!first).then(move || view! {
                        {setup.then(|| view! {
                            <p class="step">{t("Stap 2 van 2 · Startcode ingevuld", "Step 2 of 2 · Setup code filled in")}</p>
                            <p>{t("Kies een naam en een uniek wachtwoord van minstens 10 tekens. Bewaar het veilig. Daarna kun je een AI koppelen.", "Choose a name and a unique password of at least 10 characters. Keep it safe. Next you can connect an AI.")}</p>
                        })}
                        <Show when=move || pairing.get() fallback=move || view! {
                            <label class="field"><span>{t("Naam", "Name")}</span><input type="text" required autocomplete="username" maxlength="60" prop:value=form.with_untracked(|f| f.name.clone()) autocapitalize="off" on:input=move |e| form.update(|f| f.name = event_target_value(&e)) /></label>
                            <label class="field"><span>{t("Wachtwoord", "Password")}</span><input type="password" required prop:value=move || form.with(|f| f.password.clone()) minlength=move || if setup || joining.get() { "10" } else { "1" } autocomplete=move || if setup || joining.get() { "new-password" } else { "current-password" } on:input=move |e| form.update(|f| f.password = event_target_value(&e)) /></label>
                        }>
                            <p>{t("Maak een koppelcode op een apparaat waar je al bent ingelogd: Instellingen, Apparaat koppelen.", "Make a pairing code on a device that is already signed in: Settings, Pair a device.")}</p>
                            <label class="field"><span>{t("Koppelcode", "Pairing code")}</span><input type="text" class="code" required maxlength="12" autocomplete="one-time-code" autocapitalize="characters" spellcheck="false" placeholder="XXXX-XXXX" prop:value=move || form.with(|f| f.code.clone()) on:input=move |e| form.update(|f| f.code = event_target_value(&e)) /></label>
                        </Show>
                        {setup.then(|| view! {
                            {fixed_rights.map(|r| view! {
                               <p class="hint">{match r {
                                  RightsMode::Shielded => t("Afgeschermd gekozen. Elke agent werkt in een aparte omgeving.", "Shielded access selected. Each agent works in a separate environment."),
                                  RightsMode::Full if container => t("Volledige toegang tot bestanden en programma’s binnen de container. Ga alleen verder als je dit vertrouwt.", "Full access to files and programs in the container. Continue only if you trust this setup."),
                                  RightsMode::Full => t("Volledige toegang tot je bestanden en programma’s. Ga alleen verder als je dit vertrouwt.", "Full access to your files and programs. Continue only if you trust this setup.")
                               }}</p>
                            })}
                            {fixed_rights.is_none().then(|| view! {
                                <fieldset class="form">
                                    <legend>{t("Rechten voor AI-programma's", "Rights for AI programs")}</legend>
                                    <label class="pick pick-radio">
                                        <input type="radio" name="rights" required prop:checked=move || chosen.get() && rights.get() == RightsMode::Shielded on:change=move |_| {chosen.set(true);rights.set(RightsMode::Shielded);} />
                                        <span>{t("Afgeschermd", "Shielded")}<small>{t("Elke agent werkt apart. Kies dit als Docker en Smidvi Boxes zijn geïnstalleerd.", "Each agent works separately. Choose this if Docker and Smidvi Boxes are installed.")}</small></span>
                                    </label>
                                    <label class="pick pick-radio">
                                        <input type="radio" name="rights" required prop:checked=move || chosen.get() && rights.get() == RightsMode::Full on:change=move |_| {chosen.set(true);rights.set(RightsMode::Full);} />
                                        <span>{t("Volledige rechten", "Full rights")}<small>{if container {
                                            t("AI-programma’s kunnen alle bestanden en programma’s van de container gebruiken. Kies dit alleen voor vertrouwde software.", "AI programs can use the container’s files and programs. Choose this only for software you trust.")
                                        } else {
                                            t("AI-programma's draaien als jij op deze computer en kunnen je lokale bestanden en programma's bedienen. Kies dit alleen voor programma's die je vertrouwt.", "AI programs run as you on this computer and can use your local files and programs. Choose this only for programs you trust.")
                                        }}</small></span>
                                    </label>
                                </fieldset>
                            })}
                        })}
                        <Show when=move || joining.get()>
                            <label class="field"><span>{t("Uitnodigingscode", "Invitation code")}</span>
                                <input type="password" required prop:value=form.with_untracked(|f| f.code.clone()) autocomplete="one-time-code" spellcheck="false" on:input=move |e| form.update(|f| f.code = event_target_value(&e).trim().into()) />
                            </label>
                            <p class="hint">{t("Kies een eigen naam en een nieuw wachtwoord van minstens 10 tekens.", "Choose your own name and a new password of at least 10 characters.")}</p>
                        </Show>
                    })}
                    <p class="hint bad" role="alert">{wrong}</p>
                    <button class="main" disabled=busy>{move || if busy.get() {t("Even wachten...", "Please wait...")} else if first {t("Verder", "Continue")} else if setup || joining.get() { t("Account maken", "Create account") } else if pairing.get() { t("Koppel dit apparaat", "Pair this device") } else { t("Log in", "Sign in") }}</button>
                    {(setup && !first).then(|| view! {
                        <button type="button" class="quiet" disabled=busy on:click=move |_| {
                            wrong.set(String::new());
                            code_step.set(true);
                            focus(".door .setup-code");
                        }>{t("Startcode wijzigen", "Change setup code")}</button>
                    })}
                    {(!setup).then(|| view! {
                        <button type="button" class="quiet" disabled=busy on:click=move |_| {
                            form.update(|f| { f.code.clear(); f.password.clear(); });
                            pairing.set(false);
                            joining.update(|j| *j = !*j);
                            wrong.set(String::new());
                        }>{move || if joining.get() { t("Inloggen met wachtwoord", "Sign in with a password") } else { t("Uitnodiging gebruiken", "Use an invitation") }}</button>
                        <button type="button" class="quiet" disabled=busy on:click=move |_| { joining.set(false); form.update(|f| { f.code.clear(); f.name.clear(); f.password.clear(); }); pairing.update(|p| *p = !*p); wrong.set(String::new()); }>{move || if pairing.get() { t("Inloggen met wachtwoord", "Sign in with a password") } else { t("Koppelcode gebruiken", "Use a pairing code") }}</button>
                    })}
                </form>
            </main>
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_link_can_fill_in_the_start_code() {
        assert_eq!(
            start_code_from_hash("#code=645ebb5203721ec3"),
            "645ebb5203721ec3"
        );
        assert_eq!(start_code_from_hash("#code=abc<script>"), "abc");
        assert_eq!(start_code_from_hash(""), "");
        assert_eq!(start_code_from_hash("#other=123"), "");
        assert_eq!(
            start_code_from_hash("#code=645ebb5203721ec3&rights=full"),
            "645ebb5203721ec3"
        );
        assert_eq!(
            rights_from_hash("#code=abc&rights=full"),
            Some(RightsMode::Full)
        );
        assert_eq!(
            rights_from_hash("#rights=shielded"),
            Some(RightsMode::Shielded)
        );
        assert_eq!(rights_from_hash("#code=abc"), None);
        assert_eq!(hash_param("code=1&rights=full", "rights"), "full");
    }

    #[test]
    fn missing_or_unknown_brain_is_not_treated_as_known() {
        let brains = vec![
            Brain {
                id: "claude".into(),
                name: "Claude".into(),
                ..Default::default()
            },
            Brain {
                id: "qwen_token_plan".into(),
                name: "Qwen".into(),
                ..Default::default()
            },
        ];
        assert!(!known_brain(&brains, ""));
        assert!(!known_brain(&brains, "qwen-token-plan"));
        assert!(known_brain(&brains, "claude"));
        assert!(known_brain(&brains, "qwen_token_plan"));
    }
}
