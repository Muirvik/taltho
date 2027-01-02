//! Skills: saved ways of working, importing them safely, and the bundled library.

use std::collections::HashSet;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use smidvi_shared::*;

use crate::clock;
use crate::hub::{Hub, db};
use crate::reply::random;

pub const MAX_NAME: usize = 64;
pub const MAX_DESCRIPTION: usize = 300;
pub const MAX_BODY: usize = 200_000;
pub const MAX_FILE: usize = 256 << 10;
pub const MAX_TOTAL: usize = 2 << 20;
pub const MAX_FILES: usize = 100;
const MAX_ENTRIES: usize = 200;
const MAX_ZIP_EXPANSION: usize = 200;
const PROPOSALS_MOST: usize = 50;
const LIBRARY_PAGE: usize = 200;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Library {
    pub sources: Vec<LibrarySource>,
    pub skills: Vec<LibrarySkill>,
}

pub fn library_path(web: &Path) -> std::path::PathBuf {
    web.join("skill-library.json")
}

pub fn load_library(web: &Path) -> Result<Library, String> {
    let path = library_path(web);
    let raw = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut lib: Library =
        serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", path.display()))?;
    if lib.skills.len() > 20_000 || lib.sources.len() > 200 {
        return Err("the skill library is too large".into());
    }
    lib.sources.truncate(200);
    lib.skills.retain(|s| s.source < lib.sources.len());
    Ok(lib)
}

fn library(hub: &Hub) -> Result<&Library, String> {
    hub.library
        .get_or_init(|| load_library(&hub.config.web))
        .as_ref()
        .map_err(Clone::clone)
}

pub fn check_fields(
    name: &str,
    description: &str,
    body: &str,
) -> Result<(String, String, String), String> {
    let name = name.trim();
    if name.is_empty()
        || name.len() > MAX_NAME
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        || name.starts_with('-')
        || name.ends_with('-')
    {
        return Err("a skill name uses lowercase letters, digits and hyphens, up to 64".into());
    }
    let description = description.trim();
    if description.is_empty() || description.chars().count() > MAX_DESCRIPTION {
        return Err(format!(
            "a skill description is 1 to {MAX_DESCRIPTION} characters"
        ));
    }
    let body = body.trim();
    if body.is_empty() || body.len() > MAX_BODY {
        return Err(format!("a skill text is 1 to {MAX_BODY} bytes"));
    }
    Ok((name.into(), description.into(), body.into()))
}

pub fn validate_skill(hub: &Hub, skill: &mut Skill) -> Result<(), Fault> {
    let (name, description, body) =
        check_fields(&skill.name, &skill.description, &skill.body).map_err(Fault::Other)?;
    let agent_list = db(hub.store.all::<Agent>())?;
    let known: HashSet<String> = agent_list.iter().map(|a| a.id.clone()).collect();
    let mut agents: Vec<String> = skill
        .agents
        .drain(..)
        .filter(|a| known.contains(a))
        .collect();
    agents.sort();
    agents.dedup();
    (skill.name, skill.description, skill.body, skill.agents) = (name, description, body, agents);
    if skill.all_agents {
        skill.agents.clear();
    }
    let taken = db(hub.store.all::<Skill>())?
        .into_iter()
        .any(|s| s.id != skill.id && s.name == skill.name);
    if taken {
        return Err(Fault::Other(format!(
            "a skill named {:?} already exists",
            skill.name
        )));
    }
    let limit = crate::settings::memory_settings(hub)?.skills_per_agent as usize;
    let existing = db(hub.store.all::<Skill>())?;
    let agent_names: std::collections::HashMap<String, String> = agent_list
        .iter()
        .map(|a| (a.id.clone(), a.name.clone()))
        .collect();
    let targets: Vec<String> = if skill.all_agents {
        agent_list.into_iter().map(|a| a.id).collect()
    } else {
        skill.agents.clone()
    };
    for agent in &targets {
        let count = existing
            .iter()
            .filter(|s| s.id != skill.id && (s.all_agents || s.agents.iter().any(|a| a == agent)))
            .count();
        if count >= limit {
            let label = agent_names
                .get(agent)
                .filter(|n| !n.trim().is_empty())
                .map(String::as_str)
                .unwrap_or(agent.as_str());
            return Err(Fault::Other(format!(
                "the skill limit of {limit} for agent {label} has been reached"
            )));
        }
    }
    let count = existing.iter().filter(|s| s.id != skill.id).count();
    if targets.is_empty() && count >= limit {
        return Err(Fault::Other(format!(
            "the skill limit of {limit} has been reached"
        )));
    }
    Ok(())
}

pub fn save(hub: &Arc<Hub>, mut skill: Skill) -> Result<Skill, Fault> {
    validate_skill(hub, &mut skill)?;
    let now = clock::now();
    if skill.id.is_empty() {
        (skill.id, skill.at) = (random(8), now);
    } else {
        let old: Skill = db(hub.store.get(&skill.id))?.ok_or(Fault::Gone)?;
        skill.at = old.at;
    }
    skill.updated = now;
    db(hub.store.put(&skill))?;
    hub.live().publish(Event::Skill(skill.info()));
    Ok(skill)
}

pub fn delete(hub: &Arc<Hub>, id: &str) -> Result<(), Fault> {
    if !db(hub.store.drop_one::<Skill>(id))? {
        return Err(Fault::Gone);
    }
    hub.live().publish(Event::SkillGone { id: id.into() });
    Ok(())
}

pub fn list(hub: &Hub) -> Result<Vec<SkillInfo>, Fault> {
    let mut list: Vec<Skill> = db(hub.store.all::<Skill>())?;
    list.sort_by(|a, b| (a.name.to_lowercase(), &a.name).cmp(&(b.name.to_lowercase(), &b.name)));
    Ok(list.iter().map(Skill::info).collect())
}

pub fn proposals(hub: &Hub) -> Result<Vec<SkillProposal>, Fault> {
    let mut list: Vec<SkillProposal> = db(hub.store.all::<SkillProposal>())?;
    list.sort_by_key(|p| -p.at);
    Ok(list)
}

/// Only the names and descriptions of skills that are on and allow this agent.
pub fn allowed(hub: &Hub, agent: &str) -> Result<Vec<Skill>, Fault> {
    let mut list: Vec<Skill> = db(hub.store.all::<Skill>())?
        .into_iter()
        .filter(|s| s.on && (s.all_agents || s.agents.iter().any(|a| a == agent)))
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(list)
}

pub fn prompt(hub: &Hub, agent: &str) -> Result<String, Fault> {
    let list = allowed(hub, agent)?;
    if list.is_empty() {
        return Ok(String::new());
    }
    let mut s = String::from(
        "\n\nSkills you may use (read one with the read_skill tool when you need it):",
    );
    for skill in &list {
        s.push_str(&format!("\n- {}: {}", skill.name, skill.description));
    }
    Ok(s)
}

pub fn read_for(hub: &Hub, agent: &str, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("give the name of a skill".into());
    }
    let found = db(hub.store.all::<Skill>())
        .map_err(|_| "Smidvi could not read its skills".to_string())?
        .into_iter()
        .find(|s| s.name == name);
    match found {
        Some(skill)
            if skill.on && (skill.all_agents || skill.agents.iter().any(|a| a == agent)) =>
        {
            Ok(format!(
                "# {}\n\n{}\n\n{}",
                skill.name, skill.description, skill.body
            ))
        }
        _ => Err("no skill with that name is available to you".into()),
    }
}

pub fn propose(
    hub: &Arc<Hub>,
    agent: &str,
    name: &str,
    description: &str,
    body: &str,
    why: &str,
) -> Result<String, String> {
    let (name, description, body) = check_fields(name, description, body)?;
    let learning = crate::settings::memory_settings(hub)
        .map_err(|_| "Smidvi could not read its settings".to_string())?
        .skill_learning;
    if learning == SkillLearning::Off {
        return Err("skill learning is turned off".into());
    }
    let why: String = why.trim().chars().take(500).collect();
    let all: Vec<SkillProposal> = db(hub.store.all::<SkillProposal>())
        .map_err(|_| "Smidvi could not read its proposals".to_string())?;
    let existing: Vec<Skill> =
        db(hub.store.all::<Skill>()).map_err(|_| "Smidvi could not read its skills".to_string())?;
    let target = existing
        .iter()
        .find(|s| s.name == name)
        .map(|s| s.id.clone());
    if learning == SkillLearning::Auto {
        let now = clock::now();
        let skill = match existing.iter().find(|s| s.name == name) {
            Some(old) => {
                let mut s = old.clone();
                s.description = description;
                s.body = body;
                s.updated = now;
                s
            }
            None => Skill {
                id: String::new(),
                name: name.clone(),
                description,
                body,
                on: true,
                all_agents: true,
                agents: vec![],
                at: now,
                updated: now,
            },
        };
        save(hub, skill).map_err(|f| match f {
            Fault::Other(t) => t,
            other => format!("{other:?}"),
        })?;
        return Ok(format!("Saved skill {name:?} automatically."));
    }
    if let Some(old) = all
        .iter()
        .find(|p| p.agent == agent && p.target == target && p.name == name)
    {
        let updated = SkillProposal {
            id: old.id.clone(),
            agent: agent.into(),
            name: name.clone(),
            description,
            body,
            why,
            target,
            at: clock::now(),
        };
        db(hub.store.put(&updated))
            .map_err(|_| "Smidvi could not keep the proposal".to_string())?;
        hub.live().publish(Event::SkillProposal(updated));
        return Ok(format!(
            "Proposed an update for skill {name:?} for the owner to keep."
        ));
    }
    if all.len() >= PROPOSALS_MOST {
        return Err(format!(
            "there are already {PROPOSALS_MOST} proposals waiting for the owner"
        ));
    }
    let improves = target.is_some();
    let p = SkillProposal {
        id: random(8),
        agent: agent.into(),
        name: name.clone(),
        description,
        body,
        why,
        target,
        at: clock::now(),
    };
    db(hub.store.put(&p)).map_err(|_| "Smidvi could not keep the proposal".to_string())?;
    hub.live().publish(Event::SkillProposal(p));
    if improves {
        Ok(format!(
            "Proposed an update for skill {name:?} for the owner to keep."
        ))
    } else {
        Ok(format!(
            "Proposed skill {name:?}. It only counts after the owner keeps it."
        ))
    }
}

pub fn keep_proposal(hub: &Arc<Hub>, id: &str, accept: bool) -> Result<(), Fault> {
    let p: SkillProposal = db(hub.store.get(id))?.ok_or(Fault::Gone)?;
    if accept {
        let existing: Option<Skill> = p
            .target
            .as_deref()
            .and_then(|id| db(hub.store.get::<Skill>(id)).ok().flatten())
            .or_else(|| {
                db(hub.store.all::<Skill>())
                    .ok()
                    .and_then(|l| l.into_iter().find(|s| s.name == p.name))
            });
        let now = clock::now();
        match existing {
            Some(mut skill) => {
                skill.name = p.name.clone();
                skill.description = p.description.clone();
                skill.body = p.body.clone();
                skill.updated = now;
                save(hub, skill)?;
            }
            None => {
                let skill = Skill {
                    id: String::new(),
                    name: p.name.clone(),
                    description: p.description.clone(),
                    body: p.body.clone(),
                    on: true,
                    all_agents: true,
                    agents: vec![],
                    at: now,
                    updated: now,
                };
                save(hub, skill)?;
            }
        }
    }
    db(hub.store.drop_one::<SkillProposal>(id))?;
    hub.live()
        .publish(Event::SkillProposalGone { id: id.into() });
    Ok(())
}

pub fn library_search(hub: &Hub, query: &str, source: Option<usize>) -> LibraryResult {
    let lib = match library(hub) {
        Ok(l) => l,
        Err(e) => {
            return LibraryResult {
                problem: format!("the skill library is not available: {e}"),
                ..Default::default()
            };
        }
    };
    let words: Vec<String> = query
        .to_lowercase()
        .split(|c: char| c.is_whitespace() || c == '-')
        .filter(|w| !w.is_empty())
        .take(10)
        .map(String::from)
        .collect();
    let mut matching: Vec<(bool, usize, &LibrarySkill)> = Vec::new();
    for (index, skill) in lib.skills.iter().enumerate() {
        if source.is_some_and(|s| s != skill.source) {
            continue;
        }
        let name = skill.name.to_lowercase();
        let all = format!("{name} {}", skill.description.to_lowercase());
        if words.iter().all(|w| all.contains(w)) {
            let in_name = words.iter().all(|w| name.contains(w));
            matching.push((in_name, index, skill));
        }
    }
    let matched = matching.len();
    matching.sort_by_key(|a| (!a.0, a.2.name.to_lowercase()));
    let skills = matching
        .into_iter()
        .take(LIBRARY_PAGE)
        .map(|(_, index, s)| LibrarySkill { index, ..s.clone() })
        .collect();
    LibraryResult {
        sources: lib.sources.clone(),
        skills,
        total: lib.skills.len(),
        matched,
        problem: String::new(),
    }
}

fn safe_folders(text: &str) -> Result<(), String> {
    if text.is_empty() {
        return Ok(());
    }
    if text.starts_with('/') || text.contains('\\') || text.chars().any(char::is_control) {
        return Err("a library path is not safe".into());
    }
    for part in text.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err("a library path is not safe".into());
        }
    }
    Ok(())
}

fn body_without_front_matter(text: &str) -> String {
    let clean = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    if let Some(rest) = clean.strip_prefix("---\n")
        && let Some(end) = rest.find("\n---")
    {
        let after = &rest[end + 4..];
        let after = after.strip_prefix('\n').unwrap_or(after);
        return after.trim().to_string();
    }
    clean.trim().to_string()
}

/// The address of a library skill: always this repository, at the pinned commit.
fn library_url(source: &LibrarySource, folder: &str) -> Result<String, String> {
    let check = |what: &str, value: &str| -> Result<(), String> {
        if value
            .bytes()
            .any(|b| !(b.is_ascii_alphanumeric() || b"-._/".contains(&b)))
            || value
                .split('/')
                .any(|p| p.is_empty() || p == "." || p == "..")
        {
            return Err(format!("the library has an unsafe {what}"));
        }
        Ok(())
    };
    check("repository", &source.repo)?;
    if source.repo.split('/').count() != 2 {
        return Err("the library has an unsafe repository".into());
    }
    check("commit", &source.commit)?;
    check("folder", folder)?;
    // Some repositories keep their skills at the top, so an empty root is fine.
    let root = source.root.trim_end_matches('/');
    if root.is_empty() {
        return Ok(format!(
            "https://raw.githubusercontent.com/{}/{}/{folder}/SKILL.md",
            source.repo, source.commit
        ));
    }
    check("root", root)?;
    Ok(format!(
        "https://raw.githubusercontent.com/{}/{}/{root}/{folder}/SKILL.md",
        source.repo, source.commit
    ))
}

pub fn library_preview(hub: &Hub, index: usize) -> Result<SkillPreview, String> {
    let lib = library(hub)?;
    let entry = lib
        .skills
        .get(index)
        .ok_or_else(|| "that skill is not in the library".to_string())?;
    let source = lib
        .sources
        .get(entry.source)
        .ok_or_else(|| "that library source is missing".to_string())?;
    let folder = if entry.path.trim().is_empty() {
        entry.name.as_str()
    } else {
        entry.path.as_str()
    };
    safe_folders(folder)?;
    let text = if !source.local.trim().is_empty() {
        safe_folders(&source.local)?;
        let path = hub
            .config
            .web
            .join(&source.local)
            .join(folder)
            .join("SKILL.md");
        let meta = std::fs::metadata(&path)
            .map_err(|_| format!("the library file for {:?} is missing", entry.name))?;
        if meta.len() > MAX_FILE as u64 {
            return Err("that library skill is too large".into());
        }
        std::fs::read_to_string(&path)
            .map_err(|e| format!("the library file could not be read: {e}"))?
    } else {
        let url = library_url(source, folder)?;
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(5))
            .timeout_read(Duration::from_secs(10))
            .redirects(0)
            .build();
        let response = agent
            .get(&url)
            .call()
            .map_err(|e| format!("the skill could not be fetched from GitHub: {e}"))?;
        if response.status() != 200 {
            return Err(format!(
                "GitHub answered {} for this skill",
                response.status()
            ));
        }
        let mut raw = Vec::new();
        response
            .into_reader()
            .take(MAX_FILE as u64 + 1)
            .read_to_end(&mut raw)
            .map_err(|e| format!("the skill could not be read: {e}"))?;
        if raw.len() > MAX_FILE {
            return Err("that library skill is too large".into());
        }
        String::from_utf8(raw).map_err(|_| "the library skill is not text".to_string())?
    };
    let body = body_without_front_matter(&text);
    let (name, description, body) = check_fields(&entry.name, &entry.description, &body)?;
    Ok(SkillPreview {
        name,
        description,
        body,
        source: if source.local.is_empty() {
            format!("{} (GitHub)", source.name)
        } else {
            source.name.clone()
        },
        files: 1 + entry.extra,
        library: Some(index),
    })
}

fn unquote(text: &str) -> String {
    let t = text.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        let mut out = String::new();
        let mut chars = t[1..t.len() - 1].chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(x) => out.push(x),
                    None => {}
                }
            } else {
                out.push(c);
            }
        }
        out.trim().to_string()
    } else if t.len() >= 2 && t.starts_with('\'') && t.ends_with('\'') {
        t[1..t.len() - 1].replace("''", "'").trim().to_string()
    } else {
        t.to_string()
    }
}

fn parse_front_matter(text: &str) -> Result<(String, String, String), String> {
    let clean = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let rest = clean.strip_prefix("---\n").ok_or_else(|| {
        "SKILL.md must start with ---, then name and description, then ---".to_string()
    })?;
    let mut lines = rest.lines();
    let mut front = Vec::new();
    let mut closed = false;
    for line in lines.by_ref() {
        if line.trim() == "---" {
            closed = true;
            break;
        }
        front.push(line);
    }
    if !closed {
        return Err("SKILL.md is missing the closing --- after name and description".into());
    }
    let body = lines.collect::<Vec<_>>().join("\n");
    let mut name = String::new();
    let mut description = String::new();
    let mut i = 0;
    while i < front.len() {
        let line = front[i];
        if line.trim().is_empty() || line.starts_with(' ') || line.starts_with('\t') {
            i += 1;
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            i += 1;
            continue;
        };
        let key = key.trim();
        if key != "name" && key != "description" {
            i += 1;
            continue;
        }
        let rest = value.trim();
        let parsed = if matches!(rest, "|" | ">" | "|-" | ">-" | "|+" | ">+") {
            let joined = rest.starts_with('|');
            let mut block = Vec::new();
            i += 1;
            while i < front.len()
                && (front[i].starts_with(' ')
                    || front[i].starts_with('\t')
                    || front[i].trim().is_empty())
            {
                block.push(front[i].trim_start());
                i += 1;
            }
            let sep = if joined { "\n" } else { " " };
            block.join(sep).trim().to_string()
        } else {
            i += 1;
            unquote(rest)
        };
        if key == "name" {
            name = parsed;
        } else {
            description = parsed;
        }
    }
    Ok((name, description, body))
}

pub fn preview_md(bytes: &[u8]) -> Result<SkillPreview, String> {
    if bytes.is_empty() || bytes.len() > MAX_FILE {
        return Err(format!("SKILL.md must be 1 byte to {MAX_FILE} bytes"));
    }
    let text =
        String::from_utf8(bytes.to_vec()).map_err(|_| "SKILL.md is not valid UTF-8".to_string())?;
    let (name, description, body) = parse_front_matter(&text)?;
    let (name, description, body) = check_fields(&name, &description, &body)?;
    Ok(SkillPreview {
        name,
        description,
        body,
        source: "SKILL.md".into(),
        files: 1,
        library: None,
    })
}

fn safe_zip_path(raw: &str) -> Result<String, String> {
    if raw.is_empty()
        || raw.starts_with('/')
        || raw.contains('\\')
        || raw.chars().any(char::is_control)
        || raw.len() > 200
    {
        return Err("the zip has an unsafe path".into());
    }
    let path = raw.trim_end_matches('/');
    if path.is_empty() {
        return Err("the zip has an empty path".into());
    }
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err("the zip has a path outside its folder".into());
        }
    }
    Ok(path.to_string())
}

pub fn preview_zip(bytes: &[u8]) -> Result<SkillPreview, String> {
    if bytes.is_empty() || bytes.len() > MAX_TOTAL {
        return Err(format!("a zip must be 1 byte to {MAX_TOTAL} bytes"));
    }
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|_| "this is not a readable zip file".to_string())?;
    if archive.len() > MAX_ENTRIES {
        return Err(format!("a zip may have at most {MAX_FILES} files"));
    }
    let mut files = 0usize;
    let mut total_declared = 0usize;
    let mut total_actual = 0usize;
    let mut skill: Option<Vec<u8>> = None;
    let mut seen = HashSet::new();
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|_| "a file in the zip could not be read".to_string())?;
        let raw = entry.name().to_string();
        if raw.ends_with('/') {
            let _ = safe_zip_path(&raw)?;
            continue;
        }
        let path = safe_zip_path(&raw)?;
        if !seen.insert(path.clone()) {
            return Err("the zip has the same file twice".into());
        }
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            let kind = mode & 0o170000;
            if kind == 0o120000 {
                return Err("the zip contains a symbolic link".into());
            }
            if kind != 0 && kind != 0o100000 && kind != 0o040000 {
                return Err("the zip contains a special file".into());
            }
        }
        if entry.encrypted() {
            return Err("a password protected zip is not supported".into());
        }
        files += 1;
        if files > MAX_FILES {
            return Err(format!("a zip may have at most {MAX_FILES} files"));
        }
        let declared = entry.size() as usize;
        if declared > MAX_FILE {
            return Err(format!("a file in the zip is larger than {MAX_FILE} bytes"));
        }
        total_declared = total_declared.saturating_add(declared);
        if total_declared > MAX_TOTAL {
            return Err(format!(
                "the zip is larger than {MAX_TOTAL} bytes when unpacked"
            ));
        }
        let mut data = Vec::new();
        entry
            .by_ref()
            .take(MAX_FILE as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|_| "a file in the zip is damaged".to_string())?;
        if data.len() > MAX_FILE {
            return Err(format!("a file in the zip is larger than {MAX_FILE} bytes"));
        }
        total_actual = total_actual.saturating_add(data.len());
        if total_actual > MAX_TOTAL {
            return Err(format!(
                "the zip is larger than {MAX_TOTAL} bytes when unpacked"
            ));
        }
        if !bytes.is_empty() && total_actual > bytes.len().saturating_mul(MAX_ZIP_EXPANSION) {
            return Err("the zip unpacks much larger than it is; refusing it".into());
        }
        let is_skill = path == "SKILL.md" || path.ends_with("/SKILL.md");
        if is_skill {
            if skill.is_some() {
                return Err("the zip has more than one SKILL.md".into());
            }
            skill = Some(data);
        }
    }
    let skill = skill.ok_or_else(|| "the zip has no SKILL.md".to_string())?;
    let mut preview = preview_md(&skill)?;
    preview.files = files as u32;
    preview.source = "zip".into();
    Ok(preview)
}

pub fn preview_import(kind: &str, bytes: &[u8]) -> Result<SkillPreview, String> {
    match kind {
        "md" => preview_md(bytes),
        "zip" => preview_zip(bytes),
        _ => Err("choose an SKILL.md or a zip".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_hub() -> (Arc<Hub>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("smidvi-skills-{}", random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='{}'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n",
            dir.join("data").display(),
            dir.join("web").display()
        );
        let config = crate::config::Config::parse(&text).unwrap();
        let hub = Arc::new(Hub::new(config, crate::store::Store::empty()).unwrap());
        (hub, dir)
    }

    #[test]
    fn a_skill_md_preview_checks_limits_and_reads_front_matter() {
        let good =
            b"---\nname: my-skill\ndescription: >\n  Does a thing\n  well.\n---\n# Body\n\nHello";
        let p = preview_md(good).unwrap();
        assert_eq!(
            (p.name.as_str(), p.description.as_str(), p.body.as_str()),
            ("my-skill", "Does a thing well.", "# Body\n\nHello")
        );
        assert!(preview_md(b"no front matter").is_err());
        assert!(preview_md(b"---\nname: Bad_Name\ndescription: x\n---\nbody").is_err());
        assert!(preview_md(b"---\nname: x\ndescription: x\n---\n").is_err());
        assert!(preview_md(&vec![b'a'; MAX_FILE + 1]).is_err());
    }

    fn make_zip(entries: &[(&str, &[u8], Option<u32>)]) -> Vec<u8> {
        use std::io::Write;
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            for (name, data, mode) in entries {
                let opt = zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated);
                if *mode == Some(0o120777) {
                    w.add_symlink(*name, "target", opt).unwrap();
                } else {
                    w.start_file(*name, opt).unwrap();
                    w.write_all(data).unwrap();
                }
            }
            w.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn a_zip_import_refuses_links_traversal_and_bombs() {
        let md = b"---\nname: zip-skill\ndescription: from a zip\n---\n# Zip\n\nText";
        let ok = make_zip(&[("pack/SKILL.md", md, None), ("pack/other.txt", b"x", None)]);
        let p = preview_zip(&ok).unwrap();
        assert_eq!((p.name.as_str(), p.files), ("zip-skill", 2));
        let bad = make_zip(&[("../SKILL.md", md, None)]);
        assert!(preview_zip(&bad).unwrap_err().contains("outside"));
        let link = make_zip(&[("SKILL.md", md, Some(0o120777))]);
        assert!(preview_zip(&link).unwrap_err().contains("symbolic link"));
        let huge = make_zip(&[
            ("SKILL.md", md, None),
            ("big.bin", &vec![0u8; MAX_FILE + 10], None),
        ]);
        assert!(preview_zip(&huge).is_err());
        let many = (0..MAX_FILES + 1)
            .map(|i| (format!("f{i}"), vec![b'x'; 1]))
            .collect::<Vec<_>>();
        let many_ref = many
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_slice(), None))
            .collect::<Vec<_>>();
        assert!(preview_zip(&make_zip(&many_ref)).is_err());
    }

    #[test]
    fn skills_only_reach_allowed_agents_and_proposals_wait_for_the_owner() {
        let (hub, dir) = temp_hub();
        let mut agent = Agent {
            id: "a".into(),
            name: "Bob".into(),
            brain: "plain".into(),
            ..Default::default()
        };
        crate::store::Store::put(&hub.store, &agent).unwrap();
        agent.id = "b".into();
        agent.name = "Kim".into();
        crate::store::Store::put(&hub.store, &agent).unwrap();
        let saved = save(
            &hub,
            Skill {
                name: "only-bob".into(),
                description: "for Bob".into(),
                body: "secret body".into(),
                on: true,
                all_agents: false,
                agents: vec!["a".into()],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            read_for(&hub, "a", "only-bob")
                .unwrap()
                .contains("secret body")
        );
        assert!(read_for(&hub, "b", "only-bob").is_err());
        assert!(prompt(&hub, "a").unwrap().contains("only-bob: for Bob"));
        assert!(!prompt(&hub, "a").unwrap().contains("secret body"));
        let mut off = saved.clone();
        off.on = false;
        save(&hub, off).unwrap();
        assert!(read_for(&hub, "a", "only-bob").is_err());
        let text = propose(&hub, "b", "new-one", "desc", "body", "why").unwrap();
        assert!(text.contains("owner"));
        assert_eq!(
            hub.store
                .all::<Skill>()
                .unwrap()
                .iter()
                .filter(|s| s.name == "new-one")
                .count(),
            0
        );
        keep_proposal(&hub, &proposals(&hub).unwrap()[0].id, true).unwrap();
        assert!(read_for(&hub, "b", "new-one").is_ok());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn skill_learning_mode_and_limit_apply_to_agents() {
        let (hub, dir) = temp_hub();
        hub.store
            .put(&Agent {
                id: "a".into(),
                name: "A".into(),
                brain: "plain".into(),
                ..Default::default()
            })
            .unwrap();
        let mut settings = crate::settings::memory_settings(&hub).unwrap();
        settings.skill_learning = SkillLearning::Off;
        crate::settings::save_memory_settings(&hub, "d", settings.clone()).unwrap();
        assert!(
            propose(&hub, "a", "x", "desc", "body", "")
                .unwrap_err()
                .contains("off")
        );
        settings.skill_learning = SkillLearning::Auto;
        settings.skills_per_agent = 1;
        crate::settings::save_memory_settings(&hub, "d", settings).unwrap();
        let out = propose(&hub, "a", "auto-one", "desc", "body", "").unwrap();
        assert!(out.contains("automatically"));
        assert!(prompt(&hub, "a").unwrap().contains("auto-one"));
        // The limit of one skill is now full.
        assert!(
            propose(&hub, "a", "auto-two", "desc", "body", "")
                .unwrap_err()
                .contains("limit")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_skill_limit_is_per_agent() {
        let (hub, dir) = temp_hub();
        for id in ["a", "b"] {
            hub.store
                .put(&Agent {
                    id: id.into(),
                    name: id.into(),
                    brain: "plain".into(),
                    ..Default::default()
                })
                .unwrap();
        }
        let mut settings = crate::settings::memory_settings(&hub).unwrap();
        settings.skills_per_agent = 1;
        crate::settings::save_memory_settings(&hub, "d", settings).unwrap();
        let skill = |name: &str, agent: &str| Skill {
            name: name.into(),
            description: "desc".into(),
            body: "body".into(),
            on: true,
            all_agents: false,
            agents: vec![agent.into()],
            ..Default::default()
        };
        save(&hub, skill("for-a", "a")).unwrap();
        save(&hub, skill("for-b", "b")).unwrap();
        assert!(save(&hub, skill("for-a-2", "a")).is_err());
        assert!(save(&hub, skill("for-b-2", "b")).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_bundled_library_can_be_searched_and_read_without_the_old_server() {
        let web = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/static");
        let dir = std::env::temp_dir().join(format!("smidvi-skills-lib-{}", random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='{}'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n",
            dir.join("data").display(),
            web.display()
        );
        let hub = Arc::new(
            Hub::new(
                crate::config::Config::parse(&text).unwrap(),
                crate::store::Store::empty(),
            )
            .unwrap(),
        );
        let all = library_search(&hub, "", None);
        assert_eq!((all.total, all.sources.len()), (2423, 27));
        let found = library_search(&hub, "monid", None);
        assert!(found.matched >= 1);
        let index = library(&hub)
            .unwrap()
            .skills
            .iter()
            .position(|s| s.name == "monid")
            .unwrap();
        let preview = library_preview(&hub, index).unwrap();
        assert_eq!(preview.name, "monid");
        assert!(preview.body.contains("Monid is a unified tool router"));
        // Every skill that lives on GitHub must have a usable address, also without a root.
        let lib = library(&hub).unwrap();
        let humanizer = lib
            .skills
            .iter()
            .position(|s| s.name == "humanizer-copy-anti-ai-writing")
            .unwrap();
        let humanizer_preview = library_preview(&hub, humanizer).unwrap();
        assert!(humanizer_preview.body.contains("Hermes Humanizer 2.5.1"));
        assert!(humanizer_preview.body.contains("Voice Calibration"));
        assert!(humanizer_preview.body.contains("Patterns 30-34"));
        for skill in &lib.skills {
            let source = &lib.sources[skill.source];
            if source.local.is_empty() {
                let folder = if skill.path.is_empty() {
                    &skill.name
                } else {
                    &skill.path
                };
                let url = library_url(source, folder).unwrap();
                assert!(!url[8..].contains("//"), "{url}");
            }
        }
        let mut bad = lib.sources[1].clone();
        bad.repo = "a/../b".into();
        assert!(library_url(&bad, "x").is_err());
        assert!(library_url(&lib.sources[1], "x?y").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
