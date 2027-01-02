//! One owner, with a password. Every device that signs in gets a key of its own in a
//! cookie. The store keeps only a hash of it.

use std::sync::Arc;

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use axum::http::header::{self, HeaderMap};
use smidvi_shared::{Fault, Pairing, Time};
use tokio::sync::Semaphore;

use crate::hub::{Hub, db};
use crate::reply::{random, sha};
use crate::{clock, visitor::Visitor};

const DAY: Time = 86_400_000;
/// A device that was not used for this long has to sign in again.
const KEEP_DAYS: i64 = 90;

/// Checking a password takes 64 MB of memory on purpose, so only two at a time.
static CHECKS: Semaphore = Semaphore::const_new(2);

fn argon() -> Argon2<'static> {
    Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        Params::new(65_536, 3, 1, None).expect("fixed and valid"),
    )
}

pub async fn hash(password: String) -> Result<String, Fault> {
    if password.chars().count() < 10 || password.len() > 1000 {
        return Err(Fault::WeakPassword);
    }
    let _place = CHECKS.acquire().await;
    let done = tokio::task::spawn_blocking(move || {
        let mut raw = [0u8; 16];
        getrandom::fill(&mut raw).ok()?;
        let salt = SaltString::encode_b64(&raw).ok()?;
        Some(
            argon()
                .hash_password(password.as_bytes(), &salt)
                .ok()?
                .to_string(),
        )
    });
    done.await
        .ok()
        .flatten()
        .ok_or(Fault::Other("the password could not be kept".into()))
}

pub async fn verify_hash(kept: String, password: String) -> Result<bool, Fault> {
    if password.len() > 1000 {
        return Ok(false);
    }
    let _place = CHECKS.acquire().await;
    let right = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&kept)
            .is_ok_and(|h| argon().verify_password(password.as_bytes(), &h).is_ok())
    });
    Ok(right.await.unwrap_or(false))
}

/// A fixed Argon2id hash with the same cost parameters as `argon()` (64 MiB, t=3, p=1)
/// and an all-zero digest that matches no password. Used when a login names an unknown
/// account so the response time stays comparable to a real account check.
const DUMMY_HASH: &str = "$argon2id$v=19$m=65536,t=3,p=1$MDEyMzQ1Njc4OWFiY2RlZg$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

/// Outcome of a constant-work login check across the owner and active member accounts.
pub enum LoginCheck {
    Owner,
    Member(smidvi_shared::Member),
    Denied,
}

/// Runs one Argon2id verification against `DUMMY_HASH` so unknown usernames do the
/// same memory-hard work as known accounts.
pub async fn dummy_verify(password: String) {
    let _ = verify_hash(DUMMY_HASH.to_string(), password).await;
}

/// Verifies credentials against the owner or an active member account, performing
/// exactly one Argon2id verification whether or not the username exists.
pub async fn verify_login(hub: &Hub, name: &str, password: String) -> Result<LoginCheck, Fault> {
    let wanted = name.trim().to_lowercase();
    if let (Some(owner), Some(kept)) = (
        db(hub.store.setting("owner"))?,
        db(hub.store.setting("password"))?,
    ) && !wanted.is_empty()
        && owner.to_lowercase() == wanted
    {
        return if verify_hash(kept, password).await? {
            Ok(LoginCheck::Owner)
        } else {
            Ok(LoginCheck::Denied)
        };
    }
    if let Some((member, kept)) = crate::members::find_active_hash(hub, name)? {
        return if verify_hash(kept, password).await? {
            Ok(LoginCheck::Member(member))
        } else {
            Ok(LoginCheck::Denied)
        };
    }
    dummy_verify(password).await;
    Ok(LoginCheck::Denied)
}

pub async fn check(hub: &Hub, name: Option<&str>, password: String) -> Result<bool, Fault> {
    let (Some(owner), Some(kept)) = (
        db(hub.store.setting("owner"))?,
        db(hub.store.setting("password"))?,
    ) else {
        return Ok(false);
    };
    let same = name.is_none_or(|n| n.trim().to_lowercase() == owner.to_lowercase());
    if !same {
        return Ok(false);
    }
    verify_hash(kept, password).await
}

pub async fn change(hub: &Hub, device: &str, old: String, new: String) -> Result<(), Fault> {
    if !check(hub, None, old).await? {
        return Err(Fault::WrongPassword);
    }
    let new = hash(new).await?;
    db(hub.store.change_password(device, &new))
}

/// Signs a device in for the owner or for one member account.
pub fn sign_in_as(hub: &Hub, device: &str, member: Option<&str>) -> Result<String, Fault> {
    let (key, now) = (random(32), clock::now());
    db(hub.store.drop_old_devices(now - KEEP_DAYS * DAY))?;
    let name: String = device
        .chars()
        .filter(|c| !c.is_control())
        .take(60)
        .collect();
    let id = random(8);
    db(hub.store.add_device(&sha(key.as_bytes()), &id, &name, now))?;
    if let Some(m) = member {
        db(hub.store.set_device_member(&id, m))?;
    }
    Ok(key)
}

pub fn device_cookie(key: &str, who: Visitor) -> String {
    cookie(key, KEEP_DAYS * 86_400, who)
}

/// `Strict`: another site can never let the browser use this cookie.
pub fn cookie(key: &str, seconds: i64, who: Visitor) -> String {
    let secure = if who.https { "; Secure" } else { "" };
    format!("smidvi={key}; Path=/; Max-Age={seconds}; HttpOnly; SameSite=Strict{secure}")
}

/// The key of a device: an app sends it by itself, a browser has it in the cookie.
fn key(headers: &HeaderMap) -> Option<&str> {
    let named = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    if named.is_some() {
        return named.map(str::trim);
    }
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix("smidvi")?.strip_prefix('='))
}

/// The device behind a request, when it is signed in.
pub fn device(hub: &Hub, headers: &HeaderMap) -> Option<String> {
    let hash = sha(key(headers)?.as_bytes());
    let (id, seen) = hub.store.device(&hash).ok()??;
    let now = clock::now();
    if now - seen > KEEP_DAYS * DAY {
        return None;
    }
    if now - seen > 10 * 60_000 {
        let _ = hub.store.touch_device(&hash, now);
    }
    Some(id)
}

/// Letters and numbers that nobody mixes up when reading them from another screen.
const SIGNS: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
const PAIR_SIGNS: usize = 8;
const PAIR_TIME: Time = 10 * 60_000;
/// Wrong tries, from all addresses together, before the code is taken back.
const PAIR_TRIES: u32 = 10;

/// A pairing code that waits for its device. Only a hash of it is kept, in memory.
pub struct Waiting {
    hash: String,
    until: Time,
    wrong: u32,
}

/// The same code, however it was typed: `abcd 2345` is `ABCD2345`.
fn plain(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .take(PAIR_SIGNS + 1)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Makes the one code that can sign in another device, in place of an older one.
pub fn pair_code(hub: &Hub) -> Pairing {
    let mut raw = [0u8; PAIR_SIGNS];
    getrandom::fill(&mut raw).expect("the system gives random bytes");
    let code: String = raw
        .iter()
        .map(|b| SIGNS[usize::from(b % 32)] as char)
        .collect();
    let until = clock::now() + PAIR_TIME;
    hub.live().pairing = Some(Waiting {
        hash: sha(code.as_bytes()),
        until,
        wrong: 0,
    });
    let (a, b) = code.split_at(PAIR_SIGNS / 2);
    Pairing {
        code: format!("{a}-{b}"),
        until,
    }
}

/// Uses up the pairing code when this is it.
pub fn use_pair_code(hub: &Hub, code: &str) -> Result<(), Fault> {
    take(&mut hub.live().pairing, &plain(code), clock::now())
}

fn take(waiting: &mut Option<Waiting>, code: &str, now: Time) -> Result<(), Fault> {
    let Some(w) = waiting.as_mut().filter(|w| now < w.until) else {
        *waiting = None;
        return Err(Fault::BadCode);
    };
    if w.hash == sha(code.as_bytes()) {
        *waiting = None;
        return Ok(());
    }
    w.wrong += 1;
    if w.wrong >= PAIR_TRIES {
        *waiting = None;
    }
    Err(Fault::BadCode)
}

/// The one-time owner code lives only in the private data directory until setup.
pub fn setup_code(hub: &Arc<Hub>) -> Result<Option<String>, String> {
    let path = hub.config.data.join("setup-code");
    if hub
        .store
        .setting("owner")
        .map_err(|e| e.to_string())?
        .is_some()
    {
        let _ = std::fs::remove_file(path);
        return Ok(None);
    }
    if let Ok(code) = std::fs::read_to_string(&path)
        && code.trim().len() == 16
    {
        return Ok(Some(code.trim().to_string()));
    }
    let code = random(8);
    std::fs::write(&path, &code).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Some(code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_of_the_previous_app_still_works() {
        // The same kind of hash: Argon2id, 64 MB.
        let salt = SaltString::encode_b64(b"0123456789abcdef").unwrap();
        let made = argon()
            .hash_password(b"correct horse", &salt)
            .unwrap()
            .to_string();
        assert!(made.starts_with("$argon2id$v=19$m=65536"));
        let kept = PasswordHash::new(&made).unwrap();
        assert!(
            Argon2::default()
                .verify_password(b"correct horse", &kept)
                .is_ok()
        );
        assert!(
            Argon2::default()
                .verify_password(b"wrong horse", &kept)
                .is_err()
        );
    }

    #[test]
    fn the_cookie() {
        let mut h = HeaderMap::new();
        h.insert("cookie", "a=b; smidvi=xyz; c=d".parse().unwrap());
        assert_eq!(key(&h), Some("xyz"));
        h.insert("cookie", "notsmidvi=xyz".parse().unwrap());
        assert_eq!(key(&h), None);
        h.insert("authorization", "Bearer abc".parse().unwrap());
        assert_eq!(key(&h), Some("abc"));
        h.insert("authorization", "Basic abc".parse().unwrap());
        assert_eq!(key(&h), None);
    }

    #[test]
    fn a_pairing_code_works_once_and_not_for_long() {
        let new = || {
            Some(Waiting {
                hash: sha(b"ABCD2345"),
                until: 100,
                wrong: 0,
            })
        };
        let code = plain(" abcd-2345\n");
        let mut w = new();
        assert_eq!(take(&mut w, "ABCD2346", 1), Err(Fault::BadCode));
        assert_eq!(take(&mut w, &code, 1), Ok(()));
        assert_eq!(take(&mut w, &code, 1), Err(Fault::BadCode));
        assert_eq!(take(&mut new(), &code, 100), Err(Fault::BadCode));
        // Something added to the right code is still wrong.
        assert_eq!(
            take(&mut new(), &plain("ABCD2345X"), 1),
            Err(Fault::BadCode)
        );
        let mut w = new();
        for _ in 0..PAIR_TRIES {
            assert!(take(&mut w, "", 1).is_err());
        }
        assert_eq!(take(&mut w, &code, 1), Err(Fault::BadCode));
    }

    #[test]
    fn dummy_hash_uses_same_argon_params_and_never_matches() {
        let parsed = PasswordHash::new(DUMMY_HASH).expect("valid PHC hash");
        assert_eq!(parsed.algorithm.as_str(), "argon2id");
        assert_eq!(parsed.version, Some(19));
        let params = Params::try_from(&parsed).expect("valid params");
        assert_eq!(params.m_cost(), 65_536);
        assert_eq!(params.t_cost(), 3);
        assert_eq!(params.p_cost(), 1);
        for candidate in ["", "password", "correct horse", "0000000000"] {
            assert!(
                argon()
                    .verify_password(candidate.as_bytes(), &parsed)
                    .is_err()
            );
        }
    }

    #[tokio::test]
    async fn dummy_verify_runs_full_argon2_check() {
        let started = std::time::Instant::now();
        dummy_verify("not-a-real-password".into()).await;
        assert!(
            started.elapsed() >= std::time::Duration::from_millis(5),
            "dummy_verify returned too fast ({:?}), Argon2id may have been skipped",
            started.elapsed()
        );
    }
}
