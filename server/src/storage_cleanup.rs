//! Storage policy preview and safe cleanup of orphan files and old trash. Explicit confirmation.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::UNIX_EPOCH;

use smidvi_shared::*;

use crate::clock;
use crate::hub::{Hub, db};
use crate::reply::random;

const PREVIEW: &str = "storage_preview";
const PREVIEW_LIFE: Time = 30 * 60_000;

fn now() -> Time {
    clock::now()
}

fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    let Ok(rd) = std::fs::read_dir(path) else {
        return 0;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if let Ok(md) = entry.metadata() {
            if md.is_dir() {
                total += dir_size(&p);
            } else {
                total += md.len();
            }
        }
    }
    total
}

fn mtime_ms(md: &std::fs::Metadata) -> Time {
    md.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as Time)
        .unwrap_or(0)
}

fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.chars().any(char::is_control)
}

fn candidates(hub: &Hub, after_hours: u32) -> Result<Vec<StorageCandidate>, Fault> {
    let data = &hub.config.data;
    let known: HashSet<String> = db(hub.store.all_files())?
        .into_iter()
        .map(|f| f.0)
        .collect();
    let now_at = now();
    let cutoff = i64::from(after_hours) * 3_600_000;
    let mut list = Vec::new();
    if let Ok(rd) = std::fs::read_dir(data.join("files")) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !safe_name(&name) || name.starts_with("new-") || known.contains(&name) {
                continue;
            }
            let Ok(md) = entry.metadata() else { continue };
            if !md.is_file() {
                continue;
            }
            let at = mtime_ms(&md);
            if now_at.saturating_sub(at) < cutoff {
                continue;
            }
            let bytes = md.len();
            list.push(StorageCandidate {
                id: name.clone(),
                kind: "orphan_file".into(),
                name,
                bytes,
                at,
                reason: format!("Unused file older than {after_hours} hours"),
            });
        }
    }
    if let Ok(rd) = std::fs::read_dir(data.join("trash")) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !safe_name(&name) {
                continue;
            }
            let Ok(md) = entry.metadata() else { continue };
            if !md.is_dir() {
                continue;
            }
            let at = mtime_ms(&md);
            if now_at.saturating_sub(at) < cutoff {
                continue;
            }
            let bytes = dir_size(&entry.path());
            list.push(StorageCandidate {
                id: name.clone(),
                kind: "trash_dir".into(),
                name,
                bytes,
                at,
                reason: format!("Deleted agent folder older than {after_hours} hours"),
            });
        }
    }
    list.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
    Ok(list)
}

fn total_bytes(hub: &Hub) -> u64 {
    let data = &hub.config.data;
    dir_size(data)
}

pub fn preview(hub: &Hub) -> Result<StorageCleanupPreview, Fault> {
    let settings = crate::settings::storage_settings(hub)?;
    let list = candidates(hub, settings.cleanup_after_hours)?;
    let total = total_bytes(hub);
    let planned: u64 = list.iter().map(|c| c.bytes).sum();
    let mut note = if list.is_empty() {
        "Nothing safe to clean up right now.".to_string()
    } else {
        format!(
            "{} candidates, {} bytes. Apply needs explicit confirmation and removes only matching items.",
            list.len(),
            planned
        )
    };
    if settings.max_total_bytes > 0 && total > settings.max_total_bytes {
        note.push_str(&format!(
            " Current size {} bytes is above the policy limit of {} bytes; referenced data is never removed.",
            total, settings.max_total_bytes
        ));
    }
    if settings.auto_cleanup {
        note.push_str(
            " Automatic cleanup removes only old orphan files in data/files, never trash.",
        );
    }
    let preview = StorageCleanupPreview {
        id: random(12),
        generated_at: now(),
        total_bytes: total,
        planned_bytes: planned,
        keep_bytes: total.saturating_sub(planned),
        candidates: list,
        note,
    };
    db(hub.store.item_put(
        PREVIEW,
        &preview.id,
        &serde_json::to_string(&preview).map_err(|e| Fault::Other(e.to_string()))?,
    ))?;
    Ok(preview)
}

pub fn apply(hub: &Hub, preview_id: &str, confirm: bool) -> Result<StorageCleanupResult, Fault> {
    if !confirm {
        return Err(Fault::Other("confirmation is required".into()));
    }
    if !preview_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        || preview_id.is_empty()
    {
        return Err(Fault::Gone);
    }
    let text = db(hub.store.item_get(PREVIEW, preview_id))?.ok_or(Fault::Gone)?;
    let saved: StorageCleanupPreview = serde_json::from_str(&text)
        .map_err(|_| Fault::Other("the cleanup preview is damaged".into()))?;
    if now().saturating_sub(saved.generated_at) > PREVIEW_LIFE {
        db(hub.store.item_drop(PREVIEW, preview_id))?;
        return Err(Fault::Other("the cleanup preview has expired".into()));
    }
    let settings = crate::settings::storage_settings(hub)?;
    let current: HashMap<(String, String), StorageCandidate> =
        candidates(hub, settings.cleanup_after_hours)?
            .into_iter()
            .map(|c| ((c.kind.clone(), c.id.clone()), c))
            .collect();
    let data = &hub.config.data;
    let (mut removed, mut skipped) = (0u32, 0u32);
    let mut freed = 0u64;
    for c in &saved.candidates {
        if !safe_name(&c.id) {
            skipped += 1;
            continue;
        }
        let Some(found) = current.get(&(c.kind.clone(), c.id.clone())) else {
            skipped += 1;
            continue;
        };
        if found.bytes != c.bytes || found.at != c.at {
            skipped += 1;
            continue;
        }
        let ok = match c.kind.as_str() {
            "orphan_file" => std::fs::remove_file(data.join("files").join(&c.id)).is_ok(),
            "trash_dir" => std::fs::remove_dir_all(data.join("trash").join(&c.id)).is_ok(),
            _ => false,
        };
        if ok {
            removed += 1;
            freed = freed.saturating_add(c.bytes);
        } else {
            skipped += 1;
        }
    }
    db(hub.store.item_drop(PREVIEW, preview_id))?;
    let result = StorageCleanupResult {
        preview_id: preview_id.to_string(),
        freed_bytes: freed,
        removed,
        skipped,
        at: now(),
    };
    crate::settings::audit(
        hub,
        "storage.cleanup",
        preview_id,
        &format!("planned {}", saved.planned_bytes),
        &format!("removed {} skipped {} freed {}", removed, skipped, freed),
    )?;
    Ok(result)
}

/// Background policy: only unreferenced files in data/files, and only when opt-in is on.
pub fn auto_cleanup(hub: &Hub) -> Result<u32, Fault> {
    let settings = crate::settings::storage_settings(hub)?;
    if !settings.auto_cleanup {
        return Ok(0);
    }
    let list = candidates(hub, settings.cleanup_after_hours)?;
    let data = &hub.config.data;
    let mut removed = 0u32;
    let mut freed = 0u64;
    for c in list {
        if c.kind != "orphan_file" || !safe_name(&c.id) {
            continue;
        }
        if std::fs::remove_file(data.join("files").join(&c.id)).is_ok() {
            removed += 1;
            freed = freed.saturating_add(c.bytes);
        }
    }
    if removed > 0 {
        crate::settings::audit(
            hub,
            "storage.auto_cleanup",
            "orphan files",
            &format!("{} files", removed),
            &format!("freed {} bytes", freed),
        )?;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::store::Store;
    use std::sync::Arc;

    #[test]
    fn preview_and_apply_only_remove_unreferenced_old_files() {
        let dir = std::env::temp_dir().join(format!("smidvi-storage-{}", random(6)));
        std::fs::create_dir_all(dir.join("files")).unwrap();
        std::fs::create_dir_all(dir.join("trash")).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='plain'\nname='Plain'\ncommand='true'\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let store = Store::open(&dir.join("smidvi.db")).unwrap();
        store.claim("Sam", "$argon2id$x").unwrap();
        store.set("rights_mode", Some("full")).unwrap();
        let hub = Arc::new(Hub::new(config, store).unwrap());
        let mut old_file = std::fs::File::create(dir.join("files/old-orphan")).unwrap();
        std::io::Write::write_all(&mut old_file, b"abc").unwrap();
        let old_t = std::time::SystemTime::UNIX_EPOCH
            + std::time::Duration::from_millis((now() - 48 * 3_600_000) as u64);
        old_file.set_modified(old_t).unwrap();
        drop(old_file);
        std::fs::write(dir.join("files/referenced"), b"keep").unwrap();
        hub.store
            .add_file_named("referenced", 4, now(), "r.txt", "text/plain")
            .unwrap();
        let old = now() - 48 * 3_600_000;
        let mut p = std::fs::File::create(dir.join("files/orphan")).unwrap();
        std::io::Write::write_all(&mut p, b"orphan").unwrap();
        p.set_modified(
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(old as u64),
        )
        .unwrap();
        drop(p);
        let mut st = crate::settings::storage_settings(&hub).unwrap();
        st.cleanup_after_hours = 24;
        db(hub.store.set(
            "storage_settings",
            Some(&serde_json::to_string(&st).unwrap()),
        ))
        .unwrap();
        let prev = preview(&hub).unwrap();
        assert!(
            prev.candidates
                .iter()
                .any(|c| c.id == "old-orphan" && c.kind == "orphan_file")
        );
        assert!(prev.candidates.iter().any(|c| c.id == "orphan"));
        assert!(!prev.candidates.iter().any(|c| c.id == "referenced"));
        assert!(apply(&hub, &prev.id, false).is_err());
        let res = apply(&hub, &prev.id, true).unwrap();
        assert_eq!(res.removed, 2);
        assert!(!dir.join("files/orphan").exists());
        assert!(dir.join("files/referenced").exists());
        let mut auto_file = std::fs::File::create(dir.join("files/auto-orphan")).unwrap();
        std::io::Write::write_all(&mut auto_file, b"auto").unwrap();
        auto_file
            .set_modified(
                std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(old as u64),
            )
            .unwrap();
        drop(auto_file);
        std::fs::create_dir_all(dir.join("trash/old-deleted")).unwrap();
        std::fs::write(dir.join("trash/old-deleted/note"), b"keep on auto").unwrap();
        let trash_dir = std::fs::File::open(dir.join("trash/old-deleted")).unwrap();
        trash_dir
            .set_modified(
                std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(old as u64),
            )
            .unwrap();
        let mut st2 = crate::settings::storage_settings(&hub).unwrap();
        st2.auto_cleanup = true;
        db(hub.store.set(
            "storage_settings",
            Some(&serde_json::to_string(&st2).unwrap()),
        ))
        .unwrap();
        let n = auto_cleanup(&hub).unwrap();
        assert_eq!(n, 1);
        assert!(!dir.join("files/auto-orphan").exists());
        assert!(dir.join("trash/old-deleted/note").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
