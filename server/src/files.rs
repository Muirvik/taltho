//! Saves a file that comes in, from the app or from an agent. It goes to the disk piece by
//! piece and gets the hash of its content as its name.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use futures_util::{Stream, StreamExt};
use sha2::{Digest, Sha256};
use smidvi_shared::{Author, Fault, File, FileEntry, Message, Part};
use tokio::io::AsyncWriteExt;
use tokio::time::{Instant, timeout};

use crate::clock;
use crate::hub::{Hub, db};
use crate::reply::{hex, random};

/// How many files may come in at the same time. The next one waits.
pub const AT_ONCE: usize = 4;
/// A sender that is silent for this long is gone.
const SILENT: Duration = Duration::from_secs(60);
/// After the first minute a file has to come in at least this fast, in bytes per second.
const SLOWEST: u64 = 16 << 10;

/// Removes the unfinished file, also when the sender leaves halfway.
struct Unfinished(PathBuf);

impl Drop for Unfinished {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub async fn save<B: AsRef<[u8]>>(
    hub: &Hub,
    name: &str,
    pieces: impl Stream<Item = Result<B, String>>,
) -> Result<File, Fault> {
    save_owned(hub, name, pieces, None).await
}

pub fn scoped_id(owner: Option<(&str, &str)>, data: &[u8]) -> String {
    let mut hash = Sha256::new();
    if let Some((member, chat)) = owner {
        hash.update(b"member:");
        hash.update(member.as_bytes());
        hash.update(b":");
        hash.update(chat.as_bytes());
        hash.update(b"\0");
    }
    hash.update(data);
    hex(&hash.finalize())
}

pub async fn save_owned<B: AsRef<[u8]>>(
    hub: &Hub,
    name: &str,
    pieces: impl Stream<Item = Result<B, String>>,
    owner: Option<(&str, &str)>,
) -> Result<File, Fault> {
    let mut pieces = std::pin::pin!(pieces);
    let place = timeout(SILENT, hub.uploads.acquire()).await;
    let _place = place.map_err(|_| Fault::TooMany)?;
    let ours = |e: std::io::Error| {
        eprintln!("smidvi: files: {e}");
        Fault::Other("the file could not be saved".into())
    };
    let most = hub.config.max_upload_mb << 20;
    let temp = Unfinished(hub.file_path(&format!("new-{}", random(8))));
    let mut file = tokio::fs::File::create(&temp.0).await.map_err(ours)?;
    let (mut hash, mut size, start) = (Sha256::new(), 0u64, Instant::now());
    if let Some((member, chat)) = owner {
        hash.update(b"member:");
        hash.update(member.as_bytes());
        hash.update(b":");
        hash.update(chat.as_bytes());
        hash.update(b"\0");
    }
    loop {
        let piece = timeout(SILENT, pieces.next())
            .await
            .map_err(|_| Fault::Other("the upload stopped halfway".into()))?;
        let Some(piece) = piece else { break };
        let piece = piece.map_err(Fault::Other)?;
        let piece = piece.as_ref();
        size += piece.len() as u64;
        if size > most {
            return Err(Fault::TooLong);
        }
        let seconds = start.elapsed().as_secs();
        if seconds > 60 && size < seconds * SLOWEST {
            return Err(Fault::Other("the upload was too slow".into()));
        }
        hash.update(piece);
        file.write_all(piece).await.map_err(ours)?;
    }
    if size == 0 {
        return Err(Fault::Empty);
    }
    file.flush().await.map_err(ours)?;
    file.sync_all().await.map_err(ours)?;
    let id = hex(&hash.finalize());
    let name: String = name.chars().filter(|c| !c.is_control()).take(200).collect();
    let mime = crate::web::mime_of(&name);
    if !db(hub
        .store
        .add_file_named_owned(&id, size, clock::now(), &name, mime, owner))?
    {
        return Err(Fault::Other(
            "this file content already belongs to another owner or chat".into(),
        ));
    }
    if let Err(e) = tokio::fs::rename(&temp.0, hub.file_path(&id)).await {
        // The same content can already be in use under this name.
        if !hub.file_path(&id).exists() {
            let _ = hub.store.delete_file(&id);
        }
        return Err(ours(e));
    }
    let _ = crate::settings::audit(
        hub,
        "file.save",
        if name.is_empty() { &id } else { &name },
        "none",
        &format!("{size} bytes"),
    );
    Ok(File {
        id,
        mime: mime.into(),
        name,
        size,
    })
}

/// Removes what was still coming in when Smidvi stopped.
pub fn clean(hub: &Hub) {
    let Ok(list) = std::fs::read_dir(hub.config.data.join("files")) else {
        return;
    };
    for f in list.flatten() {
        if f.file_name().to_string_lossy().starts_with("new-") {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// All stored files, with the newest chat and agent where each one was sent.
pub fn list(hub: &Hub) -> Result<Vec<FileEntry>, Fault> {
    let rows = db(hub.store.all_files())?;
    let agents: HashMap<String, String> = db(hub.store.all::<smidvi_shared::Agent>())?
        .into_iter()
        .map(|a| (a.id, a.name))
        .collect();
    let chats: HashMap<String, String> = db(hub.store.all::<smidvi_shared::Chat>())?
        .into_iter()
        .map(|c| {
            let title = if !c.title.is_empty() {
                c.title.clone()
            } else if c.kind == smidvi_shared::ChatKind::Direct {
                c.members
                    .first()
                    .and_then(|id| agents.get(id))
                    .cloned()
                    .unwrap_or_default()
            } else {
                String::new()
            };
            (c.id, title)
        })
        .collect();
    let mut recent: HashMap<String, (Message, File)> = HashMap::new();
    for m in db(hub.store.all_messages())? {
        for p in &m.parts {
            if let Part::File(f) = p {
                recent
                    .entry(f.id.clone())
                    .or_insert_with(|| (m.clone(), f.clone()));
            }
        }
    }
    let mut list = Vec::new();
    for (id, size, at, name, mime) in rows {
        if db(hub.store.file_owner(&id))?.is_some() {
            continue;
        }
        let use_at = recent.get(&id).map(|(m, _)| m.at);
        let (file, chat, chat_title, agent, message) = if let Some((m, f)) = recent.remove(&id) {
            (
                f,
                Some(m.chat.clone()),
                chats.get(&m.chat).cloned().unwrap_or_default(),
                match &m.author {
                    Author::Agent(a) => Some(a.clone()),
                    _ => None,
                },
                Some(m.id),
            )
        } else {
            let clean_name = name.trim().to_string();
            let detected = if mime.is_empty() && !clean_name.is_empty() {
                crate::web::mime_of(&clean_name)
            } else {
                ""
            };
            let mime = if mime.is_empty() {
                detected.to_string()
            } else {
                mime
            };
            (
                File {
                    id: id.clone(),
                    name: clean_name,
                    mime,
                    size,
                },
                None,
                String::new(),
                None,
                None,
            )
        };
        list.push(FileEntry {
            file,
            at: use_at.unwrap_or(at),
            chat,
            chat_title,
            agent,
            message,
        });
    }
    list.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.file.name.cmp(&b.file.name)));
    Ok(list)
}

/// Removes a file from disk, the list and every message that showed it.
pub fn delete(hub: &Hub, id: &str) -> Result<Vec<Message>, Fault> {
    let changed = db(hub.store.delete_file(id))?.ok_or(Fault::Gone)?;
    // The database no longer references this file. A crash here can leave an orphan
    // on disk, but cannot leave a message pointing to content that has been deleted.
    let _ = std::fs::remove_file(hub.file_path(id));
    Ok(changed)
}
