//! Vault items with public metadata and encrypted secret fields. Values never go back to the app.

use std::collections::{BTreeMap, HashSet};

use serde_json::Value;
use smidvi_shared::*;

use crate::clock;
use crate::hub::{Hub, db};
use crate::reply::random;
use crate::vault::Vault;

const ITEM: &str = "vault_item";
const KIND: &str = "vault_item";

fn now() -> Time {
    clock::now()
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn valid_env(name: &str) -> bool {
    let mut c = name.chars();
    let Some(first) = c.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
}

fn field_name(name: &str) -> bool {
    let mut c = name.chars();
    let Some(first) = c.next() else {
        return false;
    };
    (first.is_ascii_lowercase() || first == '_')
        && c.all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == '_')
        && name.len() <= 40
}

fn aad(id: &str) -> String {
    format!("vault_item:{id}")
}

fn seal_fields(
    vault: &Vault,
    id: &str,
    fields: &BTreeMap<String, String>,
) -> Result<String, Fault> {
    let text = serde_json::to_string(fields).map_err(|e| Fault::Other(e.to_string()))?;
    vault.seal(&aad(id), text.as_bytes())
}

fn open_fields(vault: &Vault, id: &str, sealed: &str) -> Result<BTreeMap<String, String>, Fault> {
    let bytes = vault.open(&aad(id), sealed)?;
    serde_json::from_slice(&bytes).map_err(|_| Fault::Other("the vault item is damaged".into()))
}

fn from_legacy(s: &Secret) -> VaultItem {
    VaultItem {
        id: s.id.clone(),
        name: s.name.clone(),
        kind: VaultKind::ApiKey,
        username: String::new(),
        url: String::new(),
        env_name: if valid_env(&s.name) {
            s.name.clone()
        } else {
            String::new()
        },
        agents: s.agents.clone(),
        secret_names: vec!["value".into()],
        at: s.at,
        updated: s.updated,
    }
}

fn parse_item(text: &str) -> Option<VaultItem> {
    serde_json::from_str(text).ok()
}

/// Moves old environment-variable secrets into structured vault items, preserving values.
pub fn migrate_legacy(store: &crate::store::Store, vault: &Vault) -> Result<(), Fault> {
    for s in store
        .all::<Secret>()
        .map_err(|_| Fault::Other("the old secrets could not be read".into()))?
    {
        let Some(sealed) = store
            .secret_data(&s.id)
            .map_err(|_| Fault::Other("a secret could not be read".into()))?
        else {
            continue;
        };
        let bytes = vault.open("secret", &sealed)?;
        let value =
            String::from_utf8(bytes).map_err(|_| Fault::Other("a secret is not text".into()))?;
        let mut fields = BTreeMap::new();
        fields.insert("value".to_string(), value);
        let item = VaultItem {
            id: s.id.clone(),
            name: s.name.clone(),
            kind: VaultKind::ApiKey,
            username: String::new(),
            url: String::new(),
            env_name: if valid_env(&s.name) {
                s.name.clone()
            } else {
                String::new()
            },
            agents: s.agents.clone(),
            secret_names: vec!["value".into()],
            at: s.at,
            updated: s.updated,
        };
        let sealed_fields = seal_fields(vault, &item.id, &fields)?;
        db(store.write_vault_item(
            &item.id,
            Some((&serde_json::to_string(&item).unwrap(), &sealed_fields)),
        ))?;
    }
    Ok(())
}

pub fn all(hub: &Hub) -> Result<Vec<VaultItem>, Fault> {
    let mut list: Vec<VaultItem> = db(hub.store.item_all(ITEM))?
        .iter()
        .filter_map(|s| parse_item(s))
        .collect();
    // A legacy row can still be present after an interrupted migration or in a test store.
    for s in db(hub.store.all::<Secret>())? {
        if !list.iter().any(|i| i.id == s.id) {
            list.push(from_legacy(&s));
        }
    }
    list.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(list)
}

pub fn get(hub: &Hub, id: &str) -> Result<VaultItem, Fault> {
    if let Some(text) = db(hub.store.item_get(ITEM, id))? {
        return parse_item(&text).ok_or(Fault::Gone);
    }
    let legacy: Secret = db(hub.store.get(id))?.ok_or(Fault::Gone)?;
    Ok(from_legacy(&legacy))
}

pub fn count(hub: &Hub) -> Result<u32, Fault> {
    Ok(all(hub)?.len() as u32)
}

fn validate_agents(hub: &Hub, agents: &[String]) -> Result<Vec<String>, Fault> {
    let existing = db(hub.store.all::<Agent>())?;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for a in agents {
        if !existing.iter().any(|x| &x.id == a) {
            return Err(Fault::Gone);
        }
        if seen.insert(a.clone()) {
            out.push(a.clone());
        }
    }
    Ok(out)
}

pub fn save(hub: &Hub, device: &str, input: VaultItemInput) -> Result<VaultItem, Fault> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(Fault::Empty);
    }
    if name.chars().count() > 120
        || input.username.chars().count() > 300
        || input.url.chars().count() > 1000
    {
        return Err(Fault::TooLong);
    }
    if name.chars().any(char::is_control)
        || input.username.chars().any(char::is_control)
        || input.url.chars().any(char::is_control)
    {
        return Err(Fault::Other("a vault field has a control character".into()));
    }
    let url = input.url.trim();
    if !url.is_empty() {
        let parsed =
            url::Url::parse(url).map_err(|_| Fault::Other("vault url is not valid".into()))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(Fault::Other("vault url must be http or https".into()));
        }
    }
    let env_name = input.env_name.trim();
    if !env_name.is_empty() {
        if input.kind != VaultKind::ApiKey {
            return Err(Fault::Other(
                "only API keys can use an environment variable".into(),
            ));
        }
        if !valid_env(env_name) {
            return Err(Fault::Other(
                "env_name is not a valid environment variable name".into(),
            ));
        }
    }
    let agents = validate_agents(hub, &input.agents)?;
    let mut id = input.id.trim().to_string();
    let existing = if id.is_empty() {
        None
    } else {
        if !valid_id(&id) {
            return Err(Fault::Other("vault item id has invalid characters".into()));
        }
        if db(hub.store.item_get(ITEM, &id))?.is_none()
            && db(hub.store.get::<Secret>(&id))?.is_some()
        {
            // Migrate one legacy row before editing it.
            let legacy: Secret = db(hub.store.get(&id))?.unwrap();
            let old_fields = db(hub.store.secret_data(&id))?
                .map(|s| hub.vault.open("secret", &s))
                .transpose()?;
            if let Some(bytes) = old_fields {
                let value = String::from_utf8(bytes)
                    .map_err(|_| Fault::Other("a secret is not text".into()))?;
                let item = from_legacy(&legacy);
                let mut map = BTreeMap::new();
                map.insert("value".to_string(), value);
                let sealed = seal_fields(&hub.vault, &id, &map)?;
                db(hub.store.write_vault_item(
                    &id,
                    Some((&serde_json::to_string(&item).unwrap(), &sealed)),
                ))?;
            }
        }
        let text = db(hub.store.item_get(ITEM, &id))?;
        match text {
            Some(t) => {
                Some(parse_item(&t).ok_or(Fault::Other("the vault item is damaged".into()))?)
            }
            None => return Err(Fault::Gone),
        }
    };
    let mut fields = BTreeMap::new();
    if let Some(old) = &existing
        && let Some(sealed) = db(hub.store.item_data_get(KIND, &old.id))?
    {
        fields = open_fields(&hub.vault, &old.id, &sealed)?;
    }
    if input.fields.len() > 30 {
        return Err(Fault::TooMany);
    }
    let mut seen = HashSet::new();
    for f in input.fields {
        if !field_name(&f.name) {
            return Err(Fault::Other("a secret field name is not valid".into()));
        }
        if !seen.insert(f.name.clone()) {
            return Err(Fault::Other("a secret field is listed twice".into()));
        }
        match f.change {
            SecretChange::Keep => {}
            SecretChange::Remove => {
                fields.remove(&f.name);
            }
            SecretChange::Replace(value) => {
                if value.is_empty() {
                    return Err(Fault::Empty);
                }
                if value.len() > 64 << 10 {
                    return Err(Fault::TooLong);
                }
                fields.insert(f.name, value);
            }
        }
    }
    if fields.is_empty() {
        return Err(Fault::Empty);
    }
    let (at, updated) = match &existing {
        Some(old) => (old.at, now()),
        None => {
            if id.is_empty() {
                id = random(8);
            }
            (now(), now())
        }
    };
    let item = VaultItem {
        id: id.clone(),
        name: name.to_string(),
        kind: input.kind,
        username: input.username.trim().to_string(),
        url: url.to_string(),
        env_name: env_name.to_string(),
        agents,
        secret_names: fields.keys().cloned().collect(),
        at,
        updated,
    };
    let sealed = seal_fields(&hub.vault, &id, &fields)?;
    db(hub
        .store
        .write_vault_item(&id, Some((&serde_json::to_string(&item).unwrap(), &sealed))))?;
    hub.refresh_redactions();
    crate::settings::audit(
        hub,
        "vault.save",
        &item.name,
        &format!(
            "{} fields",
            existing.as_ref().map_or(0, |o| o.secret_names.len())
        ),
        &format!("{} fields", item.secret_names.len()),
    )?;
    let _ = device;
    Ok(item)
}

pub fn delete(hub: &Hub, id: &str, confirm: bool) -> Result<(), Fault> {
    if !confirm {
        return Err(Fault::Other("confirmation is required".into()));
    }
    let item = get(hub, id)?;
    db(hub.store.write_vault_item(id, None))?;
    crate::settings::audit(hub, "vault.delete", &item.name, &item.name, "deleted")?;
    hub.refresh_redactions();
    Ok(())
}

/// All secret values of all vault items, for redaction in messages and errors.
pub fn values(store: &crate::store::Store, vault: &Vault) -> Vec<String> {
    let mut values = Vec::new();
    for text in store.item_all(ITEM).unwrap_or_default() {
        let Some(item) = parse_item(&text) else {
            continue;
        };
        if let Ok(Some(sealed)) = store.item_data_get(KIND, &item.id)
            && let Ok(map) = open_fields(vault, &item.id, &sealed)
        {
            for v in map.values() {
                if !v.is_empty() {
                    values.push(v.clone());
                }
            }
        }
    }
    for s in store.all::<Secret>().unwrap_or_default() {
        if let Ok(Some(sealed)) = store.secret_data(&s.id)
            && let Ok(bytes) = vault.open("secret", &sealed)
            && let Ok(text) = String::from_utf8(bytes)
            && !text.is_empty()
        {
            values.push(text);
        }
    }
    values
}

/// Environment values for one agent: API keys with an env name and permission.
pub fn agent_env(hub: &Hub, agent: &str) -> Result<Vec<(String, String)>, Fault> {
    let mut env = Vec::new();
    for item in all(hub)? {
        if item.kind != VaultKind::ApiKey
            || item.env_name.is_empty()
            || !valid_env(&item.env_name)
            || !item.agents.iter().any(|a| a == agent)
        {
            continue;
        }
        let sealed = db(hub.store.item_data_get(KIND, &item.id))?
            .ok_or_else(|| Fault::Other("a secret is missing from the vault".into()))?;
        let map = open_fields(&hub.vault, &item.id, &sealed)?;
        if let Some(value) = map.get("value").or_else(|| map.values().next()) {
            env.push((item.env_name.clone(), value.clone()));
        }
    }
    Ok(env)
}

pub fn legacy_list(hub: &Hub) -> Result<Vec<Secret>, Fault> {
    let mut list: Vec<Secret> = all(hub)?
        .into_iter()
        .map(|i| Secret {
            id: i.id,
            name: if i.env_name.is_empty() {
                i.name
            } else {
                i.env_name
            },
            agents: i.agents,
            at: i.at,
            updated: i.updated,
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(list)
}

pub fn save_legacy(
    hub: &Hub,
    device: &str,
    id: String,
    name: String,
    value: Option<String>,
    agents: Vec<String>,
) -> Result<Secret, Fault> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(Fault::Empty);
    }
    if !valid_env(&name) && !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(Fault::Other(
            "a secret name must be a valid environment variable".into(),
        ));
    }
    let existing = if id.is_empty() {
        None
    } else {
        get(hub, &id).ok()
    };
    let mut fields = Vec::new();
    if existing.is_none() {
        let Some(v) = value else {
            return Err(Fault::Empty);
        };
        fields.push(VaultField {
            name: "value".into(),
            change: SecretChange::Replace(v),
        });
    } else if let Some(v) = value {
        fields.push(VaultField {
            name: "value".into(),
            change: SecretChange::Replace(v),
        });
    } else {
        fields.push(VaultField {
            name: "value".into(),
            change: SecretChange::Keep,
        });
    }
    let kind = existing
        .as_ref()
        .map(|e| e.kind)
        .unwrap_or(VaultKind::ApiKey);
    let username = existing
        .as_ref()
        .map(|e| e.username.clone())
        .unwrap_or_default();
    let url = existing.as_ref().map(|e| e.url.clone()).unwrap_or_default();
    let item = save(
        hub,
        device,
        VaultItemInput {
            id,
            name: name.clone(),
            kind,
            username,
            url,
            env_name: name.clone(),
            agents,
            fields,
        },
    );
    let item = item?;
    Ok(Secret {
        id: item.id,
        name,
        agents: item.agents,
        at: item.at,
        updated: item.updated,
    })
}

pub fn parse_kind(text: &str) -> Option<VaultKind> {
    match text.trim().to_lowercase().as_str() {
        "login" => Some(VaultKind::Login),
        "card" | "kaart" => Some(VaultKind::Card),
        "contact" | "contactgegevens" => Some(VaultKind::Contact),
        "api_key" | "api key" | "apikey" | "api-key" => Some(VaultKind::ApiKey),
        "crypto" => Some(VaultKind::Crypto),
        _ => None,
    }
}

/// Parses one CSV row with quoted fields.
fn csv_row(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    quoted = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            quoted = true;
        } else if c == ',' {
            out.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    out.push(cur.trim().to_string());
    out
}

pub fn import_csv(hub: &Hub, device: &str, csv: &str, confirm: bool) -> Result<VaultImport, Fault> {
    if !confirm {
        return Err(Fault::Other("confirmation is required".into()));
    }
    let mut lines = csv.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().ok_or(Fault::Empty)?;
    let heads: Vec<String> = csv_row(header)
        .into_iter()
        .map(|h| h.to_lowercase())
        .collect();
    let col = |name: &str| heads.iter().position(|h| h == name);
    let (Some(name_i), Some(kind_i), Some(secret_i)) =
        (col("name"), col("kind"), col("secret_value"))
    else {
        return Err(Fault::Other(
            "CSV needs name, kind and secret_value columns".into(),
        ));
    };
    let mut imported = 0u32;
    let mut skipped = 0u32;
    for line in lines.take(1000) {
        let row = csv_row(line);
        let get = |i: Option<usize>| i.and_then(|x| row.get(x)).cloned().unwrap_or_default();
        let Some(kind) = parse_kind(&get(Some(kind_i))) else {
            skipped += 1;
            continue;
        };
        let name = get(Some(name_i));
        let secret = get(Some(secret_i));
        let secret_name = if get(col("secret_name")).is_empty() {
            "value".into()
        } else {
            get(col("secret_name"))
        };
        let agents: Vec<String> = if get(col("agents")).is_empty() {
            vec![]
        } else {
            get(col("agents"))
                .split(';')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };
        let input = VaultItemInput {
            id: String::new(),
            name,
            kind,
            username: get(col("username")),
            url: get(col("url")),
            env_name: get(col("env_name")),
            agents,
            fields: vec![VaultField {
                name: secret_name,
                change: SecretChange::Replace(secret),
            }],
        };
        if save(hub, device, input).is_ok() {
            imported += 1;
        } else {
            skipped += 1;
        }
    }
    crate::settings::audit(
        hub,
        "vault.import",
        "CSV",
        "none",
        &format!("{imported} imported, {skipped} skipped"),
    )?;
    Ok(VaultImport { imported, skipped })
}

#[allow(dead_code)]
fn _json(_: Value) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::store::Store;
    use std::sync::Arc;

    fn temp_hub() -> (Arc<Hub>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("smidvi-vault-{}", random(6)));
        std::fs::create_dir_all(dir.join("files")).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='plain'\nname='Plain'\ncommand='true'\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let store = Store::open(&dir.join("smidvi.db")).unwrap();
        store.claim("Sam", "$argon2id$x").unwrap();
        store.set("rights_mode", Some("full")).unwrap();
        store
            .put(&Agent {
                id: "a1".into(),
                name: "A".into(),
                brain: "plain".into(),
                ..Default::default()
            })
            .unwrap();
        let hub = Arc::new(Hub::new(config, store).unwrap());
        (hub, dir)
    }

    #[test]
    fn vault_add_edit_keep_replace_remove_delete_and_no_secret_returned() {
        let (hub, dir) = temp_hub();
        let secret = "super-secret-pw-123";
        let item = save(
            &hub,
            "dev",
            VaultItemInput {
                id: String::new(),
                name: "Example login".into(),
                kind: VaultKind::Login,
                username: "sam@example.test".into(),
                url: "https://example.test/login".into(),
                env_name: String::new(),
                agents: vec!["a1".into()],
                fields: vec![VaultField {
                    name: "password".into(),
                    change: SecretChange::Replace(secret.into()),
                }],
            },
        )
        .unwrap();
        assert_eq!(item.secret_names, vec!["password"]);
        let shown = serde_json::to_string(&item).unwrap();
        assert!(!shown.contains(secret));
        let sealed = hub.store.item_data_get(KIND, &item.id).unwrap().unwrap();
        assert!(!sealed.contains(secret));
        let fields = open_fields(&hub.vault, &item.id, &sealed).unwrap();
        assert_eq!(fields.get("password").unwrap(), secret);
        let audit = crate::settings::audit_page(&hub, "", "vault", None, 50).unwrap();
        assert!(audit.entries.iter().any(|e| e.action == "vault.save"));
        assert!(!format!("{audit:?}").contains(secret));

        // Change metadata and keep the existing secret.
        let edited = save(
            &hub,
            "dev",
            VaultItemInput {
                id: item.id.clone(),
                name: "Nieuwe naam".into(),
                kind: VaultKind::Login,
                username: "sam@example.test".into(),
                url: "https://example.test/login".into(),
                env_name: String::new(),
                agents: vec!["a1".into()],
                fields: vec![VaultField {
                    name: "password".into(),
                    change: SecretChange::Keep,
                }],
            },
        )
        .unwrap();
        assert_eq!(edited.name, "Nieuwe naam");
        let fields = open_fields(
            &hub.vault,
            &item.id,
            &hub.store.item_data_get(KIND, &item.id).unwrap().unwrap(),
        )
        .unwrap();
        assert_eq!(fields.get("password").unwrap(), secret);

        // Replace the secret and add/remove another field.
        let replaced = "new-secret-456";
        save(
            &hub,
            "dev",
            VaultItemInput {
                id: item.id.clone(),
                name: "Nieuwe naam".into(),
                kind: VaultKind::Login,
                username: "sam@example.test".into(),
                url: "https://example.test/login".into(),
                env_name: String::new(),
                agents: vec!["a1".into()],
                fields: vec![
                    VaultField {
                        name: "password".into(),
                        change: SecretChange::Replace(replaced.into()),
                    },
                    VaultField {
                        name: "totp".into(),
                        change: SecretChange::Replace("otpauth://x".into()),
                    },
                ],
            },
        )
        .unwrap();
        let fields = open_fields(
            &hub.vault,
            &item.id,
            &hub.store.item_data_get(KIND, &item.id).unwrap().unwrap(),
        )
        .unwrap();
        assert_eq!(fields.get("password").unwrap(), replaced);
        assert!(fields.contains_key("totp"));
        let removed = save(
            &hub,
            "dev",
            VaultItemInput {
                id: item.id.clone(),
                name: "Nieuwe naam".into(),
                kind: VaultKind::Login,
                username: "sam@example.test".into(),
                url: "https://example.test/login".into(),
                env_name: String::new(),
                agents: vec!["a1".into()],
                fields: vec![
                    VaultField {
                        name: "totp".into(),
                        change: SecretChange::Remove,
                    },
                    VaultField {
                        name: "password".into(),
                        change: SecretChange::Keep,
                    },
                ],
            },
        )
        .unwrap();
        assert_eq!(removed.secret_names, vec!["password"]);
        // Removing the last secret is refused.
        assert!(
            save(
                &hub,
                "dev",
                VaultItemInput {
                    id: item.id.clone(),
                    name: "Nieuwe naam".into(),
                    kind: VaultKind::Login,
                    username: String::new(),
                    url: String::new(),
                    env_name: String::new(),
                    agents: vec![],
                    fields: vec![VaultField {
                        name: "password".into(),
                        change: SecretChange::Remove
                    }],
                },
            )
            .is_err()
        );

        // API key with env name and agent permission.
        let key = save(
            &hub,
            "dev",
            VaultItemInput {
                id: String::new(),
                name: "Service key".into(),
                kind: VaultKind::ApiKey,
                username: String::new(),
                url: String::new(),
                env_name: "MY_SERVICE_KEY".into(),
                agents: vec!["a1".into()],
                fields: vec![VaultField {
                    name: "value".into(),
                    change: SecretChange::Replace("api-secret-999".into()),
                }],
            },
        )
        .unwrap();
        assert_eq!(
            agent_env(&hub, "a1").unwrap(),
            vec![("MY_SERVICE_KEY".to_string(), "api-secret-999".to_string())]
        );
        assert!(agent_env(&hub, "other").unwrap().is_empty());
        save(
            &hub,
            "dev",
            VaultItemInput {
                id: key.id.clone(),
                name: "Service key".into(),
                kind: VaultKind::ApiKey,
                username: String::new(),
                url: String::new(),
                env_name: "MY_SERVICE_KEY".into(),
                agents: vec![],
                fields: vec![],
            },
        )
        .unwrap();
        assert!(agent_env(&hub, "a1").unwrap().is_empty());
        hub.refresh_redactions();
        assert!(
            !hub.redact("value api-secret-999 and new-secret-456")
                .contains("api-secret-999")
        );
        assert!(!hub.redact("new-secret-456").contains("new-secret-456"));

        assert!(delete(&hub, &key.id, false).is_err());
        delete(&hub, &key.id, true).unwrap();
        assert!(get(&hub, &key.id).is_err());
        assert!(
            !all(&hub)
                .unwrap()
                .iter()
                .any(|x| x.id == item.id && x.secret_names.is_empty())
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn old_env_secrets_migrate_with_env_and_legacy_api() {
        let dir = std::env::temp_dir().join(format!("smidvi-vault-mig-{}", random(6)));
        std::fs::create_dir_all(dir.join("files")).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let store = Store::open(&dir.join("smidvi.db")).unwrap();
        store.claim("Sam", "$argon2id$x").unwrap();
        store.set("rights_mode", Some("full")).unwrap();
        let vault = Vault::new(&dir);
        let sealed = vault.seal("secret", b"old-secret-777").unwrap();
        let secret = Secret {
            id: "old1".into(),
            name: "OLD_KEY".into(),
            agents: vec!["a1".into()],
            at: 1,
            updated: 2,
        };
        store.put(&secret).unwrap();
        store.put_secret_data("old1", &sealed).unwrap();
        store
            .put(&Agent {
                id: "a1".into(),
                name: "A".into(),
                brain: "plain".into(),
                ..Default::default()
            })
            .unwrap();
        let hub = Arc::new(Hub::new(config, store).unwrap());
        let list = all(&hub).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "old1");
        assert_eq!(list[0].kind, VaultKind::ApiKey);
        assert_eq!(list[0].env_name, "OLD_KEY");
        assert_eq!(list[0].secret_names, vec!["value"]);
        assert_eq!(
            agent_env(&hub, "a1").unwrap(),
            vec![("OLD_KEY".into(), "old-secret-777".into())]
        );
        assert_eq!(legacy_list(&hub).unwrap()[0].name, "OLD_KEY");
        assert!(hub.store.all::<Secret>().unwrap().is_empty());
        let audit = crate::settings::audit_page(&hub, "", "", None, 10).unwrap();
        assert!(!format!("{audit:?}").contains("old-secret-777"));
        // Old API still updates and deletes through the migrated item.
        let s = save_legacy(
            &hub,
            "dev",
            "old1".into(),
            "OLD_KEY".into(),
            Some("second".into()),
            vec!["a1".into()],
        )
        .unwrap();
        assert_eq!(s.id, "old1");
        assert_eq!(agent_env(&hub, "a1").unwrap()[0].1, "second");
        let s = save_legacy(&hub, "dev", "old1".into(), "OLD_KEY".into(), None, vec![]).unwrap();
        assert_eq!(s.agents.len(), 0);
        delete(&hub, "old1", true).unwrap();
        assert!(legacy_list(&hub).unwrap().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn csv_import_refuses_without_confirm_and_keeps_secrets_out_of_result() {
        let (hub, dir) = temp_hub();
        let csv = "name,kind,username,url,env_name,agents,secret_name,secret_value\n\"Bank, privé\",login,sam@example.test,https://bank.test/login,,a1,password,\"geheime, waarde\"\nApi,api_key,,,API_TOKEN,a1,value,token-123\nKapot,onbekend,,,,,,x\n";
        assert!(import_csv(&hub, "dev", csv, false).is_err());
        let res = import_csv(&hub, "dev", csv, true).unwrap();
        assert_eq!((res.imported, res.skipped), (2, 1));
        assert!(!format!("{res:?}").contains("geheime"));
        let list = all(&hub).unwrap();
        assert!(
            list.iter()
                .any(|i| i.name == "Bank, privé" && i.kind == VaultKind::Login)
        );
        assert!(
            list.iter()
                .any(|i| i.name == "Api" && i.secret_names == vec!["value"])
        );
        assert!(!serde_json::to_string(&list).unwrap().contains("token-123"));
        let audit = crate::settings::audit_page(&hub, "CSV", "", None, 20).unwrap();
        assert!(!format!("{audit:?}").contains("token-123"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

// ---------- Explicit owner-only TOTP ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TotpHash {
    Sha1,
    Sha256,
    Sha512,
}

fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut clean = String::new();
    for c in text.chars() {
        if c.is_whitespace() || c == '-' {
            continue;
        }
        if c == '=' {
            continue;
        }
        let up = c.to_ascii_uppercase();
        if !(up.is_ascii_uppercase() || ('2'..='7').contains(&up)) {
            return None;
        }
        clean.push(up);
    }
    if clean.is_empty() || clean.len() > 2048 {
        return None;
    }
    let mut out = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0u32);
    for c in clean.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'2'..=b'7' => c - b'2' + 26,
            _ => return None,
        };
        buffer = (buffer << 5) | u32::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    let bit_len = (msg.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, word) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

fn hash_with(alg: TotpHash, data: &[u8]) -> Vec<u8> {
    use sha2::Digest;
    match alg {
        TotpHash::Sha1 => sha1(data).to_vec(),
        TotpHash::Sha256 => sha2::Sha256::digest(data).to_vec(),
        TotpHash::Sha512 => sha2::Sha512::digest(data).to_vec(),
    }
}

fn hmac_with(alg: TotpHash, key: &[u8], msg: &[u8]) -> Vec<u8> {
    let block = match alg {
        TotpHash::Sha512 => 128,
        _ => 64,
    };
    let mut key = key.to_vec();
    if key.len() > block {
        key = hash_with(alg, &key);
    }
    key.resize(block, 0);
    let mut inner = Vec::with_capacity(block + msg.len());
    let mut outer = Vec::with_capacity(block + block);
    for b in &key {
        inner.push(b ^ 0x36);
        outer.push(b ^ 0x5c);
    }
    inner.extend_from_slice(msg);
    let middle = hash_with(alg, &inner);
    outer.extend_from_slice(&middle);
    hash_with(alg, &outer)
}

fn totp_at(
    secret: &[u8],
    unix_secs: u64,
    period: u32,
    digits: u32,
    alg: TotpHash,
) -> (String, u32) {
    let period = period.clamp(15, 120) as u64;
    let counter = unix_secs / period;
    let mac = hmac_with(alg, secret, &counter.to_be_bytes());
    let offset = (mac.last().copied().unwrap_or(0) & 0x0f) as usize;
    let mut binary = 0u64;
    for i in 0..4 {
        binary = (binary << 8) | u64::from(mac.get(offset + i).copied().unwrap_or(0));
    }
    binary &= 0x7fff_ffff;
    let modulo = 10u64.pow(digits.clamp(6, 8));
    let code = format!(
        "{:0width$}",
        (binary % modulo) as u32,
        width = digits as usize
    );
    let left = period - (unix_secs % period);
    (code, left as u32)
}

struct TotpSetup {
    secret: Vec<u8>,
    period: u32,
    digits: u32,
    alg: TotpHash,
}

fn parse_totp(value: &str) -> Result<TotpSetup, Fault> {
    let value = value.trim();
    if value.is_empty() || value.len() > 8192 {
        return Err(Fault::Other(
            "this vault item has no valid two-step key".into(),
        ));
    }
    let (secret_text, mut period, digits, alg) = if value.starts_with("otpauth://") {
        let url = url::Url::parse(value)
            .map_err(|_| Fault::Other("this vault item has no valid two-step key".into()))?;
        if !url
            .host_str()
            .is_some_and(|h| h.eq_ignore_ascii_case("totp"))
        {
            return Err(Fault::Other("only TOTP two-step keys are supported".into()));
        }
        let mut secret = None;
        let mut period = 30u32;
        let mut digits = 6u32;
        let mut alg = TotpHash::Sha1;
        for (k, v) in url.query_pairs() {
            match k.to_lowercase().as_str() {
                "secret" => secret = Some(v.to_string()),
                "period" => {
                    period = v.parse().map_err(|_| {
                        Fault::Other("this vault item has no valid two-step key".into())
                    })?
                }
                "digits" => {
                    digits = v.parse().map_err(|_| {
                        Fault::Other("this vault item has no valid two-step key".into())
                    })?
                }
                "algorithm" => {
                    alg = match v.to_uppercase().as_str() {
                        "SHA1" | "SHA-1" => TotpHash::Sha1,
                        "SHA256" | "SHA-256" => TotpHash::Sha256,
                        "SHA512" | "SHA-512" => TotpHash::Sha512,
                        _ => {
                            return Err(Fault::Other(
                                "this TOTP algorithm is not supported".into(),
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        (
            secret
                .ok_or_else(|| Fault::Other("this vault item has no valid two-step key".into()))?,
            period,
            digits,
            alg,
        )
    } else {
        (value.to_string(), 30, 6, TotpHash::Sha1)
    };
    period = period.clamp(15, 120);
    if !(6..=8).contains(&digits) {
        return Err(Fault::Other("TOTP digits must be 6 to 8".into()));
    }
    let secret = base32_decode(&secret_text)
        .ok_or_else(|| Fault::Other("this vault item has no valid two-step key".into()))?;
    Ok(TotpSetup {
        secret,
        period,
        digits,
        alg,
    })
}

pub fn totp(hub: &Hub, id: &str) -> Result<TotpCode, Fault> {
    let item = get(hub, id)?;
    let fields = if let Some(sealed) = db(hub.store.item_data_get(KIND, &item.id))? {
        open_fields(&hub.vault, &item.id, &sealed)?
    } else {
        let mut map = BTreeMap::new();
        if let Some(secret) = db(hub.store.get::<Secret>(&item.id))? {
            if let Some(sealed) = db(hub.store.secret_data(&item.id))? {
                let bytes = hub.vault.open("secret", &sealed)?;
                let text = String::from_utf8(bytes).map_err(|_| {
                    Fault::Other("this vault item has no valid two-step key".into())
                })?;
                map.insert("value".into(), text);
            }
            let _ = secret;
        }
        map
    };
    let raw = fields
        .get("two_step_key")
        .or_else(|| fields.get("totp"))
        .or_else(|| fields.get("two_factor_key"))
        .ok_or_else(|| Fault::Other("this vault item has no valid two-step key".into()))?;
    let setup = parse_totp(raw)?;
    let at = now();
    let (code, seconds_left) = totp_at(
        &setup.secret,
        (at / 1000).max(0) as u64,
        setup.period,
        setup.digits,
        setup.alg,
    );
    crate::settings::audit(
        hub,
        "vault.totp",
        &item.name,
        "owner requested",
        "code issued to owner only",
    )?;
    Ok(TotpCode {
        item_id: item.id,
        item_name: item.name,
        code,
        seconds_left,
        period: setup.period,
        digits: setup.digits,
        at,
    })
}

#[cfg(test)]
mod totp_tests {
    use super::*;

    #[test]
    fn totp_matches_rfc_6238_vectors() {
        let secret = b"12345678901234567890";
        assert_eq!(totp_at(secret, 59, 30, 8, TotpHash::Sha1).0, "94287082");
        let sha256 = b"12345678901234567890123456789012";
        assert_eq!(totp_at(sha256, 59, 30, 8, TotpHash::Sha256).0, "46119246");
        let sha512 = b"1234567890123456789012345678901234567890123456789012345678901234";
        assert_eq!(totp_at(sha512, 59, 30, 8, TotpHash::Sha512).0, "90693936");
        let setup = parse_totp(
            "otpauth://totp/Test:me?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&digits=8&period=30",
        )
        .unwrap();
        assert_eq!(
            totp_at(&setup.secret, 59, setup.period, setup.digits, setup.alg).0,
            "94287082"
        );
        assert!(parse_totp("not base32 !!!").is_err());
    }
}
