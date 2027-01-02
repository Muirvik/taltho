//! Dutch and English source strings, with the shared translation catalog.

use std::cell::Cell;

use js_sys::{Date, Object, Reflect};
use leptos::prelude::window;
use smidvi_shared::{Fault, Service, Time};

#[path = "../../locales/lookup.rs"]
mod catalog;
pub use catalog::LANGUAGES;
thread_local! {
    static LANGUAGE: Cell<&'static str> = const { Cell::new("en") };
}

pub fn pick() {
    let value = kept("language").or_else(|| {
        Reflect::get(&window(), &"__SMIDVI_DESKTOP_LANG__".into())
            .ok()
            .and_then(|v| v.as_string())
    });
    let lang = match value.as_deref() {
        Some("system") => window().navigator().language().unwrap_or_default(),
        _ => value.unwrap_or_default(),
    };
    select(&lang);
}

pub fn select(tag: &str) {
    LANGUAGE.set(catalog::normalize(tag));
    if let Some(root) = leptos::prelude::document().document_element() {
        let _ = root.set_attribute("lang", language());
    }
}

pub fn dutch() -> bool {
    language() == "nl"
}

pub fn t(nl: &'static str, en: &'static str) -> &'static str {
    if dutch() {
        nl
    } else {
        catalog::lookup(language(), en).unwrap_or(en)
    }
}

pub fn starter_matches(s: &smidvi_shared::Starter, voice: &str) -> bool {
    voice == s.voice_nl
        || voice == s.voice_en
        || LANGUAGES
            .iter()
            .any(|lang| catalog::lookup(lang, s.voice_en) == Some(voice))
}

pub fn language() -> &'static str {
    LANGUAGE.get()
}

pub fn kept(key: &str) -> Option<String> {
    window().local_storage().ok()??.get_item(key).ok()?
}

pub fn keep(key: &str, value: &str) {
    if let Ok(Some(s)) = window().local_storage() {
        let _ = if value.is_empty() {
            s.remove_item(key)
        } else {
            s.set_item(key, value)
        };
    }
}

pub fn fault(f: &Fault) -> String {
    match f {
        Fault::Gone => t("Dit bestaat niet meer.", "This no longer exists."),
        Fault::Empty => t("Er ontbreekt nog iets.", "Something is still missing."),
        Fault::TooLong => t(
            "Dit is te lang of te groot.",
            "This is too long or too large.",
        ),
        Fault::Most(n) => {
            return format!(
                "{} {n} {}",
                t(
                    "Dit is te lang: gebruik hooguit",
                    "This is too long: use at most"
                ),
                t("tekens.", "characters.")
            );
        }
        Fault::NoBrain => t(
            "Kies eerst een geldige AI voor deze agent.",
            "Choose a valid AI for this agent first.",
        ),
        Fault::WrongPassword => t(
            "Dat klopt niet. Controleer wat je invulde.",
            "That is not right. Check what you entered.",
        ),
        Fault::BadCode => t(
            "Deze koppelcode klopt niet of is verlopen. Maak een nieuwe code op je andere apparaat.",
            "This pairing code is wrong or has expired. Make a new code on your other device.",
        ),
        Fault::WeakPassword => t(
            "Kies een wachtwoord van 10 tekens of meer.",
            "Choose a password of 10 characters or more.",
        ),
        Fault::BadTime => t(
            "Deze tijd kan niet, of is al voorbij.",
            "This time is not possible, or already over.",
        ),
        Fault::LastMember => t(
            "Een kanaal heeft minstens één agent nodig.",
            "A channel needs at least one agent.",
        ),
        Fault::TooMany => t(
            "Te veel tegelijk. Wacht een minuut.",
            "Too much at once. Wait a minute.",
        ),
        Fault::Other(text) if text.starts_with("member chats are blocked for this agent") => {
            if text.contains("sudo") {
                t("Lidchat geblokkeerd. De eigenaar moet eerst sudo voor deze agent uitzetten.", "Member chat blocked. The owner must disable sudo for this agent.")
            } else if text.contains("local login") {
                t("Lidchat geblokkeerd. Lokale aanmelding mag niet worden gedeeld.", "Member chat blocked. Local sign-in cannot be shared.")
            } else {
                t("Lidchat geblokkeerd. Kies een afgeschermde agent. Dit programma kan mogelijk bestanden van de eigenaar lezen.", "Member chat blocked. Choose a shielded agent. This program may be able to read owner files.")
            }
        }
        Fault::Other(text) if text == "this file content already belongs to another owner or chat" => {
            t("Dit bestand kan niet aan deze chat worden gekoppeld. Kies een ander bestand.", "This file cannot be attached to this chat. Choose another file.")
        }
        Fault::Other(text) if text == "offline" => {
            t("Geen verbinding met Smidvi.", "No connection to Smidvi.")
        }
        Fault::Other(text) => return detail(text),
    }
    .into()
}

/// English keeps the exact line of the server, which can name a limit or a file.
fn in_words(text: &str, said: &str) -> String {
    if language() == "en" { text } else { said }.into()
}

/// What Smidvi itself says in English. Words of an AI program stay as they are.
fn detail(text: &str) -> String {
    let dutch = match text {
        "Attachments are disabled for this chat." => {
            return t(
                "Bijlagen staan uit voor deze chat.",
                "Attachments are disabled for this chat.",
            )
            .into();
        }
        "Could not stop the workspace." => {
            return t(
                "De werkruimte kon niet worden gestopt.",
                "Could not stop the workspace.",
            )
            .into();
        }
        "this task is no longer waiting" => {
            return t(
                "Deze taak wacht niet meer.",
                "This task is no longer waiting.",
            )
            .into();
        }
        "choose another agent" => {
            return t("Kies een andere agent.", "Choose another agent.").into();
        }
        "the program stopped" => "Het programma is gestopt.",
        "the upload stopped halfway" => "Het versturen van het bestand stopte halverwege.",
        "the upload was too slow" => "Het versturen van het bestand ging te langzaam.",
        "the file could not be saved" => "Het bestand kon niet worden bewaard.",
        "Smidvi could not read or write its data" => {
            "Smidvi kon de gegevens niet lezen of bewaren."
        }
        "it gave no session" => "Het gesprek kon niet beginnen.",
        "Authentication required" => "Inloggen is nodig.",
        "the rights of Smidvi are not set or cannot be read" => {
            "De rechten van Smidvi zijn niet ingesteld of niet leesbaar."
        }
        "this AI account is not connected" => "Dit AI-account is nog niet verbonden.",
        "this account is not connected" => "Dit AI-account is nog niet verbonden.",
        "the account changed while it was being checked; check it again" => {
            "Het account veranderde tijdens de controle. Controleer het nog een keer."
        }
        "the account kept changing while it was being checked; check it again" => {
            "Het account bleef veranderen tijdens de controle. Controleer het nog een keer."
        }
        "this AI account does not fit this brain" => "Dit account past niet bij dit AI-programma.",
        "this AI account does not fit this brain." => "Dit account past niet bij dit AI-programma.",
        "this service uses an API key in Smidvi; add a key instead of a browser login" => {
            "Deze dienst gebruikt in Smidvi een sleutel. Voeg een sleutel toe in plaats van een browserlogin."
        }
        "this service uses an API key" => "Deze dienst gebruikt een sleutel.",
        "a secret is missing from the vault" => "Een geheim ontbreekt in de kluis.",
        "a secret is not text" => "Een geheim in de kluis is geen tekst.",
        "a secret could not be read" => "Een geheim in de kluis kon niet worden gelezen.",
        "a secret name is uppercase letters, numbers and underscores" => {
            "Een naam van een geheim gebruikt hoofdletters, cijfers en liggende streepjes."
        }
        "a secret name is uppercase letters, numbers and underscores." => {
            "Een naam van een geheim gebruikt hoofdletters, cijfers en liggende streepjes."
        }
        "the login program is not waiting for a code" => {
            "Het inlogprogramma wacht niet op een code."
        }
        "this login is still waiting" => "Deze login is nog bezig.",
        "the login is empty" => "De login is leeg.",
        "the login took too long; start it again" => {
            "Het inloggen duurde te lang. Start het opnieuw."
        }
        "the login was stopped by a restart; start it again" => {
            "Smidvi startte opnieuw tijdens het inloggen. Start het opnieuw."
        }
        "Qwen needs both a service address and a model" => {
            "Vul voor Qwen een adres van de dienst en een model in."
        }
        "Enter an endpoint URL starting with https:// or http://" => {
            "Vul een endpoint-URL in die begint met https:// of http://."
        }
        "only a key account can be edited" => {
            "Alleen een account met API-sleutel kan worden aangepast."
        }
        "choose at most 100 models" => "Kies hooguit 100 modellen.",
        "this account does not match the selected service" => {
            "Dit account hoort niet bij de gekozen dienst."
        }
        "choose one of the known providers" => "Kies een van de bekende aanbieders.",
        "the service address must start with https:// or http://" => {
            "Het adres van de dienst moet beginnen met https:// of http://."
        }
        "only a login can be retried" => "Alleen een login kan opnieuw worden gestart.",
        "this agent may not use this SSH server" => {
            "Deze agent mag deze SSH-server niet gebruiken."
        }
        "the server key is not checked yet; fetch the key of the server first" => {
            "De sleutel van de server is nog niet gecontroleerd. Haal eerst de sleutel van de server op."
        }
        "the host key does not match what the server offers; check the fingerprint" => {
            "De sleutel wijkt af van wat de server aanbiedt. Controleer de vingerafdruk."
        }
        _ if text.starts_with("the server key changed;") => {
            return in_words(
                text,
                t(
                    "De sleutel van de server is veranderd. Maak verbinding pas na controle van de nieuwe sleutel.",
                    "The key of the server has changed. Connect only after checking the new key.",
                ),
            );
        }
        "the vault key is missing while encrypted secrets or logins exist; restore keys/vault.key from a back-up" => {
            "De sleutel van de kluis ontbreekt terwijl er versleutelde gegevens zijn. Zet keys/vault.key terug uit een back-up."
        }
        "the vault key is missing" => {
            "De sleutel van de kluis ontbreekt. Zet keys/vault.key terug uit een back-up."
        }
        "the vault key is damaged" => "De sleutel van de kluis is beschadigd.",
        "the vault key is damaged; restore keys/vault.key from a back-up" => {
            "De sleutel van de kluis is beschadigd. Zet keys/vault.key terug uit een back-up."
        }
        "the shielded computer is not available; start smidvi boxes" => {
            "De afgeschermde computer is niet beschikbaar. Start smidvi boxes."
        }
        "the computer is full" => "De schijf van de computer is vol.",
        "its computer was not made yet" => "De computer van deze agent bestaat nog niet.",
        "its computer is not running" => "De computer van deze agent staat niet aan.",
        "the boxes part did not answer in time" => "De computer reageerde niet op tijd.",
        "the boxes part closed the connection" => "De computer sloot de verbinding.",
        "docker is not available: No such file or directory (os error 2)" => {
            "Docker is niet gevonden. Start smidvi boxes op een computer met Docker."
        }
        _ if text.starts_with("the computer image ") => {
            return in_words(
                text,
                t(
                    "De image voor afgeschermde computers is niet gevonden. Draai smidvi update, of installeer Smidvi opnieuw.",
                    "The image for shielded computers was not found. Run smidvi update, or install Smidvi again.",
                ),
            );
        }
        "a skill name uses lowercase letters, digits and hyphens, up to 64" => {
            "Een naam van een skill gebruikt kleine letters, cijfers en streepjes, hooguit 64 tekens."
        }
        _ if text.starts_with("a skill description is") => {
            return in_words(
                text,
                t(
                    "Een beschrijving is 1 tot 300 tekens.",
                    "A description is 1 to 300 characters.",
                ),
            );
        }
        _ if text.starts_with("a skill text is") => {
            return in_words(
                text,
                t(
                    "De tekst van een skill is te lang of leeg.",
                    "The text of a skill is too long or empty.",
                ),
            );
        }
        _ if text.starts_with("a skill named ") => {
            return in_words(
                text,
                t(
                    "Er bestaat al een skill met deze naam.",
                    "A skill with this name already exists.",
                ),
            );
        }
        _ if text.starts_with("a library path") || text.starts_with("the library has") => {
            return in_words(
                text,
                t(
                    "De bibliotheek heeft een onveilig pad. Deze skill kan niet worden gelezen.",
                    "The library has an unsafe path. This skill cannot be read.",
                ),
            );
        }
        "SKILL.md must start with ---, then name and description, then ---" => {
            "SKILL.md moet beginnen met ---, dan een naam en beschrijving, en dan ---."
        }
        "SKILL.md is missing the closing --- after name and description" => {
            "In SKILL.md ontbreekt de afsluitende --- na naam en beschrijving."
        }
        "SKILL.md is not valid UTF-8" => "SKILL.md is geen geldige tekst.",
        _ if text.starts_with("SKILL.md must be") => {
            return in_words(
                text,
                t(
                    "SKILL.md is te groot of leeg.",
                    "SKILL.md is too large or empty.",
                ),
            );
        }
        "the zip has an unsafe path" => "De zip bevat een onveilig pad.",
        "the zip has a path outside its folder" => "De zip bevat een pad buiten de eigen map.",
        "the zip contains a symbolic link" => {
            "De zip bevat een symbolische koppeling. Dat mag niet."
        }
        "the zip contains a special file" => "De zip bevat een bijzonder bestand. Dat mag niet.",
        "a password protected zip is not supported" => {
            "Een zip met een wachtwoord wordt niet ondersteund."
        }
        "the zip has more than one SKILL.md" => "De zip bevat meer dan een SKILL.md.",
        "the zip has no SKILL.md" => "De zip bevat geen SKILL.md.",
        "this is not a readable zip file" => "Dit is geen leesbare zip.",
        _ if text.starts_with("the zip is larger than")
            || text.starts_with("the zip unpacks much larger") =>
        {
            return in_words(
                text,
                t(
                    "De zip is te groot of zou te ver uitpakken.",
                    "The zip is too large, or would unpack too far.",
                ),
            );
        }
        _ if text.starts_with("a file in the zip is larger") => {
            return in_words(
                text,
                t(
                    "Een bestand in de zip is te groot.",
                    "A file in the zip is too large.",
                ),
            );
        }
        _ if text.starts_with("a zip may have at most") => {
            return in_words(
                text,
                t(
                    "De zip bevat te veel bestanden.",
                    "The zip contains too many files.",
                ),
            );
        }
        _ if text.starts_with("a zip must be") => {
            return in_words(
                text,
                t(
                    "De zip is te groot of leeg.",
                    "The zip is too large or empty.",
                ),
            );
        }
        "this device has no push subscription" => "Dit toestel heeft nog geen pushabonnement.",
        "the push subscription has expired" => {
            "Dit toestel was niet meer aangemeld. Zet meldingen opnieuw aan."
        }
        "the push subscription could not be read" | "the push key is not available" => {
            "De sleutel in de kluis kon niet worden gelezen. Zet meldingen opnieuw aan."
        }
        "address is not public" | "address could not be resolved" => {
            "Het adres van de pushdienst is niet bereikbaar."
        }
        "timeout" | "connection failed" | "secure connection failed" => {
            "De pushdienst was niet bereikbaar."
        }
        _ if text.starts_with("the push service answered") => {
            return in_words(
                text,
                t(
                    "De pushdienst weigerde de melding.",
                    "The push service refused the notification.",
                ),
            );
        }
        _ if text.starts_with("GitHub answered") || text == "the skill could not be read" => {
            return in_words(
                text,
                t(
                    "Deze skill kon niet bij GitHub worden opgehaald.",
                    "This skill could not be fetched from GitHub.",
                ),
            );
        }
        "that library skill is too large" => "Deze skill is te groot.",
        "the zip has the same file twice" => "De zip bevat twee keer hetzelfde bestand.",
        "a file in the zip is damaged" | "a file in the zip could not be read" => {
            "Een bestand in de zip is beschadigd."
        }
        "notifications are off for this device" => "Meldingen staan uit op dit toestel.",
        _ if text.starts_with("a push address")
            || text.starts_with("the push host")
            || text.starts_with("the push address") =>
        {
            return in_words(
                text,
                t(
                    "Het adres van de pushdienst is ongeldig of niet openbaar.",
                    "The address of the push service is not valid or not public.",
                ),
            );
        }
        _ if text.starts_with("the push public key")
            || text.starts_with("the push auth secret") =>
        {
            return in_words(
                text,
                t(
                    "De sleutels van het pushabonnement zijn ongeldig.",
                    "The keys of the push subscription are not valid.",
                ),
            );
        }
        _ if text.starts_with("the skill could not be fetched from GitHub") => {
            return in_words(
                text,
                t(
                    "Deze skill kon niet bij GitHub worden opgehaald.",
                    "This skill could not be fetched from GitHub.",
                ),
            );
        }
        _ if text.starts_with("no public address is set for Smidvi") => {
            return in_words(
                text,
                t(
                    "Er is nog geen openbaar adres voor push ingesteld. Zet [push] public_url in smidvi.toml.",
                    "No public address for push is set yet. Set [push] public_url in smidvi.toml.",
                ),
            );
        }
        _ if text.starts_with("ssh is not available")
            || text.starts_with("ssh-keygen is not available")
            || text.starts_with("ssh-keyscan is not available") =>
        {
            return in_words(
                text,
                t(
                    "SSH-programma's zijn niet geïnstalleerd op deze computer.",
                    "SSH programs are not installed on this computer.",
                ),
            );
        }
        "the SSH connection did not answer in time" => "De SSH-verbinding antwoordde niet op tijd.",
        "the SSH server refused the connection" => "De SSH-server weigerde de verbinding.",
        "an agent cannot be its own subagent" => "Een agent kan geen sub-agent van zichzelf zijn.",
        "subagents can only belong to a main agent" => {
            "Een sub-agent kan alleen onder een hoofdagent hangen."
        }
        "an agent with subagents cannot become a subagent" => {
            "Een hoofdagent met sub-agents kan zelf geen sub-agent worden."
        }
        "rights per agent need full rights for Smidvi first" => {
            "Rechten per agent kunnen pas als Smidvi volledige rechten heeft."
        }
        "this agent has full rights. Tick full rights for this member too, or turn full rights off for the agent" => {
            "Deze agent heeft volledige rechten. Vink dat ook voor dit lid aan, of zet volledige rechten bij de agent uit."
        }
        "local login is only available with full rights" => {
            "Lokale aanmelding is alleen beschikbaar bij volledige rechten."
        }
        "that agent is a subagent of another agent" => {
            "Die agent is een sub-agent van een andere agent."
        }
        "a subagent cannot start another thread" => {
            "Een sub-agent kan zelf geen nieuwe thread starten."
        }
        _ => return text.into(),
    };
    if self::dutch() {
        dutch
    } else {
        catalog::lookup(language(), text).unwrap_or(text)
    }
    .into()
}

/// Turns a raw failure line into one ordinary sentence. Raw text stays available
/// separately, behind "More details".
pub fn plain_error(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("permission denied") || lower.contains("publickey") {
        t(
            "De server weigerde de sleutel van deze agent.",
            "The server refused this agent's key.",
        )
        .into()
    } else if lower.contains("connection refused") || lower.contains("no route to host") {
        t(
            "De server is niet bereikbaar op dit adres en deze poort.",
            "The server cannot be reached at this address and port.",
        )
        .into()
    } else if lower.contains("timed out") || lower.contains("timeout") {
        t(
            "De server antwoordde niet op tijd.",
            "The server did not answer in time.",
        )
        .into()
    } else if lower.contains("host key") || lower.contains("identification has changed") {
        t(
            "De sleutel van de server klopt niet.",
            "The server's host key does not match.",
        )
        .into()
    } else if lower.contains("has no internet access") {
        t(
            "De server is niet bereikbaar omdat internet uitstaat voor deze agent. Zet Internet en Thuisnetwerk aan.",
            "The server cannot be reached because internet is off for this agent. Turn on Internet and Local network.",
        )
        .into()
    } else if lower.contains("own network is closed")
        || lower.contains("own network open")
        || lower.contains("local network")
    {
        t(
            "De server is niet bereikbaar omdat thuisnetwerk uitstaat voor deze agent. Zet Thuisnetwerk aan.",
            "The server cannot be reached because local network is off for this agent. Turn on Local network.",
        )
        .into()
    } else if lower.contains("ssh is not available")
        || lower.contains("ssh-keygen is not available")
        || lower.contains("ssh-keyscan is not available")
    {
        t(
            "SSH-programma's zijn niet geïnstalleerd op deze computer.",
            "SSH programs are not installed on this computer.",
        )
        .into()
    } else {
        t(
            "De verbinding testen lukte niet.",
            "Testing the connection failed.",
        )
        .into()
    }
}

/// A notice in a message: what it means, and the detail when there is one.
pub fn notice(text: &str) -> (String, String) {
    let (code, detail) = text.split_once(' ').unwrap_or((text, ""));
    let means = match code {
        "#stopped" => t("Gestopt", "Stopped"),
        "#reassigned" => {
            return (
                t(
                    "Overgedragen aan een andere agent",
                    "Handed over to another agent",
                )
                .into(),
                detail.into(),
            );
        }
        "#restarted" => t(
            "Smidvi startte opnieuw tijdens dit antwoord. Vraag het gerust nog eens.",
            "Smidvi restarted during this answer. Just ask again.",
        ),
        "#empty" => t(
            "Er kwam geen antwoord. Probeer het nog eens.",
            "There was no answer. Try again.",
        ),
        "#refused" => t(
            "Het AI-model wil dit niet beantwoorden.",
            "The AI does not want to answer this.",
        ),
        "#limit" => t(
            "Het antwoord was te lang en is afgebroken. Zeg \"ga verder\" voor de rest.",
            "The answer was too long and got cut off. Say \"go on\" for the rest.",
        ),
        "#not_saved" => t(
            "Dit antwoord kon niet worden bewaard en is weg zodra je de app opnieuw opent.",
            "This answer could not be saved, and is gone once you open the app again.",
        ),
        "#silent" => t(
            "Het AI-model gaf geen teken van leven meer en is gestopt.",
            "The AI gave no sign of life any more and was stopped.",
        ),
        "#hops" => t(
            "De agents wachten op jou, zodat ze elkaar niet eindeloos blijven aanspreken.",
            "The agents wait for you, so that they do not keep calling each other.",
        ),
        "#sign_in" => t(
            "Deze AI is nog niet gekoppeld. Koppel hem onder AI-accounts en kies hem daarna bij Agent aanpassen.",
            "This AI is not connected yet. Connect it under AI accounts, then choose it under Edit agent.",
        ),
        "#no_brain" => t(
            "Deze agent heeft nog geen geldige AI. Open Agent aanpassen en kies een AI.",
            "This agent has no valid AI yet. Open Edit agent and choose an AI.",
        ),
        "#brain" => t(
            "Het AI-programma gaf een fout.",
            "The AI program gave an error.",
        ),
        "#box" => t(
            "De afgeschermde computer kon niet starten.",
            "The shielded computer could not start.",
        ),
        "#rights" => t(
            "De rechten zijn niet ingesteld of niet leesbaar. Er start niets tot de eigenaar dit in de instellingen kiest.",
            "The rights are not set or cannot be read. Nothing starts until the owner chooses in the settings.",
        ),
        "#vault" => t(
            "De kluis of het AI-account kon niet worden gebruikt.",
            "The vault or AI account could not be used.",
        ),
        "#quota" => {
            let (until, text) = detail.split_once('\t').unwrap_or((detail, ""));
            let limit = t(
                "De limiet van dit AI-account is bereikt.",
                "This AI account reached its limit.",
            );
            let means = match until.parse::<Time>() {
                Ok(at) if at > 0 => {
                    format!("{limit} {} {}.", t("Weer vrij", "Free again"), moment(at))
                }
                _ => limit.to_string(),
            };
            return (means, self::detail(text));
        }
        "#pool_empty" => t(
            "Deze agent gebruikt een pool, maar er is geen vrij account. Koppel er een onder AI-accounts.",
            "This agent uses a pool, but there is no free account. Connect one under AI accounts.",
        ),
        "#workflow_wait" => {
            return (
                format!(
                    "{} {detail} {}",
                    t("Stap", "Step"),
                    t(
                        "wacht op je akkoord, bij Workflows.",
                        "waits for your approval, under Workflows."
                    )
                ),
                String::new(),
            );
        }
        "#workflow_agent" => t(
            "De agent van deze stap bestaat niet meer.",
            "The agent of this step no longer exists.",
        ),
        "#changed" => t(
            "De agent is gewijzigd tijdens deze stap.",
            "The agent was changed during this step.",
        ),
        "#failover" => {
            let pool = detail.ends_with("\tpool");
            let mut fields = detail.split('\t');
            let brain = fields.next().unwrap_or("").trim();
            let model = fields.next().unwrap_or("").trim();
            let account = fields.next().unwrap_or("").trim();
            let mut who = brain.to_string();
            if !model.is_empty() && model != "-" && model != "default" {
                if !who.is_empty() {
                    who.push_str(" · ");
                }
                who.push_str(model);
            }
            if !account.is_empty() && account != "-" {
                if !who.is_empty() {
                    who.push_str(" · ");
                }
                who.push_str(account);
            }
            let title = if pool {
                t(
                    "Een ander account uit de pool nam over.",
                    "Another account of the pool took over.",
                )
            } else {
                t(
                    "Hoofdmodel viel uit; reservemodel nam over.",
                    "Primary model failed; backup model took over.",
                )
            };
            if who.is_empty() {
                return (title.into(), String::new());
            }
            return (format!("{title} ({who})"), String::new());
        }
        _ => return (text.into(), String::new()),
    };
    (means.into(), self::detail(detail))
}

// Time

fn date(at: Time) -> Date {
    Date::new(&(at as f64).into())
}

pub fn now() -> Time {
    Date::now() as Time
}

fn say(at: Time, how: &[(&str, &str)]) -> String {
    let options = Object::new();
    for (k, v) in how {
        let _ = Reflect::set(&options, &(*k).into(), &(*v).into());
    }
    date(at)
        .to_locale_string(t("nl-NL", "en-GB"), &options)
        .into()
}

fn day(at: Time) -> i64 {
    let d = date(at);
    (at - (d.get_timezone_offset() * 60_000.0) as i64).div_euclid(86_400_000)
}

pub fn clock(at: Time) -> String {
    say(at, &[("hour", "2-digit"), ("minute", "2-digit")])
}

/// `Vandaag`, `Gisteren` or a date.
pub fn day_name(at: Time) -> String {
    match day(now()) - day(at) {
        0 => t("Vandaag", "Today").into(),
        1 => t("Gisteren", "Yesterday").into(),
        2..=6 => say(at, &[("weekday", "long")]),
        n if n < 300 => say(at, &[("day", "numeric"), ("month", "long")]),
        _ => say(
            at,
            &[("day", "numeric"), ("month", "long"), ("year", "numeric")],
        ),
    }
}

/// An amount with its currency, as this language writes it.
pub fn money(amount: f64, currency: &str) -> String {
    let cents = (amount.max(0.0) * 100.0).round() as u64;
    let (group, point) = match language() {
        "fr" => ("\u{202f}", ","),
        "en" => (",", "."),
        _ => (".", ","),
    };
    let whole = (cents / 100).to_string();
    let mut text = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            text.push_str(group);
        }
        text.push(c);
    }
    let sign = match currency {
        "USD" => "US$",
        "EUR" => "€",
        "GBP" => "£",
        other => other,
    };
    format!("{sign} {text}{point}{:02}", cents % 100)
}

pub fn same_day(a: Time, b: Time) -> bool {
    day(a) == day(b)
}

/// Short, for a list: the time today, and the day before that.
pub fn short(at: Time) -> String {
    match day(now()) - day(at) {
        0 => clock(at),
        1..=6 => say(at, &[("weekday", "short")]),
        _ => say(at, &[("day", "numeric"), ("month", "short")]),
    }
}

/// A moment that is still to come: the day when it is not today, and the time.
pub fn short_ahead(at: Time) -> String {
    match day(at) - day(now()) {
        0 => clock(at),
        1 => format!("{} {}", t("Morgen", "Tomorrow"), clock(at)),
        2..=6 => say(
            at,
            &[
                ("weekday", "short"),
                ("hour", "2-digit"),
                ("minute", "2-digit"),
            ],
        ),
        _ => say(at, &[("day", "numeric"), ("month", "short")]),
    }
}

pub fn service(s: Service) -> &'static str {
    match s {
        Service::Claude => "Claude",
        Service::Codex => "Codex",
        Service::Antigravity => "Antigravity",
        Service::Opencode => "OpenCode",
        Service::Qwen | Service::QwenTokenPlan => "Qwen",
    }
}

const MOMENT: [(&str, &str); 5] = [
    ("weekday", "short"),
    ("day", "numeric"),
    ("month", "short"),
    ("hour", "2-digit"),
    ("minute", "2-digit"),
];

pub fn moment(at: Time) -> String {
    say(at, &MOMENT)
}

/// The same moment on the clock of another time zone.
pub fn moment_in(at: Time, zone: &str) -> String {
    let mut how = MOMENT.to_vec();
    if !zone.is_empty() {
        how.push(("timeZone", zone));
    }
    say(at, &how)
}

/// For `<input type="datetime-local">` in a time zone, and back.
pub fn field(at: Time, zone: &str) -> String {
    let options = Object::new();
    let how = [
        ("year", "numeric"),
        ("month", "2-digit"),
        ("day", "2-digit"),
        ("hour", "2-digit"),
        ("minute", "2-digit"),
        ("timeZone", zone),
    ];
    for (k, v) in how.iter().filter(|(_, v)| !v.is_empty()) {
        let _ = Reflect::set(&options, &(*k).into(), &(*v).into());
    }
    // Swedish writes it as 2026-12-28 14:05.
    String::from(date(at).to_locale_string("sv-SE", &options)).replace(' ', "T")
}

pub fn from_field(text: &str, zone: &str) -> Option<Time> {
    let utc = |text: &str| {
        let at = Date::new(&format!("{}:00Z", text.get(..16)?).into()).get_time();
        (!at.is_nan()).then_some(at as Time)
    };
    let asked = utc(text)?;
    let mut at = asked;
    // Twice, for a time close to the start or end of summer time.
    for _ in 0..2 {
        at = asked - (utc(&field(at, zone))? - at / 60_000 * 60_000);
    }
    Some(at)
}

pub fn size(bytes: u64) -> String {
    match bytes {
        0..1000 => format!("{bytes} B"),
        1000..1_000_000 => format!("{} KB", bytes / 1000),
        _ => {
            let mb = format!("{:.1} MB", bytes as f64 / 1e6);
            if language() != "en" {
                mb.replace('.', ",")
            } else {
                mb
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_use_the_same_tags_and_catalog() {
        for (tag, label) in [
            ("de-AT", "Einstellungen"),
            ("fr_CA", "Paramètres"),
            ("es-MX", "Ajustes"),
            ("NL-be", "Instellingen"),
            ("unknown", "Settings"),
        ] {
            LANGUAGE.set(catalog::normalize(tag));
            assert_eq!(t("Instellingen", "Settings"), label);
            assert_eq!(
                t("Onbekend", "Not in catalog"),
                if dutch() {
                    "Onbekend"
                } else {
                    "Not in catalog"
                }
            );
        }
        LANGUAGE.set("en");
    }

    #[test]
    fn member_access_errors_explain_the_block_without_server_details() {
        for reason in ["sudo", "local login", "full rights"] {
            let why = fault(&Fault::Other(format!(
                "member chats are blocked for this agent: {reason} INTERNAL"
            )));
            assert!(!why.contains("INTERNAL"));
            assert!(why.contains("geblokkeerd") || why.contains("blocked"));
        }
    }

    #[test]
    fn errors_are_plain_sentences_and_never_show_internal_prefixes() {
        let refused =
            plain_error("smidvi: ssh: connect to host 192.0.2.1 port 22: Connection refused");
        assert!(!refused.to_lowercase().contains("smidvi:"), "{refused}");
        assert!(!refused.to_lowercase().contains("ssh:"), "{refused}");
        assert!(
            refused.to_lowercase().contains("bereik") || refused.to_lowercase().contains("reach"),
            "{refused}"
        );
        let key = plain_error("smidvi: ssh: tester@host: Permission denied (publickey).");
        assert!(
            key.to_lowercase().contains("weiger") || key.to_lowercase().contains("refused"),
            "{key}"
        );
        let panic = plain_error("smidvi: something strange at run (/app/x.js:1:1)");
        assert!(!panic.contains("at run"), "{panic}");
    }

    #[test]
    fn failover_notice_shows_brain_model_and_account() {
        let (means, detail) = notice("#failover plain\tsmall\tWerk\t2");
        assert!(
            means.contains("plain") && means.contains("small") && means.contains("Werk"),
            "{means}"
        );
        assert!(detail.is_empty(), "{detail}");
        let (old, _) = notice("#failover backup");
        assert!(old.contains("backup"), "{old}");
    }

    #[test]
    fn notice_has_a_plain_meaning_and_keeps_raw_detail_separate() {
        let (means, detail) =
            notice("#brain the program stopped: Error: boom\n    at run (/app/x.js:1:1)");
        assert!(means.contains("fout") || means.contains("error"), "{means}");
        assert!(!means.contains("at run"), "{means}");
        assert!(detail.contains("at run"), "{detail}");
    }

    #[test]
    fn sign_in_and_missing_brain_notices_tell_the_user_what_to_do() {
        let (sign_in, _) = notice("#sign_in Authentication required");
        assert!(
            sign_in.contains("AI-accounts") || sign_in.contains("AI accounts"),
            "{sign_in}"
        );
        let (no_brain, _) = notice("#no_brain ");
        assert!(
            no_brain.contains("Agent aanpassen") || no_brain.contains("Edit agent"),
            "{no_brain}"
        );
    }
}
