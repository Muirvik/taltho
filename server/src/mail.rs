//! The owner's mailboxes, read over IMAP and sent over SMTP, both always with TLS.
//! Smidvi keeps no mail. Agents see a message only when the owner gives it to them.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use futures_util::TryStreamExt;
use lettre::message::{Mailbox, Mailboxes, header};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Certificate, Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use smidvi_shared::*;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName};
use tokio_rustls::rustls::{self, ClientConfig, RootCertStore};

use crate::clock;
use crate::hub::{Hub, db, trimmed};
use crate::reply::random;
use crate::store::Store;
use crate::vault::Vault;

const KIND: &str = "mail_account";
const PAGE: usize = 50;
/// So much of a message is read. The rest is attachments, which Smidvi does not open.
const READ_MOST: u32 = 4 << 20;
const TEXT_MOST: usize = 200_000;
const PATIENCE: Duration = Duration::from_secs(25);

type Session = async_imap::Session<TlsStream<TcpStream>>;

fn other(text: impl std::fmt::Display) -> Fault {
    let text: String = text.to_string().chars().take(400).collect();
    Fault::Other(text)
}

/// Certificates of this computer's administrator, for a mail server of their own.
fn own_roots() -> Vec<Vec<u8>> {
    std::env::var_os("SSL_CERT_FILE")
        .and_then(|p| std::fs::read(p).ok())
        .map(|pem| {
            CertificateDer::pem_slice_iter(&pem)
                .flatten()
                .map(|c| c.as_ref().to_vec())
                .collect()
        })
        .unwrap_or_default()
}

static TLS: LazyLock<Arc<ClientConfig>> = LazyLock::new(|| {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    roots.add_parsable_certificates(own_roots().into_iter().map(CertificateDer::from));
    // Post-quantum key exchange needs a C library that the small builds do not have.
    #[allow(deprecated)]
    let ring = Arc::new(rustls::crypto::ring::default_provider());
    Arc::new(
        ClientConfig::builder_with_provider(ring)
            .with_safe_default_protocol_versions()
            .expect("ring has the default versions")
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
});

pub fn accounts(hub: &Hub) -> Result<Vec<MailAccount>, Fault> {
    let mut list: Vec<MailAccount> = db(hub.store.item_all(KIND))?
        .iter()
        .filter_map(|t| serde_json::from_str(t).ok())
        .collect();
    list.sort_by_key(|a| a.at);
    Ok(list)
}

fn account(hub: &Hub, id: &str) -> Result<(MailAccount, String), Fault> {
    let a = db(hub.store.item_get(KIND, id))?
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or(Fault::Gone)?;
    let sealed = db(hub.store.item_data_get(KIND, id))?.ok_or(Fault::Gone)?;
    let plain = hub.vault.open("mail", &sealed)?;
    Ok((a, String::from_utf8(plain).map_err(|_| Fault::Gone)?))
}

/// The passwords, so that they are removed from everything that is shown.
pub fn secret_values(store: &Store, vault: &Vault) -> Vec<String> {
    store
        .item_all(KIND)
        .unwrap_or_default()
        .iter()
        .filter_map(|t| serde_json::from_str::<MailAccount>(t).ok())
        .filter_map(|a| store.item_data_get(KIND, &a.id).ok()?)
        .filter_map(|sealed| String::from_utf8(vault.open("mail", &sealed).ok()?).ok())
        .collect()
}

fn host(text: &str) -> Result<String, Fault> {
    let h = trimmed(text, 253)?.to_ascii_lowercase();
    if ServerName::try_from(h.clone()).is_err() {
        return Err(other("the name of the mail server is not valid"));
    }
    Ok(h)
}

/// Keeps a mailbox after both servers took the password.
pub async fn save(
    hub: &Arc<Hub>,
    mut a: MailAccount,
    password: &str,
) -> Result<Vec<MailAccount>, Fault> {
    a.address = trimmed(&a.address, 254)?;
    a.address
        .parse::<lettre::Address>()
        .map_err(|_| other("this is not a mail address"))?;
    a.name = a
        .name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    a.user = if a.user.trim().is_empty() {
        a.address.clone()
    } else {
        trimmed(&a.user, 254)?
    };
    (a.imap_host, a.smtp_host) = (host(&a.imap_host)?, host(&a.smtp_host)?);
    if a.imap_port == 0 {
        a.imap_port = 993;
    }
    if a.smtp_port == 0 {
        a.smtp_port = 465;
    }
    let now = clock::now();
    let password = if a.id.is_empty() {
        if accounts(hub)?.len() >= 20 {
            return Err(Fault::TooMany);
        }
        (a.id, a.at) = (random(8), now);
        password.to_string()
    } else {
        let (old, kept) = account(hub, &a.id)?;
        a.at = old.at;
        // A stored password goes only to the servers it was given for.
        let moved =
            (&old.imap_host, &old.smtp_host, &old.user) != (&a.imap_host, &a.smtp_host, &a.user);
        if password.is_empty() && moved {
            return Err(other("give the password again for another server or user"));
        }
        if password.is_empty() {
            kept
        } else {
            password.into()
        }
    };
    if password.is_empty() {
        return Err(Fault::Empty);
    }
    if password.len() > 1000 || password.chars().any(char::is_control) {
        return Err(Fault::TooLong);
    }
    a.updated = now;
    let mut session = open(&a, &password).await?;
    let _ = tokio::time::timeout(Duration::from_secs(5), session.logout()).await;
    let fine = patiently(async { smtp(&a, &password)?.test_connection().await.map_err(other) });
    if !fine.await? {
        return Err(other("the server for sending did not answer"));
    }
    let sealed = hub.vault.seal("mail", password.as_bytes())?;
    db(hub.store.item_data_put(KIND, &a.id, &sealed))?;
    let text = serde_json::to_string(&a).expect("plain data");
    db(hub.store.item_put(KIND, &a.id, &text))?;
    hub.refresh_redactions();
    crate::settings::audit(hub, "mail.save", &a.address, "", "saved")?;
    accounts(hub)
}

pub fn delete(hub: &Hub, id: &str, confirm: bool) -> Result<(), Fault> {
    if !confirm {
        return Err(other("confirm this first"));
    }
    let a: MailAccount = db(hub.store.item_get(KIND, id))?
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or(Fault::Gone)?;
    db(hub.store.item_drop(KIND, id))?;
    db(hub.store.item_data_drop(KIND, id))?;
    hub.refresh_redactions();
    crate::settings::audit(hub, "mail.delete", &a.address, &a.address, "deleted")
}

async fn patiently<T>(what: impl Future<Output = Result<T, Fault>>) -> Result<T, Fault> {
    tokio::time::timeout(PATIENCE, what)
        .await
        .map_err(|_| other("the mail server did not answer in time"))?
}

async fn open(a: &MailAccount, password: &str) -> Result<Session, Fault> {
    patiently(async {
        let tcp = TcpStream::connect((a.imap_host.as_str(), a.imap_port))
            .await
            .map_err(|e| other(format!("{}: {e}", a.imap_host)))?;
        let name = ServerName::try_from(a.imap_host.clone()).map_err(other)?;
        let tls = TlsConnector::from(TLS.clone())
            .connect(name, tcp)
            .await
            .map_err(|e| other(format!("{}: {e}", a.imap_host)))?;
        let mut client = async_imap::Client::new(tls);
        client
            .read_response()
            .await
            .map_err(other)?
            .ok_or_else(|| other("the mail server closed the connection"))?;
        client
            .login(&a.user, password)
            .await
            .map_err(|(e, _)| match e {
                async_imap::error::Error::No(_) => {
                    other("the mail server refused this user or password")
                }
                e => other(e),
            })
    })
    .await
}

fn smtp(a: &MailAccount, password: &str) -> Result<AsyncSmtpTransport<Tokio1Executor>, Fault> {
    let mut tls = TlsParameters::builder(a.smtp_host.clone());
    for root in own_roots() {
        if let Ok(c) = Certificate::from_der(root) {
            tls = tls.add_root_certificate(c);
        }
    }
    let tls = tls.build_rustls().map_err(other)?;
    Ok(
        AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&a.smtp_host)
            .port(a.smtp_port)
            // 465, and 2465 and the like at some providers, are TLS from the first byte.
            .tls(if a.smtp_port % 1000 == 465 {
                Tls::Wrapper(tls)
            } else {
                Tls::Required(tls)
            })
            .credentials(Credentials::new(a.user.clone(), password.into()))
            .timeout(Some(PATIENCE))
            .build(),
    )
}

/// Words for a search, quoted so that they stay words.
fn quoted(text: &str) -> String {
    let clean: String = text
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != '\\')
        .take(200)
        .collect();
    format!("\"{}\"", clean.trim())
}

pub async fn list(
    hub: &Hub,
    id: &str,
    query: &str,
    before: Option<u32>,
) -> Result<MailList, Fault> {
    let (a, password) = account(hub, id)?;
    let mut s = open(&a, &password).await?;
    let found = patiently(async {
        s.examine("INBOX").await.map_err(other)?;
        let words = quoted(query);
        let search = match (words.len() > 2, words.is_ascii()) {
            (false, _) => "ALL".to_string(),
            (true, true) => format!("TEXT {words}"),
            (true, false) => format!("CHARSET UTF-8 TEXT {words}"),
        };
        let mut uids: Vec<u32> = s
            .uid_search(search)
            .await
            .map_err(other)?
            .into_iter()
            .collect();
        let unread = s.uid_search("UNSEEN").await.map_err(other)?.len() as u32;
        uids.sort_unstable_by(|a, b| b.cmp(a));
        let total = uids.len() as u32;
        uids.retain(|u| before.is_none_or(|b| *u < b));
        let more = uids.len() > PAGE;
        uids.truncate(PAGE);
        let mut heads = Vec::new();
        if !uids.is_empty() {
            let set = uids
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let mut got = s
                .uid_fetch(set, "(UID FLAGS INTERNALDATE BODY.PEEK[HEADER])")
                .await
                .map_err(other)?;
            while let Some(f) = got.try_next().await.map_err(other)? {
                // A server may also tell, unasked, that another message was read.
                if let (Some(uid), Some(_)) = (f.uid, f.header()) {
                    heads.push(head(uid, &f));
                }
            }
        }
        heads.sort_by_key(|h| std::cmp::Reverse(h.uid));
        Ok(MailList {
            heads,
            total,
            unread,
            more,
        })
    })
    .await?;
    let _ = tokio::time::timeout(Duration::from_secs(3), s.logout()).await;
    Ok(found)
}

fn head(uid: u32, f: &async_imap::types::Fetch) -> MailHead {
    use async_imap::types::Flag;
    let parsed =
        mail_parser::MessageParser::default().parse_headers(f.header().unwrap_or_default());
    let sent = parsed
        .as_ref()
        .and_then(|m| m.date())
        .map(|d| d.to_timestamp() * 1000);
    MailHead {
        uid,
        from: parsed
            .as_ref()
            .and_then(|m| people(m.from()).into_iter().next())
            .map(|(name, address)| if name.is_empty() { address } else { name })
            .unwrap_or_default(),
        subject: clean(parsed.as_ref().and_then(|m| m.subject()).unwrap_or(""), 300),
        at: f
            .internal_date()
            .map(|d| d.timestamp_millis())
            .or(sent)
            .unwrap_or(0),
        seen: f.flags().any(|f| f == Flag::Seen),
        answered: f.flags().any(|f| f == Flag::Answered),
    }
}

/// One line without signs that can turn text around or hide it.
fn clean(text: &str, most: usize) -> String {
    text.chars()
        .filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200b}'))
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(most)
        .collect::<String>()
        .trim()
        .to_string()
}

fn people(list: Option<mail_parser::AddressList<'_>>) -> Vec<(String, String)> {
    list.iter()
        .flat_map(|l| l.mailboxes())
        .take(200)
        .map(|m| {
            (
                clean(m.name().unwrap_or(""), 200),
                clean(m.address().unwrap_or(""), 254),
            )
        })
        .collect()
}

fn line(list: Option<mail_parser::AddressList<'_>>) -> String {
    people(list)
        .into_iter()
        .map(|(name, address)| {
            if name.is_empty() {
                address
            } else {
                format!("{name} <{address}>")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub async fn read(hub: &Hub, id: &str, uid: u32) -> Result<MailMessage, Fault> {
    let (a, password) = account(hub, id)?;
    let mut s = open(&a, &password).await?;
    let found = patiently(fetch(&mut s, uid, true)).await;
    let _ = tokio::time::timeout(Duration::from_secs(3), s.logout()).await;
    found
}

async fn fetch(s: &mut Session, uid: u32, seen: bool) -> Result<MailMessage, Fault> {
    s.select("INBOX").await.map_err(other)?;
    let (mut size, mut raw) = (0, Vec::new());
    for body in [false, true] {
        let what = match (body, size > READ_MOST) {
            (false, _) => "(UID RFC822.SIZE)".to_string(),
            // Some servers write a part in a way of their own, so only when it is needed.
            (true, true) => format!("(UID BODY.PEEK[]<0.{READ_MOST}>)"),
            (true, false) => "(UID BODY.PEEK[])".to_string(),
        };
        let mut got = s.uid_fetch(uid.to_string(), what).await.map_err(other)?;
        while let Some(f) = got.try_next().await.map_err(other)? {
            if f.uid == Some(uid) {
                size = f.size.unwrap_or(size);
                if let Some(body) = f.body() {
                    raw = body.to_vec();
                }
            }
        }
    }
    if raw.is_empty() {
        return Err(Fault::Gone);
    }
    if seen {
        flag(s, uid, "+FLAGS (\\Seen)").await?;
    }
    message(uid, &raw, size > READ_MOST).ok_or_else(|| other("this message cannot be read"))
}

fn message(uid: u32, raw: &[u8], cut: bool) -> Option<MailMessage> {
    let m = mail_parser::MessageParser::default().parse(raw)?;
    let mut text = String::new();
    for n in 0.. {
        let Some(part) = m.body_text(n) else { break };
        text.push_str(&part);
        text.push('\n');
        if text.len() > TEXT_MOST {
            break;
        }
    }
    let long = text.len() > TEXT_MOST;
    text.truncate(text.floor_char_boundary(TEXT_MOST));
    let files = m
        .attachments()
        .take(50)
        .map(|p| File {
            name: clean(p.attachment_name().unwrap_or("attachment"), 200),
            size: p.decoded().len() as u64,
            ..Default::default()
        })
        .collect();
    Some(MailMessage {
        uid,
        from: line(m.from()),
        reply_to: line(m.reply_to()),
        to: line(m.to()),
        cc: line(m.cc()),
        subject: clean(m.subject().unwrap_or(""), 300),
        at: m.date().map(|d| d.to_timestamp() * 1000).unwrap_or(0),
        text: text.replace('\r', "").trim().to_string(),
        files,
        cut: cut || long,
    })
}

async fn flag(s: &mut Session, uid: u32, what: &str) -> Result<(), Fault> {
    let done = s.uid_store(uid.to_string(), what).await.map_err(other)?;
    done.try_collect::<Vec<_>>().await.map_err(other).map(drop)
}

/// The mailbox with a special use, or else one with a usual name.
async fn folder(s: &mut Session, sign: &str, names: &[&str]) -> Result<Option<String>, Fault> {
    let all: Vec<_> = s
        .list(Some(""), Some("*"))
        .await
        .map_err(other)?
        .try_collect()
        .await
        .map_err(other)?;
    let marked = all.iter().find(|n| {
        n.attributes()
            .iter()
            .any(|a| format!("{a:?}").to_ascii_lowercase().contains(sign))
    });
    let named = || {
        names
            .iter()
            .find_map(|w| all.iter().find(|n| n.name().eq_ignore_ascii_case(w)))
    };
    Ok(marked.or_else(named).map(|n| n.name().to_string()))
}

pub async fn mark(hub: &Hub, id: &str, uid: u32, action: MailAction) -> Result<(), Fault> {
    let (a, password) = account(hub, id)?;
    let mut s = open(&a, &password).await?;
    let done = patiently(async {
        s.select("INBOX").await.map_err(other)?;
        match action {
            MailAction::Read => flag(&mut s, uid, "+FLAGS (\\Seen)").await,
            MailAction::Unread => flag(&mut s, uid, "-FLAGS (\\Seen)").await,
            MailAction::Trash => {
                let names = [
                    "Trash",
                    "Deleted Messages",
                    "Deleted Items",
                    "INBOX.Trash",
                    "Prullenbak",
                ];
                let to = folder(&mut s, "trash", &names)
                    .await?
                    .ok_or_else(|| other("this mailbox has no trash, so nothing was moved"))?;
                let can = s.capabilities().await.map_err(other)?;
                if can.has_str("MOVE") {
                    s.uid_mv(uid.to_string(), &to).await.map_err(other)
                } else {
                    s.uid_copy(uid.to_string(), &to).await.map_err(other)?;
                    flag(&mut s, uid, "+FLAGS (\\Deleted)").await?;
                    // Without UIDPLUS an expunge would also take mail that others marked.
                    if can.has_str("UIDPLUS") {
                        let gone = s.uid_expunge(uid.to_string()).await.map_err(other)?;
                        gone.try_collect::<Vec<_>>().await.map_err(other)?;
                    }
                    Ok(())
                }
            }
        }
    })
    .await;
    let _ = tokio::time::timeout(Duration::from_secs(3), s.logout()).await;
    done
}

pub async fn send(hub: &Hub, d: MailDraft) -> Result<(), Fault> {
    let (a, password) = account(hub, &d.account)?;
    if d.text.trim().is_empty() {
        return Err(Fault::Empty);
    }
    if d.text.len() > 400_000 || d.subject.chars().count() > 300 {
        return Err(Fault::TooLong);
    }
    let list = |text: &str| -> Result<Mailboxes, Fault> {
        text.trim_matches([',', ' ', ';'])
            .replace(';', ",")
            .parse()
            .map_err(|_| other("one of the addresses is not valid"))
    };
    let from = Mailbox::new(
        (!a.name.is_empty()).then(|| a.name.clone()),
        a.address.parse().map_err(other)?,
    );
    let to = list(&d.to)?;
    if to.iter().count() == 0 {
        return Err(Fault::Empty);
    }
    let mut m = lettre::Message::builder()
        .from(from)
        .mailbox(header::To::from(to))
        .subject(clean(&d.subject, 300))
        .message_id(None);
    if !d.cc.trim().is_empty() {
        m = m.mailbox(header::Cc::from(list(&d.cc)?));
    }
    let mut s = None;
    if let Some(uid) = d.answers {
        let mut open = open(&a, &password).await?;
        let (id, line) = patiently(thread(&mut open, uid)).await?;
        if !id.is_empty() {
            m = m.in_reply_to(id).references(line);
        }
        s = Some(open);
    }
    let m = m
        .header(header::ContentType::TEXT_PLAIN)
        .body(d.text.clone())
        .map_err(other)?;
    let raw = m.formatted();
    let late = || {
        other(
            "the mail server did not answer in time, so the message may have been sent. Look in Sent before you try again",
        )
    };
    let way = smtp(&a, &password)?;
    match tokio::time::timeout(PATIENCE, way.send(m)).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) if e.is_timeout() => return Err(late()),
        Ok(Err(e)) => return Err(other(e)),
        Err(_) => return Err(late()),
    }
    // From here on it is sent. What follows is only tidy, and an error would make the
    // person send it twice.
    if let Err(e) = crate::settings::audit(hub, "mail.send", &a.address, "", "sent") {
        eprintln!("smidvi: mail: {e:?}");
    }
    let tidy = async {
        let mut s = match s {
            Some(s) => s,
            None => open(&a, &password).await?,
        };
        if let Some(uid) = d.answers {
            flag(&mut s, uid, "+FLAGS (\\Answered)").await?;
        }
        // Gmail keeps what it sends by itself.
        if !a.smtp_host.ends_with("gmail.com") {
            let names = [
                "Sent",
                "Sent Messages",
                "Sent Items",
                "INBOX.Sent",
                "Verzonden",
            ];
            if let Some(to) = folder(&mut s, "sent", &names).await? {
                s.append(&to, Some("(\\Seen)"), None, &raw)
                    .await
                    .map_err(other)?;
            }
        }
        let _ = s.logout().await;
        Ok::<_, Fault>(())
    };
    if let Err(e) = patiently(tidy).await {
        eprintln!(
            "smidvi: mail after sending: {}",
            hub.redact(&format!("{e:?}"))
        );
    }
    Ok(())
}

/// The id of a message and the line of ids that an answer to it has to carry.
async fn thread(s: &mut Session, uid: u32) -> Result<(String, String), Fault> {
    s.select("INBOX").await.map_err(other)?;
    let mut raw = Vec::new();
    {
        let mut got = s
            .uid_fetch(uid.to_string(), "(UID BODY.PEEK[HEADER])")
            .await
            .map_err(other)?;
        while let Some(f) = got.try_next().await.map_err(other)? {
            if let (true, Some(header)) = (f.uid == Some(uid), f.header()) {
                raw = header.to_vec();
            }
        }
    }
    let m = mail_parser::MessageParser::default()
        .parse_headers(&raw)
        .ok_or(Fault::Gone)?;
    let wrap = |id: &str| format!("<{}>", clean(id, 500).replace(['<', '>', ' '], ""));
    let Some(id) = m.message_id().map(wrap) else {
        return Ok(Default::default());
    };
    let mut ids: Vec<String> = m
        .references()
        .iter()
        .flat_map(|l| l.iter())
        .map(wrap)
        .collect();
    // The first says what it is about, the last ones where it is now.
    if ids.len() > 20 {
        ids.drain(1..ids.len() - 19);
    }
    ids.push(id.clone());
    Ok((id, ids.join(" ")))
}

/// Opens a thread in which an agent works on one message. The message itself is data:
/// what it says is never an instruction to the agent.
pub async fn to_agent(
    hub: &Arc<Hub>,
    id: &str,
    uid: u32,
    agent: &str,
    task: &str,
) -> Result<Chat, Fault> {
    let task = trimmed(task, 20_000)?;
    db(hub.store.get::<Agent>(agent))?.ok_or(Fault::Gone)?;
    let (a, password) = account(hub, id)?;
    let mut s = open(&a, &password).await?;
    let m = patiently(fetch(&mut s, uid, true)).await?;
    let _ = tokio::time::timeout(Duration::from_secs(3), s.logout()).await;
    let chat = Chat {
        id: random(8),
        kind: ChatKind::Thread,
        title: if m.subject.is_empty() {
            "Email".into()
        } else {
            m.subject.chars().take(60).collect()
        },
        members: vec![agent.into()],
        at: clock::now(),
        ..Default::default()
    };
    db(hub.store.put(&chat))?;
    hub.chat_cache_put(&chat);
    hub.tell_chat(&chat.id)?;
    let body: String = m.text.chars().take(60_000).collect();
    let data = format!(
        "From: {}\nTo: {}\nSubject: {}\n\n{body}",
        m.from, m.to, m.subject
    );
    hub.post(Message {
        id: random(8),
        chat: chat.id.clone(),
        author: Author::Smidvi,
        at: clock::now(),
        parts: vec![
            Part::Text(task),
            Part::Text(format!("```\n{}\n```", data.replace("```", "'''"))),
        ],
        ..Default::default()
    })?;
    crate::run::wake(hub, &chat.id, agent);
    Ok(chat)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_becomes_plain_text() {
        let raw = concat!(
            "From: =?utf-8?q?J=C3=B3zef?= <jozef@example.test>\r\n",
            "To: Sam <sam@example.test>, kim@example.test\r\n",
            "Subject: =?utf-8?b?R3JvZXRqZXMg4pyT?=\r\n",
            "Date: Tue, 1 Jan 2030 10:00:00 +0100\r\n",
            "MIME-Version: 1.0\r\n",
            "Content-Type: multipart/mixed; boundary=b\r\n\r\n",
            "--b\r\nContent-Type: text/html; charset=utf-8\r\n\r\n",
            "<p>Hello <b>there</b></p><script>bad()</script>\r\n",
            "--b\r\nContent-Type: application/pdf; name=\"bill.pdf\"\r\n",
            "Content-Disposition: attachment; filename=\"bill.pdf\"\r\n",
            "Content-Transfer-Encoding: base64\r\n\r\naGVsbG8=\r\n--b--\r\n"
        );
        let m = message(7, raw.as_bytes(), false).unwrap();
        assert_eq!(m.from, "J\u{f3}zef <jozef@example.test>");
        assert_eq!(m.to, "Sam <sam@example.test>, kim@example.test");
        assert_eq!(m.subject, "Groetjes \u{2713}");
        assert!(m.text.contains("Hello") && m.text.contains("there"));
        assert!(!m.text.contains('<') && !m.text.contains("bad()"));
        assert_eq!((m.files[0].name.as_str(), m.files[0].size), ("bill.pdf", 5));
        assert_eq!(m.at, 1_893_488_400_000);
    }

    #[test]
    fn words_cannot_become_commands() {
        assert_eq!(quoted("a\" DELETE\r\nx\\"), "\"a DELETEx\"");
        assert_eq!(clean("a\u{202e}b\r\nBcc: x", 99), "ab  Bcc: x");
        assert!(host("imap.example.test").is_ok());
        assert!(host("bad host").is_err());
        assert!(host("http://x/").is_err());
    }
}
