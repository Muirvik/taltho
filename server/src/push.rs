//! Phone notifications with standard Web Push: VAPID signed requests, aes128gcm
//! encrypted payloads, and strict rules for endpoints that come from outside.

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hkdf::Hkdf;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::{PublicKey, SecretKey, ecdh::diffie_hellman};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use smidvi_shared::*;
use url::Url;

use crate::clock;
use crate::hub::{Hub, db};

const ENDPOINT_MOST: usize = 4096;
const PAYLOAD_MOST: usize = 3900;
const HTTP_TIMEOUT: Duration = Duration::from_secs(5);
const RATE_COUNT: usize = 10;
const RATE_WINDOW_MS: i64 = 10 * 60_000;
const SEEN_MOST: usize = 2000;
const VAPID_LIFE_SECONDS: i64 = 12 * 3600;
const VAPID_REUSE_SECONDS: i64 = 3600;

/// What is only in memory for push: VAPID tokens per push origin and the rate limit
/// and deduplication of notifications.
#[derive(Default)]
pub struct Runtime {
    tokens: HashMap<String, (String, i64)>,
    sent: HashSet<String>,
    sent_order: std::collections::VecDeque<String>,
    rate: HashMap<String, Vec<i64>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SealedSub {
    endpoint: String,
    p256dh: String,
    auth: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SubData {
    enabled: bool,
    lang: String,
}

struct Vapid {
    secret: SecretKey,
    public: Vec<u8>,
}

#[derive(Clone, Debug)]
struct Job {
    device: String,
    endpoint: String,
    p256dh: String,
    auth: String,
    lang: String,
}

#[derive(Clone, Debug)]
struct Notice {
    key: String,
    chat: String,
    title_nl: String,
    title_en: String,
    body_nl: String,
    body_en: String,
    /// Set when this is an automatic notification. Test notifications pass their own text.
    automatic: bool,
    /// Category used for per-device notification preferences.
    kind: &'static str,
    /// Agent that caused the notice, for agent exceptions.
    agent: Option<String>,
}

fn b64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn decode_key(text: &str, expected: usize, what: &str) -> Result<Vec<u8>, String> {
    let trimmed = text.trim();
    if trimmed.len() > 512 {
        return Err(format!("{what} is too long"));
    }
    let raw = URL_SAFE_NO_PAD
        .decode(trimmed)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(trimmed))
        .map_err(|_| format!("{what} is not valid base64url"))?;
    if raw.len() != expected {
        return Err(format!("{what} has the wrong length"));
    }
    Ok(raw)
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    if ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
    {
        return false;
    }
    !matches!(
        o,
        [0, ..]
            | [10, ..]
            | [100, 64..=127, ..]
            | [127, ..]
            | [169, 254, ..]
            | [172, 16..=31, ..]
            | [192, 0, 0, ..]
            | [192, 0, 2, ..]
            | [192, 88, 99, ..]
            | [192, 168, ..]
            | [198, 18..=19, ..]
            | [198, 51, 100, ..]
            | [203, 0, 113, ..]
            | [224..=255, ..]
    )
}

fn public_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return public_v4(v4);
    }
    let s = ip.segments();
    if ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        || (s[0] & 0xffc0) == 0xfe80
        || (s[0] & 0xfe00) == 0xfc00
        || (s[0] == 0x2001 && s[1] == 0x0db8)
        || (s[0] == 0x2001 && s[1] == 0) // Teredo
        || (s[0] == 0x2002) // 6to4 can hide private IPv4
        || (s[0] == 0x64 && s[1] == 0xff9b)
    // NAT64
    {
        return false;
    }
    // Only global unicast 2000::/3 is allowed.
    (s[0] & 0xe000) == 0x2000
}

pub fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => public_v4(v4),
        IpAddr::V6(v6) => public_v6(v6),
    }
}

/// The resolver ureq uses for push requests. It refuses the whole name when any
/// address is not public, so DNS cannot point us at a private or local service.
pub fn resolve_public(netloc: &str) -> std::io::Result<Vec<SocketAddr>> {
    let addrs: Vec<SocketAddr> = netloc.to_socket_addrs()?.collect();
    if addrs.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AddrNotAvailable,
            "the push host has no address",
        ));
    }
    if addrs.iter().any(|a| !public_ip(a.ip())) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "the push host points to a private or local address",
        ));
    }
    Ok(addrs)
}

/// Checks an endpoint from outside before it is stored or used.
pub fn validate_endpoint(endpoint: &str) -> Result<Url, String> {
    if endpoint.is_empty()
        || endpoint.len() > ENDPOINT_MOST
        || endpoint.chars().any(char::is_control)
    {
        return Err("the push address is empty or too long".into());
    }
    let url = Url::parse(endpoint)
        .map_err(|_| "the push address is not a valid web address".to_string())?;
    if url.scheme() != "https" {
        return Err("a push address must use https".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("a push address must not contain a name or password".into());
    }
    let Some(host) = url.host_str() else {
        return Err("a push address needs a host".into());
    };
    if host.len() > 253
        || host.chars().any(char::is_whitespace)
        || host.ends_with('.') && host == "."
    {
        return Err("the push host is not valid".into());
    }
    let lower = host.to_lowercase();
    if lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
        || lower.ends_with(".home.arpa")
    {
        return Err("a push address must not be local".into());
    }
    if let Ok(ip) = host.parse::<IpAddr>()
        && !public_ip(ip)
    {
        return Err("a push address must not be private or local".into());
    }
    match url.port() {
        Some(443) | None => {}
        Some(_) => return Err("a push address uses the standard https port".into()),
    }
    Ok(url)
}

fn validate_subscription(
    endpoint: &str,
    p256dh: &str,
    auth: &str,
) -> Result<(String, Vec<u8>, Vec<u8>), String> {
    let url = validate_endpoint(endpoint)?;
    let public = decode_key(p256dh, 65, "the push public key")?;
    if public[0] != 4 || PublicKey::from_sec1_bytes(&public).is_err() {
        return Err("the push public key is not a P-256 key".into());
    }
    let auth = decode_key(auth, 16, "the push auth secret")?;
    Ok((url.to_string(), public, auth))
}

fn vault_subject(hub: &Hub) -> Result<String, String> {
    let Some(raw) = hub
        .config
        .push
        .public_url
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    else {
        return Err(
            "no public address is set for Smidvi; set [push] public_url in smidvi.toml".into(),
        );
    };
    let url = Url::parse(raw)
        .map_err(|_| "the public address for push is not a valid address".to_string())?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.host_str().is_none()
    {
        return Err("the public address for push must be a plain https address".into());
    }
    Ok(url.origin().ascii_serialization())
}

fn vapid(hub: &Hub) -> Result<Vapid, Fault> {
    // One at a time, or two first calls could each make their own key.
    static MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = MAKING.lock().unwrap_or_else(|e| e.into_inner());
    let sealed = match db(hub.store.setting("vapid_key"))? {
        Some(s) => s,
        None => {
            let mut raw = [0u8; 32];
            let secret = loop {
                getrandom::fill(&mut raw)
                    .map_err(|_| Fault::Other("the push key could not be made".into()))?;
                if let Ok(key) = SecretKey::from_slice(&raw) {
                    break key;
                }
            };
            let sealed = hub.vault.seal("push", secret.to_bytes().as_slice())?;
            db(hub.store.set("vapid_key", Some(&sealed)))?;
            sealed
        }
    };
    let bytes = hub.vault.open("push", &sealed)?;
    if bytes.len() != 32 {
        return Err(Fault::Other("the push key in the vault is damaged".into()));
    }
    let secret = SecretKey::from_slice(&bytes)
        .map_err(|_| Fault::Other("the push key in the vault is damaged".into()))?;
    let public = secret
        .public_key()
        .to_encoded_point(false)
        .as_bytes()
        .to_vec();
    Ok(Vapid { secret, public })
}

fn sub_data(raw: &str) -> SubData {
    serde_json::from_str(raw).unwrap_or(SubData {
        enabled: false,
        lang: "en".into(),
    })
}

fn normalized_lang(raw: &str) -> String {
    let l = raw.trim().to_lowercase();
    match l.split(['-', '_']).next() {
        Some(x @ ("nl" | "de" | "es" | "fr")) => x.to_owned(),
        _ => "en".into(),
    }
}

pub fn state(hub: &Hub, device: &str) -> PushState {
    let notify_text = hub
        .store
        .setting("notify_text")
        .ok()
        .flatten()
        .is_some_and(|v| v == "1");
    let muted = hub.store.push_muted(device).unwrap_or_default();
    let mut problem = String::new();
    let public_key = match vapid(hub) {
        Ok(v) => b64url(&v.public),
        Err(e) => {
            problem = match e {
                Fault::Other(t) => t,
                other => format!("{other:?}"),
            };
            String::new()
        }
    };
    if problem.is_empty()
        && let Err(e) = vault_subject(hub)
    {
        problem = e;
    }
    let (subscribed, enabled) = match hub.store.push_get(device) {
        Ok(Some((data, _))) => {
            let d = sub_data(&data);
            (true, d.enabled)
        }
        _ => (false, false),
    };
    PushState {
        public_key,
        subscribed,
        enabled,
        notify_text,
        muted,
        problem,
    }
}

pub fn subscribe(
    hub: &Arc<Hub>,
    device: &str,
    endpoint: &str,
    p256dh: &str,
    auth: &str,
    lang: &str,
) -> Result<PushState, Fault> {
    let (endpoint, _, _) = validate_subscription(endpoint, p256dh, auth).map_err(Fault::Other)?;
    let sub = SealedSub {
        endpoint,
        p256dh: p256dh.trim().to_string(),
        auth: auth.trim().to_string(),
    };
    let sealed = hub
        .vault
        .seal(
            "push_sub",
            serde_json::to_string(&sub).unwrap_or_default().as_bytes(),
        )
        .map_err(|_| Fault::Other("the push subscription could not be kept".into()))?;
    let data = serde_json::to_string(&SubData {
        enabled: true,
        lang: normalized_lang(lang),
    })
    .unwrap_or_default();
    db(hub.store.push_put(device, &data, &sealed))?;
    Ok(state(hub, device))
}

pub fn unsubscribe(hub: &Arc<Hub>, device: &str) -> Result<PushState, Fault> {
    db(hub.store.push_drop(device))?;
    Ok(state(hub, device))
}

pub fn set_enabled(hub: &Arc<Hub>, device: &str, on: bool) -> Result<PushState, Fault> {
    let Some((data, sealed)) = db(hub.store.push_get(device))? else {
        return Err(Fault::Gone);
    };
    let mut d = sub_data(&data);
    d.enabled = on;
    db(hub.store.push_put(
        device,
        &serde_json::to_string(&d).unwrap_or_default(),
        &sealed,
    ))?;
    Ok(state(hub, device))
}

/// Keeps the language of existing notifications in step with the chosen language.
/// `System` leaves the language chosen by the browser when subscribing untouched.
pub fn sync_language(hub: &Hub, device: &str, language: LanguageChoice) -> Result<(), Fault> {
    let lang = match language {
        LanguageChoice::Nl => "nl",
        LanguageChoice::En => "en",
        LanguageChoice::De => "de",
        LanguageChoice::Fr => "fr",
        LanguageChoice::Es => "es",
        LanguageChoice::System => return Ok(()),
    };
    let Some((data, sealed)) = db(hub.store.push_get(device))? else {
        return Ok(());
    };
    let mut d = sub_data(&data);
    if d.lang == lang {
        return Ok(());
    }
    d.lang = lang.into();
    let data = serde_json::to_string(&d).map_err(|e| Fault::Other(e.to_string()))?;
    db(hub.store.push_put(device, &data, &sealed))?;
    Ok(())
}

pub fn set_notify_text(hub: &Arc<Hub>, device: &str, on: bool) -> Result<PushState, Fault> {
    db(hub
        .store
        .set("notify_text", Some(if on { "1" } else { "0" })))?;
    Ok(state(hub, device))
}

pub fn mute_chat(
    hub: &Arc<Hub>,
    device: &str,
    chat: &str,
    muted: bool,
) -> Result<PushState, Fault> {
    db(hub.store.get::<Chat>(chat))?.ok_or(Fault::Gone)?;
    db(hub.store.push_mute(device, chat, muted))?;
    Ok(state(hub, device))
}

fn unpack(hub: &Hub, sealed: &str) -> Option<SealedSub> {
    let bytes = hub.vault.open("push_sub", sealed).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn origin_of(endpoint: &str) -> Option<String> {
    validate_endpoint(endpoint)
        .ok()
        .map(|u| u.origin().ascii_serialization())
}

fn vapid_token(hub: &Arc<Hub>, key: &Vapid, origin: &str, subject: &str) -> Result<String, String> {
    let now = clock::now() / 1000;
    {
        let rt = hub.push_runtime.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((token, issued)) = rt.tokens.get(origin)
            && now - *issued < VAPID_REUSE_SECONDS
            && now - *issued >= 0
        {
            return Ok(token.clone());
        }
    }
    let header = URL_SAFE_NO_PAD.encode(br#"{"typ":"JWT","alg":"ES256"}"#);
    let claims = serde_json::json!({
        "aud": origin,
        "exp": now + VAPID_LIFE_SECONDS,
        "sub": subject,
    });
    let body = URL_SAFE_NO_PAD.encode(serde_json::to_string(&claims).map_err(|e| e.to_string())?);
    let signing = SigningKey::from(&key.secret);
    let sig: Signature = signing.sign(format!("{header}.{body}").as_bytes());
    let token = format!("{header}.{body}.{}", b64url(sig.to_bytes().as_slice()));
    let mut rt = hub.push_runtime.lock().unwrap_or_else(|e| e.into_inner());
    rt.tokens.insert(origin.to_string(), (token.clone(), now));
    Ok(token)
}

fn make_ephemeral() -> Result<(SecretKey, [u8; 16]), String> {
    let mut raw = [0u8; 32];
    let secret = loop {
        getrandom::fill(&mut raw)
            .map_err(|_| "the push message could not be encrypted".to_string())?;
        if let Ok(key) = SecretKey::from_slice(&raw) {
            break key;
        }
    };
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt)
        .map_err(|_| "the push message could not be encrypted".to_string())?;
    Ok((secret, salt))
}

fn encrypt_with(
    ua_public: &[u8],
    auth: &[u8],
    payload: &[u8],
    as_secret: &SecretKey,
    salt: &[u8; 16],
) -> Result<Vec<u8>, String> {
    let peer = PublicKey::from_sec1_bytes(ua_public)
        .map_err(|_| "the push public key is not a P-256 key".to_string())?;
    let as_public = as_secret.public_key().to_encoded_point(false);
    let as_bytes = as_public.as_bytes();
    let shared = diffie_hellman(as_secret.to_nonzero_scalar(), peer.as_affine());
    let mut info = Vec::with_capacity(14 + 1 + ua_public.len() + as_bytes.len());
    info.extend_from_slice(b"WebPush: info");
    info.push(0);
    info.extend_from_slice(ua_public);
    info.extend_from_slice(as_bytes);
    let hk = Hkdf::<Sha256>::new(Some(auth), shared.raw_secret_bytes().as_slice());
    let mut ikm = [0u8; 32];
    hk.expand(&info, &mut ikm)
        .map_err(|_| "key derivation failed".to_string())?;
    let hk2 = Hkdf::<Sha256>::new(Some(salt), &ikm);
    let mut cek = [0u8; 16];
    hk2.expand(b"Content-Encoding: aes128gcm\0", &mut cek)
        .map_err(|_| "key derivation failed".to_string())?;
    let mut nonce = [0u8; 12];
    hk2.expand(b"Content-Encoding: nonce\0", &mut nonce)
        .map_err(|_| "key derivation failed".to_string())?;
    let cipher = Aes128Gcm::new_from_slice(&cek).map_err(|_| "encryption failed".to_string())?;
    let mut plain = Vec::with_capacity(payload.len() + 1);
    plain.extend_from_slice(payload);
    plain.push(0x02);
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), plain.as_slice())
        .map_err(|_| "encryption failed".to_string())?;
    let mut out = Vec::with_capacity(16 + 4 + 1 + as_bytes.len() + ciphertext.len());
    out.extend_from_slice(salt);
    out.extend_from_slice(&4096u32.to_be_bytes());
    out.push(as_bytes.len() as u8);
    out.extend_from_slice(as_bytes);
    out.extend_from_slice(&ciphertext);
    if out.len() > 4096 {
        return Err("the push message is too large".into());
    }
    Ok(out)
}

fn encrypt_payload(p256dh: &str, auth: &str, payload: &[u8]) -> Result<Vec<u8>, String> {
    let ua = decode_key(p256dh, 65, "the push public key")?;
    let auth = decode_key(auth, 16, "the push auth secret")?;
    let (secret, salt) = make_ephemeral()?;
    encrypt_with(&ua, &auth, payload, &secret, &salt)
}

fn post_ureq(endpoint: &str, headers: &[(String, String)], body: &[u8]) -> Result<u16, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(HTTP_TIMEOUT)
        .redirects(0)
        .resolver(resolve_public)
        .build();
    let mut request = agent.post(endpoint);
    for (name, value) in headers {
        request = request.set(name, value);
    }
    match request.send_bytes(body) {
        Ok(response) => Ok(response.status()),
        Err(ureq::Error::Status(code, _)) => Ok(code),
        Err(ureq::Error::Transport(e)) => Err(e.to_string()),
    }
}

fn deliver_with<F>(
    hub: &Arc<Hub>,
    job: &Job,
    payload: &str,
    subject: &str,
    key: &Vapid,
    post: F,
) -> Result<u16, String>
where
    F: FnOnce(&str, &[(String, String)], &[u8]) -> Result<u16, String>,
{
    let url = validate_endpoint(&job.endpoint)?;
    let origin = url.origin().ascii_serialization();
    let token = vapid_token(hub, key, &origin, subject)?;
    let body = encrypt_payload(&job.p256dh, &job.auth, payload.as_bytes())?;
    let mut headers = vec![
        ("TTL".to_string(), "3600".to_string()),
        ("Content-Encoding".to_string(), "aes128gcm".to_string()),
        (
            "Content-Type".to_string(),
            "application/octet-stream".to_string(),
        ),
        ("Urgency".to_string(), "normal".to_string()),
        (
            "Authorization".to_string(),
            format!("vapid t={token}, k={}", b64url(&key.public)),
        ),
    ];
    headers.sort_by(|a, b| a.0.cmp(&b.0));
    post(job.endpoint.as_str(), &headers, &body)
}

fn shrink_notice(title: String, body: String, chat: &str, key: &str, lang: &str) -> String {
    let mut body = body;
    loop {
        let payload = serde_json::json!({
            "title": title,
            "body": body,
            "chat": chat,
            "tag": key,
            "lang": lang,
        });
        let text = payload.to_string();
        if text.len() <= PAYLOAD_MOST {
            return text;
        }
        if body.is_empty() {
            let mut t = title;
            t.truncate(t.floor_char_boundary(t.len().saturating_sub(16)));
            return serde_json::json!({ "title": t, "body": "", "chat": chat, "tag": key, "lang": lang }).to_string();
        }
        let mut cut = body.len().saturating_sub(40);
        while !body.is_char_boundary(cut) && cut > 0 {
            cut -= 1;
        }
        body.truncate(cut);
    }
}

fn fit_title(title: String) -> String {
    title.chars().take(100).collect()
}

fn excerpt(text: &str, most: usize) -> String {
    let clean: String = text
        .chars()
        .map(|c| {
            if c == '\n' || c == '\r' || c == '\t' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= most {
        clean
    } else {
        let mut s: String = clean.chars().take(most.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

fn notice_answer(hub: &Arc<Hub>, agent: &Agent, chat: &Chat, m: &Message) {
    let text = if notify_text(hub) {
        excerpt(&hub.redact(&m.text()), 300)
    } else {
        String::new()
    };
    let notice = Notice {
        key: format!("answer:{}", m.id),
        chat: chat.id.clone(),
        title_nl: format!("{} heeft geantwoord", agent.name),
        title_en: format!("{} answered", agent.name),
        body_nl: text.clone(),
        body_en: text,
        automatic: true,
        kind: if chat.kind == ChatKind::Thread {
            "thread_answer"
        } else {
            "answer"
        },
        agent: Some(agent.id.clone()),
    };
    dispatch(hub, notice);
}

fn notice_failed(hub: &Arc<Hub>, agent: &Agent, chat: &Chat, m: &Message) {
    let routines = db(hub.store.all::<Routine>()).unwrap_or_default();
    let routine = routines
        .iter()
        .find(|r| r.chat.as_deref() == Some(chat.id.as_str()));
    let raw_reason = m
        .parts
        .iter()
        .rev()
        .find_map(|p| match p {
            Part::Notice { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let (reason_nl, reason_en) = if !notify_text(hub) {
        (String::new(), String::new())
    } else if raw_reason.starts_with("#sign_in") {
        (
            "Inloggen is nodig.".to_string(),
            "Signing in is needed.".to_string(),
        )
    } else if raw_reason.starts_with("#brain")
        || raw_reason.starts_with("#silent")
        || raw_reason.starts_with("#restarted")
    {
        (
            "De AI is gestopt.".to_string(),
            "The AI stopped.".to_string(),
        )
    } else if raw_reason.starts_with('#') {
        (
            "De beurt is mislukt.".to_string(),
            "The turn failed.".to_string(),
        )
    } else {
        let r = excerpt(&hub.redact(raw_reason.trim_start_matches('#')), 200);
        (r.clone(), r)
    };
    let notice = match routine {
        Some(r) => Notice {
            key: format!("routine:{}:{}", r.id, m.id),
            chat: chat.id.clone(),
            title_nl: format!("Routine \"{}\" is mislukt", r.name),
            title_en: format!("Routine \"{}\" failed", r.name),
            body_nl: reason_nl,
            body_en: reason_en,
            automatic: true,
            kind: "routine_failed",
            agent: Some(agent.id.clone()),
        },
        None => Notice {
            key: format!("failed:{}", m.id),
            chat: chat.id.clone(),
            title_nl: format!("{} kon de beurt niet afmaken", agent.name),
            title_en: format!("{} could not finish", agent.name),
            body_nl: reason_nl,
            body_en: reason_en,
            automatic: true,
            kind: "failed",
            agent: Some(agent.id.clone()),
        },
    };
    dispatch(hub, notice);
}

fn notify_text(hub: &Hub) -> bool {
    hub.store
        .setting("notify_text")
        .ok()
        .flatten()
        .is_some_and(|v| v == "1")
}

fn notice_question(hub: &Arc<Hub>, question: &Question) {
    let agent = db(hub.store.get::<Agent>(&question.agent)).ok().flatten();
    let name = agent
        .as_ref()
        .map(|a| a.name.clone())
        .unwrap_or_else(|| "Smidvi".into());
    let body = if notify_text(hub) {
        excerpt(&hub.redact(&question.title), 200)
    } else {
        String::new()
    };
    dispatch(
        hub,
        Notice {
            key: format!("question:{}", question.id),
            chat: question.chat.clone(),
            title_nl: format!("{name} vraagt iets"),
            title_en: format!("{name} asks something"),
            body_nl: body.clone(),
            body_en: body,
            automatic: true,
            kind: if question.kind == QuestionKind::Confirm {
                "approval"
            } else {
                "question"
            },
            agent: Some(question.agent.clone()),
        },
    );
}

/// A pending AI account sign-in needs the owner. No link or code goes into the notification.
pub fn signin_request(hub: &Arc<Hub>, account: &Account) {
    let name = account.name.clone();
    let body = if notify_text(hub) {
        format!(
            "{name} ({:?}) waits for a sign-in in Smidvi.",
            account.service
        )
    } else {
        String::new()
    };
    dispatch(
        hub,
        Notice {
            key: format!("signin:{}:{}", account.id, account.at),
            chat: String::new(),
            title_nl: format!("Aanmelding nodig: {name}"),
            title_en: format!("Sign-in needed: {name}"),
            body_nl: body.clone(),
            body_en: body,
            automatic: true,
            kind: "signin",
            agent: None,
        },
    );
}

fn plan(hub: &Arc<Hub>, notice: &Notice) -> (String, Vec<Job>) {
    if notice.automatic {
        let duplicate = {
            let mut rt = hub.push_runtime.lock().unwrap_or_else(|e| e.into_inner());
            if rt.sent.contains(&notice.key) {
                true
            } else {
                rt.sent.insert(notice.key.clone());
                rt.sent_order.push_back(notice.key.clone());
                while rt.sent_order.len() > SEEN_MOST {
                    if let Some(old) = rt.sent_order.pop_front() {
                        rt.sent.remove(&old);
                    }
                }
                false
            }
        };
        if duplicate {
            return (String::new(), vec![]);
        }
    }
    let now = clock::now();
    let mut jobs = Vec::new();
    for (device, data, sealed) in db(hub.store.push_all()).unwrap_or_default() {
        let d = sub_data(&data);
        if !d.enabled {
            continue;
        }
        if let Ok(muted) = hub.store.push_muted(&device)
            && muted.iter().any(|c| c == &notice.chat)
        {
            continue;
        }
        if notice.automatic && hub.visible(&device, &notice.chat) {
            continue;
        }
        if notice.chat.is_empty() {
            // Account sign-in requests and other non-chat notices belong to the owner only.
            if crate::members::for_device(hub, &device)
                .ok()
                .flatten()
                .is_some()
            {
                continue;
            }
        } else if !hub.chat_accessible_device(&device, &notice.chat) {
            continue;
        }
        if notice.automatic
            && !crate::settings::notice_allowed(
                hub,
                &device,
                notice.kind,
                &notice.chat,
                notice.agent.as_deref(),
            )
        {
            continue;
        }
        if notice.automatic {
            let mut rt = hub.push_runtime.lock().unwrap_or_else(|e| e.into_inner());
            let list = rt.rate.entry(device.clone()).or_default();
            list.retain(|t| now - *t < RATE_WINDOW_MS);
            if list.len() >= RATE_COUNT {
                continue;
            }
            list.push(now);
        }
        let Some(sub) = unpack(hub, &sealed) else {
            continue;
        };
        if origin_of(&sub.endpoint).is_none() {
            continue;
        }
        jobs.push(Job {
            device,
            endpoint: sub.endpoint,
            p256dh: sub.p256dh,
            auth: sub.auth,
            lang: normalized_lang(&d.lang),
        });
    }
    (notice.chat.clone(), jobs)
}

// Keep names, message excerpts and other user content verbatim.
fn localized_notice(notice: &Notice, lang: &str) -> (String, String) {
    let pick = |de: &'static str, fr: &'static str, es: &'static str| match lang {
        "de" => de,
        "fr" => fr,
        _ => es,
    };
    let title = &notice.title_en;
    let suffix =
        |tail: &str, new: &str| title.strip_suffix(tail).map(|name| format!("{name} {new}"));
    let localized = match notice.kind {
        "answer" | "thread_answer" => suffix(
            " answered",
            pick("hat geantwortet", "a répondu", "ha respondido"),
        ),
        "failed" => suffix(
            " could not finish",
            pick(
                "konnte nicht abschließen",
                "n’a pas pu terminer",
                "no pudo terminar",
            ),
        ),
        "approval" | "question" => suffix(
            " asks something",
            pick("hat eine Frage", "pose une question", "tiene una pregunta"),
        ),
        "signin" => title.strip_prefix("Sign-in needed: ").map(|name| {
            format!(
                "{} {name}",
                pick(
                    "Anmeldung erforderlich:",
                    "Connexion requise :",
                    "Inicio de sesión necesario:"
                )
            )
        }),
        "routine_failed" => title
            .strip_prefix("Routine ")
            .and_then(|v| v.strip_suffix(" failed"))
            .map(|name| match lang {
                "de" => format!("Routine {name} fehlgeschlagen"),
                "fr" => format!("Échec de la routine {name}"),
                _ => format!("Falló la rutina {name}"),
            }),
        _ => None,
    };
    let body = if notice.body_nl == notice.body_en {
        &notice.body_en
    } else {
        match notice.body_en.as_str() {
            "Signing in is needed." => pick(
                "Anmeldung erforderlich.",
                "Connexion requise.",
                "Debes iniciar sesión.",
            ),
            "The AI stopped." => pick(
                "Die KI wurde gestoppt.",
                "L’IA s’est arrêtée.",
                "La IA se ha detenido.",
            ),
            "The turn failed." => pick(
                "Der Durchgang ist fehlgeschlagen.",
                "Le tour a échoué.",
                "El turno falló.",
            ),
            raw => raw,
        }
    };
    (localized.unwrap_or_else(|| title.clone()), body.to_owned())
}

fn payload_for(hub: &Arc<Hub>, notice: &Notice, lang: &str) -> String {
    let (title, body) = if lang == "nl" {
        (notice.title_nl.clone(), notice.body_nl.clone())
    } else if matches!(lang, "de" | "fr" | "es") {
        localized_notice(notice, lang)
    } else {
        (notice.title_en.clone(), notice.body_en.clone())
    };
    // A body never goes out when the answer text setting is off.
    let body = if notice.automatic && !notify_text(hub) {
        String::new()
    } else {
        body
    };
    let _ = hub;
    shrink_notice(fit_title(title), body, &notice.chat, &notice.key, lang)
}

fn dispatch(hub: &Arc<Hub>, notice: Notice) {
    let subject = match vault_subject(hub) {
        Ok(s) => s,
        Err(_) => return,
    };
    let key = match vapid(hub) {
        Ok(k) => k,
        Err(_) => return,
    };
    let (_, jobs) = plan(hub, &notice);
    for job in jobs {
        let hub = hub.clone();
        let notice = notice.clone();
        let subject = subject.clone();
        let key_secret = key.secret.to_bytes().as_slice().to_vec();
        let key_public = key.public.clone();
        // A slow push service must not hold up server shutdown. This runs on a plain
        // thread, not tokio's blocking pool, which the runtime waits for when it stops.
        let _ = std::thread::Builder::new()
            .name("smidvi-push".into())
            .spawn(move || {
                let Ok(secret) = SecretKey::from_slice(&key_secret) else {
                    return;
                };
                let key = Vapid {
                    secret,
                    public: key_public,
                };
                let payload = payload_for(&hub, &notice, &job.lang);
                match deliver_with(&hub, &job, &payload, &subject, &key, post_ureq) {
                    Ok(code) if (200..300).contains(&code) => {}
                    Ok(code) if code == 404 || code == 410 => {
                        remove_if_same(&hub, &job.device, &job.endpoint);
                    }
                    Ok(code) => eprintln!("smidvi: push service answered {code}"),
                    Err(e) => eprintln!("smidvi: push delivery failed: {}", local_error(&e)),
                }
            });
    }
}

fn local_error(e: &str) -> String {
    // Never echo endpoint tokens or headers; only a short class of failure.
    let low = e.to_lowercase();
    if low.contains("private") || low.contains("local") || low.contains("permission") {
        "address is not public".into()
    } else if low.contains("timed out") || low.contains("timeout") {
        "timeout".into()
    } else if low.contains("dns") || low.contains("resolve") || low.contains("address") {
        "address could not be resolved".into()
    } else if low.contains("tls") || low.contains("certificate") || low.contains("ssl") {
        "secure connection failed".into()
    } else {
        "connection failed".into()
    }
}

fn remove_if_same(hub: &Arc<Hub>, device: &str, endpoint: &str) {
    let Ok(Some((_, sealed))) = hub.store.push_get(device) else {
        return;
    };
    if unpack(hub, &sealed).is_some_and(|s| s.endpoint == endpoint) {
        let _ = hub.store.push_drop(device);
    }
}

pub async fn test(hub: &Arc<Hub>, device: &str) -> Result<PushResult, Fault> {
    let Some((data, sealed)) = db(hub.store.push_get(device))? else {
        return Ok(PushResult {
            ok: false,
            problem: "this device has no push subscription".into(),
        });
    };
    let d = sub_data(&data);
    if !d.enabled {
        return Ok(PushResult {
            ok: false,
            problem: "notifications are off for this device".into(),
        });
    }
    let Some(sub) = unpack(hub, &sealed) else {
        return Ok(PushResult {
            ok: false,
            problem: "the push subscription could not be read".into(),
        });
    };
    let subject = match vault_subject(hub) {
        Ok(s) => s,
        Err(e) => {
            return Ok(PushResult {
                ok: false,
                problem: e,
            });
        }
    };
    let key = match vapid(hub) {
        Ok(k) => k,
        Err(Fault::Other(t)) => {
            return Ok(PushResult {
                ok: false,
                problem: t,
            });
        }
        Err(_) => {
            return Ok(PushResult {
                ok: false,
                problem: "the push key is not available".into(),
            });
        }
    };
    let job = Job {
        device: device.into(),
        endpoint: sub.endpoint.clone(),
        p256dh: sub.p256dh,
        auth: sub.auth,
        lang: d.lang,
    };
    let (title, body) = if job.lang == "nl" {
        ("Smidvi".to_string(), "Testmelding".to_string())
    } else {
        (
            "Smidvi".to_string(),
            match job.lang.as_str() {
                "de" => "Testbenachrichtigung",
                "fr" => "Notification de test",
                "es" => "Notificación de prueba",
                _ => "Test notification",
            }
            .to_string(),
        )
    };
    let payload = shrink_notice(title, body, "", "push-test", &job.lang);
    let hub2 = hub.clone();
    let result = tokio::task::spawn_blocking(move || {
        deliver_with(&hub2, &job, &payload, &subject, &key, post_ureq)
    })
    .await
    .map_err(|_| Fault::Other("the test notification could not be sent".into()))?;
    match result {
        Ok(code) if (200..300).contains(&code) => Ok(PushResult {
            ok: true,
            problem: String::new(),
        }),
        Ok(code) if code == 404 || code == 410 => {
            remove_if_same(hub, device, &sub.endpoint);
            Ok(PushResult {
                ok: false,
                problem: "the push subscription has expired".into(),
            })
        }
        Ok(code) => Ok(PushResult {
            ok: false,
            problem: format!("the push service answered {code}"),
        }),
        Err(e) => Ok(PushResult {
            ok: false,
            problem: local_error(&e),
        }),
    }
}

/// Called when an agent finishes a turn. A failure or a routine failure gets its own message.
pub fn turn_finished(hub: &Arc<Hub>, agent: &Agent, chat: &Chat, m: &Message) {
    match m.state {
        MessageState::Done => notice_answer(hub, agent, chat, m),
        MessageState::Failed => notice_failed(hub, agent, chat, m),
        _ => {}
    }
}

/// Called when a question or permission card is created.
pub fn question_asked(hub: &Arc<Hub>, question: &Question) {
    notice_question(hub, question);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reply::random;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    fn b64d(s: &str) -> Vec<u8> {
        URL_SAFE_NO_PAD.decode(s).unwrap()
    }

    #[test]
    fn the_rfc_8291_example_matches_byte_for_byte() {
        let ua_public = b64d(
            "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
        );
        let auth = b64d("BTBZMqHH6r4Tts7J_aSIgg");
        let sender = b64d("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw");
        let secret = SecretKey::from_slice(&sender).unwrap();
        let salt: [u8; 16] = b64d("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap();
        let out = encrypt_with(
            &ua_public,
            &auth,
            b"When I grow up, I want to be a watermelon",
            &secret,
            &salt,
        )
        .unwrap();
        let expected = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN";
        assert_eq!(b64url(&out), expected);
    }

    #[test]
    fn private_and_local_addresses_are_refused() {
        for bad in [
            "10.0.0.1",
            "127.0.0.1",
            "192.168.1.2",
            "172.16.5.4",
            "169.254.1.1",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "::1",
            "fe80::1",
            "fc00::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "2001:db8::1",
        ] {
            assert!(!public_ip(bad.parse().unwrap()), "{bad}");
        }
        for good in ["8.8.8.8", "1.1.1.1", "2606:4700:4700::1111"] {
            assert!(public_ip(good.parse().unwrap()), "{good}");
        }
        for bad in [
            "http://push.example.com/x",
            "https://127.0.0.1/x",
            "https://localhost/x",
            "https://x.local/x",
            "https://user:pass@push.example.com/x",
            "https://push.example.com:8443/x",
            "not a url",
        ] {
            assert!(validate_endpoint(bad).is_err(), "{bad}");
        }
        assert!(validate_endpoint("https://push.example.com/abc").is_ok());
        assert!(resolve_public("127.0.0.1:443").is_err());
        assert!(resolve_public("[::1]:443").is_err());
        assert!(resolve_public("localhost:443").is_err());
    }

    fn receiver() -> (SecretKey, Vec<u8>, [u8; 16]) {
        let secret = SecretKey::from_slice(&[7u8; 32]).unwrap();
        let public = secret
            .public_key()
            .to_encoded_point(false)
            .as_bytes()
            .to_vec();
        (secret, public, [9u8; 16])
    }

    fn decrypt_body(ua_secret: &SecretKey, auth: &[u8], body: &[u8]) -> Vec<u8> {
        let salt: [u8; 16] = body[..16].try_into().unwrap();
        assert_eq!(u32::from_be_bytes(body[16..20].try_into().unwrap()), 4096);
        let idlen = body[20] as usize;
        let as_public = &body[21..21 + idlen];
        let cipher = &body[21 + idlen..];
        let peer = PublicKey::from_sec1_bytes(as_public).unwrap();
        let shared = diffie_hellman(ua_secret.to_nonzero_scalar(), peer.as_affine());
        let ua_public = ua_secret
            .public_key()
            .to_encoded_point(false)
            .as_bytes()
            .to_vec();
        let mut info = b"WebPush: info\0".to_vec();
        info.extend_from_slice(&ua_public);
        info.extend_from_slice(as_public);
        let hk = Hkdf::<Sha256>::new(Some(auth), shared.raw_secret_bytes().as_slice());
        let mut ikm = [0u8; 32];
        hk.expand(&info, &mut ikm).unwrap();
        let hk2 = Hkdf::<Sha256>::new(Some(&salt), &ikm);
        let mut cek = [0u8; 16];
        hk2.expand(b"Content-Encoding: aes128gcm\0", &mut cek)
            .unwrap();
        let mut nonce = [0u8; 12];
        hk2.expand(b"Content-Encoding: nonce\0", &mut nonce)
            .unwrap();
        let c = Aes128Gcm::new_from_slice(&cek).unwrap();
        let plain = c.decrypt(Nonce::from_slice(&nonce), cipher).unwrap();
        assert_eq!(plain.last(), Some(&2));
        plain[..plain.len() - 1].to_vec()
    }

    #[test]
    fn a_mock_push_service_checks_the_vapid_signature_and_decrypts_the_payload() {
        let (ua_secret, ua_public, auth) = receiver();
        let p256dh = b64url(&ua_public);
        let authb = b64url(&auth);
        let dir = std::env::temp_dir().join(format!("smidvi-push-{}", random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='{}'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[push]\npublic_url='https://smidvi.test'\n",
            dir.join("data").display(),
            dir.join("web").display()
        );
        let config = crate::config::Config::parse(&text).unwrap();
        let hub = Arc::new(Hub::new(config, crate::store::Store::empty()).unwrap());
        let key = vapid(&hub).unwrap();
        let job = Job {
            device: "phone".into(),
            endpoint: "https://push.example.com/sub/1".into(),
            p256dh: p256dh.clone(),
            auth: authb.clone(),
            lang: "nl".into(),
        };
        let payload = r#"{"title":"Tessa heeft geantwoord","body":"","chat":"c1","tag":"answer:m1","lang":"nl"}"#;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let expected_public = key.public.clone();
        let p256dh_server = p256dh.clone();
        let auth_server = authb.clone();
        let mock = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = Vec::new();
            let mut tmp = [0u8; 4096];
            let mut header_end = None;
            let mut content_len = 0usize;
            loop {
                let n = stream.read(&mut tmp).unwrap();
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
                if header_end.is_none()
                    && let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
                {
                    header_end = Some(pos + 4);
                    let head = String::from_utf8_lossy(&buf[..pos]);
                    for line in head.lines() {
                        if let Some(v) = line.strip_prefix("Content-Length:") {
                            content_len = v.trim().parse().unwrap_or(0);
                        }
                    }
                }
                if let Some(end) = header_end
                    && buf.len() >= end + content_len
                {
                    break;
                }
            }
            let end = header_end.expect("http headers");
            let head = String::from_utf8(buf[..end].to_vec()).unwrap();
            let body = &buf[end..end + content_len];
            let find = |name: &str| {
                head.lines()
                    .find_map(|l| l.strip_prefix(name))
                    .map(|v| v.trim().to_string())
            };
            assert_eq!(find("Content-Encoding:").as_deref(), Some("aes128gcm"));
            assert_eq!(find("TTL:").as_deref(), Some("3600"));
            let authz = find("Authorization:").unwrap();
            let t = authz
                .split("t=")
                .nth(1)
                .unwrap()
                .split(',')
                .next()
                .unwrap()
                .trim();
            let k = authz.split("k=").nth(1).unwrap().trim();
            assert_eq!(b64d(k), expected_public);
            let parts: Vec<&str> = t.split('.').collect();
            assert_eq!(parts.len(), 3);
            let signing = p256::ecdsa::VerifyingKey::from_sec1_bytes(&b64d(k)).unwrap();
            let sig = Signature::from_slice(&b64d(parts[2])).unwrap();
            use p256::ecdsa::signature::Verifier;
            signing
                .verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &sig)
                .unwrap();
            let claims: serde_json::Value = serde_json::from_slice(&b64d(parts[1])).unwrap();
            assert_eq!(claims["aud"], "https://push.example.com");
            assert_eq!(claims["sub"], "https://smidvi.test");
            let now = clock::now() / 1000;
            assert!(
                claims["exp"].as_i64().unwrap() > now
                    && claims["exp"].as_i64().unwrap() <= now + 86400
            );
            let auth_bytes = b64d(&auth_server);
            let plain = decrypt_body(&ua_secret, &auth_bytes, body);
            assert_eq!(String::from_utf8(plain).unwrap(), payload);
            stream
                .write_all(b"HTTP/1.1 201 Created\r\nContent-Length: 0\r\n\r\n")
                .unwrap();
            let _ = p256dh_server;
        });
        let body_for =
            |endpoint: &str, headers: &[(String, String)], body: &[u8]| -> Result<u16, String> {
                let mut stream = TcpStream::connect(addr).map_err(|e| e.to_string())?;
                let mut req = format!("POST /{} HTTP/1.1\r\nHost: push.example.com\r\n", endpoint);
                for (k, v) in headers {
                    req.push_str(&format!("{k}: {v}\r\n"));
                }
                req.push_str(&format!(
                    "Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                ));
                stream
                    .write_all(req.as_bytes())
                    .map_err(|e| e.to_string())?;
                stream.write_all(body).map_err(|e| e.to_string())?;
                let mut resp = String::new();
                let _ = stream.read_to_string(&mut resp);
                Ok(resp
                    .split_whitespace()
                    .nth(1)
                    .and_then(|c| c.parse().ok())
                    .unwrap_or(0))
            };
        let code =
            deliver_with(&hub, &job, payload, "https://smidvi.test", &key, body_for).unwrap();
        assert_eq!(code, 201);
        mock.join().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn notices_respect_privacy_visibility_mute_and_rate_limit() {
        let dir = std::env::temp_dir().join(format!("smidvi-push-plan-{}", random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='{}'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[push]\npublic_url='https://smidvi.test'\n",
            dir.join("data").display(),
            dir.join("web").display()
        );
        let hub = Arc::new(
            Hub::new(
                crate::config::Config::parse(&text).unwrap(),
                crate::store::Store::empty(),
            )
            .unwrap(),
        );
        let (_, ua_public, auth) = receiver();
        let p256dh = b64url(&ua_public);
        let authb = b64url(&auth);
        subscribe(
            &hub,
            "phone",
            "https://push.example.com/1",
            &p256dh,
            &authb,
            "nl",
        )
        .unwrap();
        subscribe(
            &hub,
            "other",
            "https://push.example.com/2",
            &p256dh,
            &authb,
            "en",
        )
        .unwrap();
        let chat = Chat {
            id: "c1".into(),
            title: "Chat".into(),
            ..Default::default()
        };
        hub.store.put(&chat).unwrap();
        let agent = Agent {
            id: "a1".into(),
            name: "Tessa".into(),
            ..Default::default()
        };
        hub.store.put(&agent).unwrap();
        let m = Message {
            id: "m1".into(),
            chat: "c1".into(),
            author: Author::Agent("a1".into()),
            state: MessageState::Done,
            parts: vec![Part::Text("geheim antwoord".into())],
            ..Default::default()
        };
        let notice = Notice {
            key: "answer:m1".into(),
            chat: "c1".into(),
            title_nl: "Tessa heeft geantwoord".into(),
            title_en: "Tessa answered".into(),
            body_nl: excerpt(&hub.redact(&m.text()), 300),
            body_en: excerpt(&hub.redact(&m.text()), 300),
            automatic: true,
            kind: "answer",
            agent: Some("a1".into()),
        };
        // Private by default: no answer text in the payload.
        let (_, jobs) = plan(&hub, &notice);
        assert_eq!(jobs.len(), 2);
        let pnl = payload_for(&hub, &notice, "nl");
        let pen = payload_for(&hub, &notice, "en");
        assert!(pnl.contains("Tessa heeft geantwoord"));
        assert!(!pnl.contains("geheim"));
        assert!(pen.contains("Tessa answered"));
        // Changing the device language updates the stored notification language.
        sync_language(&hub, "phone", LanguageChoice::En).unwrap();
        assert!(
            hub.store
                .push_get("phone")
                .unwrap()
                .unwrap()
                .0
                .contains("\"lang\":\"en\"")
        );
        sync_language(&hub, "phone", LanguageChoice::Nl).unwrap();
        assert!(
            hub.store
                .push_get("phone")
                .unwrap()
                .unwrap()
                .0
                .contains("\"lang\":\"nl\"")
        );
        // Same notice is not sent twice, even with a new key object.
        let (_, again) = plan(&hub, &notice);
        assert!(again.is_empty());
        // A per-device notification preference filters categories.
        let mut prefs = crate::settings::preferences(&hub, "phone").unwrap();
        prefs.notifications.answers = false;
        db(hub
            .store
            .set("prefs:phone", Some(&serde_json::to_string(&prefs).unwrap())))
        .unwrap();
        let mut other = notice.clone();
        other.key = "answer:pref-m2".into();
        let (_, filtered) = plan(&hub, &other);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].device, "other");
        // An agent exception mutes one agent for that device.
        let mut prefs2 = crate::settings::preferences(&hub, "phone").unwrap();
        prefs2.notifications.answers = true;
        prefs2
            .notifications
            .exceptions
            .push(smidvi_shared::NotificationException {
                target: "agent:a1".into(),
                mute: true,
            });
        db(hub.store.set(
            "prefs:phone",
            Some(&serde_json::to_string(&prefs2).unwrap()),
        ))
        .unwrap();
        let mut third = notice.clone();
        third.key = "answer:pref-m3".into();
        let (_, filtered2) = plan(&hub, &third);
        assert_eq!(filtered2.len(), 1);
        assert_eq!(filtered2[0].device, "other");
        // Text only with the switch on.
        set_notify_text(&hub, "phone", true).unwrap();
        let payload = payload_for(&hub, &notice, "nl");
        assert!(payload.contains("geheim antwoord"));
        // Muted chat is skipped.
        mute_chat(&hub, "phone", "c1", true).unwrap();
        let mut n2 = notice.clone();
        n2.key = "answer:m2".into();
        let (_, jobs) = plan(&hub, &n2);
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].device, "other");
        mute_chat(&hub, "phone", "c1", false).unwrap();
        // A visible open chat is skipped for that device.
        let app = hub.test_open_app("phone");
        hub.test_viewing(app, Some("c1"));
        let mut n3 = notice.clone();
        n3.key = "answer:m3".into();
        let (_, jobs) = plan(&hub, &n3);
        assert_eq!(jobs.len(), 1);
        hub.test_close_app(app);
        // Rate limit per device after ten automatic messages.
        for i in 0..12 {
            let mut n = notice.clone();
            n.key = format!("answer:r{i}");
            plan(&hub, &n);
        }
        let mut n = notice.clone();
        n.key = "answer:over".into();
        let (_, jobs) = plan(&hub, &n);
        assert!(jobs.len() < 2, "rate limit should stop at least one device");
        // Disabled device gets nothing.
        set_enabled(&hub, "phone", false).unwrap();
        let mut n4 = notice.clone();
        n4.key = "answer:m4".into();
        let (_, jobs) = plan(&hub, &n4);
        assert!(jobs.iter().all(|j| j.device != "phone"));
        // A 404 or 410 from the push service removes only the same subscription.
        remove_if_same(&hub, "other", "https://push.example.com/wrong");
        assert!(hub.store.push_get("other").unwrap().is_some());
        remove_if_same(&hub, "other", "https://push.example.com/2");
        assert!(hub.store.push_get("other").unwrap().is_none());
        // Logout removes the subscription.
        hub.store.drop_device("phone").unwrap();
        assert!(hub.store.push_get("phone").unwrap().is_none());
        // The VAPID secret is sealed in the vault, never stored or shown in the clear.
        let key = vapid(&hub).unwrap();
        let stored = hub.store.setting("vapid_key").unwrap().unwrap();
        assert!(stored.starts_with("v1:"));
        assert!(!stored.contains(&b64url(key.secret.to_bytes().as_slice())));
        assert_eq!(state(&hub, "other").public_key, b64url(&key.public));
        let _ = (agent, m);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn answer_question_and_routine_failure_are_queued_for_push() {
        let dir = std::env::temp_dir().join(format!("smidvi-push-trigger-{}", random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='{}'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[push]\npublic_url='https://smidvi.test'\n",
            dir.join("data").display(),
            dir.join("web").display()
        );
        let hub = Arc::new(
            Hub::new(
                crate::config::Config::parse(&text).unwrap(),
                crate::store::Store::empty(),
            )
            .unwrap(),
        );
        let (_, ua_public, auth) = receiver();
        subscribe(
            &hub,
            "phone",
            "https://push.invalid/sub",
            &b64url(&ua_public),
            &b64url(&auth),
            "nl",
        )
        .unwrap();
        let chat = Chat {
            id: "c".into(),
            title: "Chat".into(),
            ..Default::default()
        };
        hub.store.put(&chat).unwrap();
        let agent = Agent {
            id: "a".into(),
            name: "Tessa".into(),
            ..Default::default()
        };
        hub.store.put(&agent).unwrap();
        let done = Message {
            id: "m1".into(),
            chat: "c".into(),
            author: Author::Agent("a".into()),
            state: MessageState::Done,
            parts: vec![Part::Text("hoi".into())],
            ..Default::default()
        };
        let started = std::time::Instant::now();
        turn_finished(&hub, &agent, &chat, &done);
        assert!(started.elapsed() < std::time::Duration::from_millis(200));
        let key = "answer:m1".to_string();
        assert!(hub.push_runtime.lock().unwrap().sent.contains(&key));
        question_asked(
            &hub,
            &Question {
                id: "q1".into(),
                chat: "c".into(),
                agent: "a".into(),
                title: "Mag dit?".into(),
                ..Default::default()
            },
        );
        assert!(
            hub.push_runtime
                .lock()
                .unwrap()
                .sent
                .contains("question:q1")
        );
        let routine = Routine {
            id: "r".into(),
            name: "Ochtend".into(),
            agent: "a".into(),
            chat: Some("c".into()),
            ..Default::default()
        };
        hub.store.put(&routine).unwrap();
        let failed = Message {
            id: "m2".into(),
            chat: "c".into(),
            author: Author::Agent("a".into()),
            state: MessageState::Failed,
            parts: vec![Part::Notice {
                level: Level::Error,
                text: "#brain down".into(),
            }],
            ..Default::default()
        };
        turn_finished(&hub, &agent, &chat, &failed);
        assert!(
            hub.push_runtime
                .lock()
                .unwrap()
                .sent
                .contains("routine:r:m2")
        );
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn member_notifications_stay_in_member_chats_and_signin_is_owner_only() {
        let dir = std::env::temp_dir().join(format!("smidvi-push-member-{}", random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='{}'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[push]\npublic_url='https://smidvi.test'\n",
            dir.join("data").display(),
            dir.join("web").display()
        );
        let hub = Arc::new(
            Hub::new(
                crate::config::Config::parse(&text).unwrap(),
                crate::store::Store::empty(),
            )
            .unwrap(),
        );
        let (_, ua_public, auth) = receiver();
        let p256dh = b64url(&ua_public);
        let authb = b64url(&auth);
        subscribe(
            &hub,
            "odev",
            "https://push.example.com/o",
            &p256dh,
            &authb,
            "en",
        )
        .unwrap();
        subscribe(
            &hub,
            "mdev",
            "https://push.example.com/m",
            &p256dh,
            &authb,
            "en",
        )
        .unwrap();
        let member = crate::members::MemberRecord {
            public: Member {
                id: "m1".into(),
                name: "Gast".into(),
                role: "member".into(),
                owner: false,
                at: 1,
                active: true,
                allowed_agents: vec!["a1".into()],
                full_agents: Vec::new(),
                limits: None,
                updated: 1,
            },
            hash: "x".into(),
        };
        hub.store
            .item_put("member", "m1", &serde_json::to_string(&member).unwrap())
            .unwrap();
        hub.store.set_device_member("mdev", "m1").unwrap();
        let agent = Agent {
            id: "a1".into(),
            name: "Tessa".into(),
            ..Default::default()
        };
        hub.store.put(&agent).unwrap();
        crate::settings::ensure_agent_in_everyone(&hub, "a1", RoleAccess::Manage).unwrap();
        let owner_chat = Chat {
            id: "co".into(),
            title: "Owner".into(),
            at: 1,
            ..Default::default()
        };
        let member_chat = Chat {
            id: "cm".into(),
            kind: ChatKind::Direct,
            members: vec!["a1".into()],
            people: vec!["m1".into()],
            at: 1,
            ..Default::default()
        };
        hub.store.put(&owner_chat).unwrap();
        hub.store.put(&member_chat).unwrap();
        hub.chat_cache_put(&owner_chat);
        hub.chat_cache_put(&member_chat);
        let notice = |key: &str, chat: &str, kind: &'static str| Notice {
            key: key.into(),
            chat: chat.into(),
            title_nl: "T".into(),
            title_en: "T".into(),
            body_nl: String::new(),
            body_en: String::new(),
            automatic: true,
            kind,
            agent: Some("a1".into()),
        };
        let (_, owner_jobs) = plan(&hub, &notice("answer:1", "co", "answer"));
        assert_eq!(
            owner_jobs
                .iter()
                .map(|j| j.device.as_str())
                .collect::<Vec<_>>(),
            ["odev"]
        );
        let (_, member_jobs) = plan(&hub, &notice("answer:2", "cm", "answer"));
        assert_eq!(
            member_jobs
                .iter()
                .map(|j| j.device.as_str())
                .collect::<Vec<_>>(),
            ["mdev"]
        );
        let (_, signin_jobs) = plan(&hub, &notice("signin:1", "", "signin"));
        assert_eq!(
            signin_jobs
                .iter()
                .map(|j| j.device.as_str())
                .collect::<Vec<_>>(),
            ["odev"]
        );
        let mut prefs = crate::settings::preferences(&hub, "mdev").unwrap();
        prefs.notifications.away_only = true;
        prefs.notifications.away_after_seconds = 0;
        db(hub
            .store
            .set("prefs:mdev", Some(&serde_json::to_string(&prefs).unwrap())))
        .unwrap();
        let app = hub.test_open_app("mdev");
        hub.test_viewing(app, Some("co"));
        let (_, away_jobs) = plan(&hub, &notice("answer:3", "cm", "answer"));
        assert!(away_jobs.is_empty());
        hub.test_viewing(app, None);
        let (_, back_jobs) = plan(&hub, &notice("answer:4", "cm", "answer"));
        assert_eq!(back_jobs.len(), 1);
        hub.test_close_app(app);
        let _ = std::fs::remove_dir_all(dir);
    }
}
