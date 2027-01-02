//! Member accounts and invitations. Members chat only in their own chats with agents the owner grants.

use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use smidvi_shared::*;

use crate::clock;
use crate::hub::{Hub, db};
use crate::reply::random;

const MEMBER: &str = "member";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MemberRecord {
    pub public: Member,
    pub hash: String,
}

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

fn check_name(name: &str) -> Result<String, Fault> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Fault::Empty);
    }
    if name.chars().count() > 60 {
        return Err(Fault::Most(60));
    }
    if name.chars().any(char::is_control) {
        return Err(Fault::Other("member name has a control character".into()));
    }
    Ok(name.to_string())
}

pub fn valid_role(role: &str) -> bool {
    matches!(role, "member" | "viewer")
}

fn record(hub: &Hub, id: &str) -> Result<Option<MemberRecord>, Fault> {
    let Some(text) = db(hub.store.item_get(MEMBER, id))? else {
        return Ok(None);
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|_| Fault::Other("the member record is damaged".into()))
}

pub fn owner(hub: &Hub) -> Result<Member, Fault> {
    let name = db(hub.store.setting("owner"))?.unwrap_or_else(|| "Owner".into());
    Ok(Member {
        id: "owner".into(),
        name,
        role: "owner".into(),
        owner: true,
        at: 0,
        active: true,
        allowed_agents: Vec::new(),
        full_agents: Vec::new(),
        limits: None,
        updated: 0,
    })
}

pub fn all(hub: &Hub) -> Result<Vec<Member>, Fault> {
    let mut list = vec![owner(hub)?];
    for text in db(hub.store.item_all(MEMBER))? {
        if let Ok(r) = serde_json::from_str::<MemberRecord>(&text) {
            list.push(r.public);
        }
    }
    list.sort_by(|a, b| {
        b.owner
            .cmp(&a.owner)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(list)
}

/// Every active member account, without the owner.
pub fn active_members(hub: &Hub) -> Result<Vec<Member>, Fault> {
    let mut out = Vec::new();
    for text in db(hub.store.item_all(MEMBER))? {
        if let Ok(r) = serde_json::from_str::<MemberRecord>(&text)
            && r.public.active
        {
            out.push(r.public);
        }
    }
    Ok(out)
}

/// One member record by id, also when inactive, for labels and access checks.
pub fn by_id(hub: &Hub, id: &str) -> Result<Option<Member>, Fault> {
    Ok(record(hub, id)?.map(|r| r.public))
}

/// The name shown for messages of the person in a member chat.
pub fn name_for_chat(hub: &Hub, chat: &Chat) -> String {
    chat.people
        .first()
        .and_then(|id| by_id(hub, id).ok().flatten())
        .map(|m| m.name)
        .unwrap_or_else(|| "Member".into())
}

/// The owner ticked full rights for this member and this agent.
pub fn trusted(hub: &Hub, member: &str, agent: &str) -> bool {
    by_id(hub, member)
        .ok()
        .flatten()
        .is_some_and(|m| m.full_agents.iter().any(|a| a == agent))
}

pub const FILES_OFF: &str = "Attachments are disabled for this chat.";

pub fn effective(agent: &Agent, member: Option<&Member>) -> MemberLimits {
    let base = agent.limits.clone().unwrap_or_default();
    let extra = member
        .and_then(|m| m.limits.as_ref()?.get(&agent.id))
        .cloned()
        .unwrap_or_default();
    let offline = base.offline || extra.offline;
    MemberLimits {
        no_files: base.no_files || extra.no_files,
        offline,
        lan: !offline && agent.network && (member.is_none() || extra.lan),
    }
}

pub fn for_chat(hub: &Hub, chat: &Chat, agent: &Agent) -> Result<MemberLimits, Fault> {
    let member = match chat.people.as_slice() {
        [] => None,
        [id] => {
            let m = by_id(hub, id)?.ok_or(Fault::Gone)?;
            if !m.active
                || m.role != "member"
                || !hub.member_can_chat(&m, chat)
                || !m.allowed_agents.contains(&agent.id)
            {
                return Err(Fault::Gone);
            }
            Some(m)
        }
        _ => return Err(Fault::Gone),
    };
    Ok(effective(agent, member.as_ref()))
}

pub fn check_files(hub: &Hub, chat: &Chat) -> Result<(), Fault> {
    for id in &chat.members {
        let agent = db(hub.store.get::<Agent>(id))?.ok_or(Fault::Gone)?;
        if for_chat(hub, chat, &agent)?.no_files {
            return Err(Fault::Other(FILES_OFF.into()));
        }
    }
    Ok(())
}

pub fn is_member_chat(chat: &Chat) -> bool {
    !chat.people.is_empty()
}

/// The member behind a signed-in device. `Ok(None)` means the owner.
pub fn for_device(hub: &Hub, device: &str) -> Result<Option<Member>, Fault> {
    let Some(id) = db(hub.store.device_member(device))? else {
        return Ok(None);
    };
    let r = record(hub, &id)?.ok_or(Fault::Gone)?;
    if !r.public.active {
        return Err(Fault::Gone);
    }
    Ok(Some(r.public))
}

pub fn chat_accessible(member: Option<&Member>, chat: &Chat) -> bool {
    match member {
        None => chat.people.is_empty(),
        Some(m) => {
            chat.people.iter().any(|p| p == &m.id)
                && !chat.members.is_empty()
                && chat.members.iter().all(|a| m.allowed_agents.contains(a))
        }
    }
}

/// Finds an active member record and its password hash by username.
pub fn find_active_hash(hub: &Hub, name: &str) -> Result<Option<(Member, String)>, Fault> {
    let wanted = name.trim().to_lowercase();
    if wanted.is_empty() {
        return Ok(None);
    }
    for text in db(hub.store.item_all(MEMBER))? {
        let Ok(r) = serde_json::from_str::<MemberRecord>(&text) else {
            continue;
        };
        if r.public.active && r.public.name.to_lowercase() == wanted {
            return Ok(Some((r.public, r.hash)));
        }
    }
    Ok(None)
}

fn duplicate_name(hub: &Hub, name: &str, except: Option<&str>) -> Result<bool, Fault> {
    let low = name.to_lowercase();
    if db(hub.store.setting("owner"))?.is_some_and(|o| o.to_lowercase() == low) {
        return Ok(true);
    }
    for text in db(hub.store.item_all(MEMBER))? {
        let Ok(r) = serde_json::from_str::<MemberRecord>(&text) else {
            continue;
        };
        if Some(r.public.id.as_str()) != except && r.public.name.to_lowercase() == low {
            return Ok(true);
        }
    }
    Ok(false)
}

fn direct_chat(hub: &Hub, member: &str, agent: &str) -> Result<Option<Chat>, Fault> {
    for c in db(hub.store.chats())? {
        if c.kind == ChatKind::Direct
            && c.members.len() == 1
            && c.members[0] == agent
            && c.people.len() == 1
            && c.people[0] == member
        {
            return Ok(Some(c));
        }
    }
    Ok(None)
}

fn ensure_chat(hub: &Hub, member: &Member, agent: &str) -> Result<(), Fault> {
    if direct_chat(hub, &member.id, agent)?.is_some() {
        return Ok(());
    }
    let chat = Chat {
        id: random(8),
        kind: ChatKind::Direct,
        members: vec![agent.to_string()],
        people: vec![member.id.clone()],
        at: now(),
        ..Default::default()
    };
    db(hub.store.put(&chat))?;
    hub.chat_cache_put(&chat);
    let mut live = hub.live();
    live.publish(Event::Chat(chat));
    Ok(())
}

pub async fn save(hub: &Arc<Hub>, device: &str, edit: MemberEdit) -> Result<Member, Fault> {
    if !valid_id(&edit.id) || edit.id == "owner" {
        return Err(Fault::Other("the owner cannot be changed here".into()));
    }
    let mut r = record(hub, &edit.id)?.ok_or(Fault::Gone)?;
    let old = r.public.clone();
    let name = check_name(&edit.name)?;
    if duplicate_name(hub, &name, Some(&edit.id))? {
        return Err(Fault::Other("that member name is already in use".into()));
    }
    if !valid_role(&edit.role) {
        return Err(Fault::Other("role is member or viewer".into()));
    }
    let agents = db(hub.store.all::<Agent>())?;
    let mut seen = HashSet::new();
    let mut allowed = Vec::new();
    for id in &edit.allowed_agents {
        let Some(agent) = agents.iter().find(|a| &a.id == id) else {
            return Err(Fault::Gone);
        };
        if crate::settings::agent_access(hub, id)? == RoleAccess::None {
            return Err(Fault::Other("that agent has no access".into()));
        }
        if edit.active {
            hub.member_chat_safe(agent, edit.full_agents.contains(id))?;
        }
        if seen.insert(id.clone()) {
            allowed.push(id.clone());
        }
    }
    // Collect copied AI logins to remove after access changes, so revoked access leaves no credentials.
    let mut cleanup = Vec::new();
    if !edit.active || edit.role != "member" {
        cleanup.extend(old.allowed_agents.iter().cloned());
        cleanup.extend(allowed.iter().cloned());
    } else {
        cleanup.extend(
            old.allowed_agents
                .iter()
                .filter(|a| !allowed.iter().any(|x| x == *a))
                .cloned(),
        );
    }
    cleanup.sort();
    cleanup.dedup();
    let member_chats: Vec<String> = if cleanup.is_empty() {
        Vec::new()
    } else {
        db(hub.store.chats())?
            .into_iter()
            .filter(|c| c.people.iter().any(|p| p == &old.id))
            .map(|c| c.id)
            .collect()
    };
    r.public.name = name;
    r.public.role = edit.role;
    r.public.active = edit.active;
    let mut full_agents = Vec::new();
    for a in edit.full_agents {
        if allowed.contains(&a) && !full_agents.contains(&a) {
            full_agents.push(a);
        }
    }
    r.public.full_agents = full_agents;
    let mut limits = edit
        .limits
        .or_else(|| old.limits.clone())
        .unwrap_or_default();
    limits.retain(|id, _| allowed.contains(id));
    for (id, limit) in &mut limits {
        let agent = agents.iter().find(|a| &a.id == id).ok_or(Fault::Gone)?;
        limit.lan &=
            agent.network && !limit.offline && !agent.limits.as_ref().is_some_and(|l| l.offline);
    }
    r.public.limits = Some(limits);
    r.public.allowed_agents = allowed;
    r.public.updated = now();
    db(hub.store.item_put(
        MEMBER,
        &r.public.id,
        &serde_json::to_string(&r).map_err(|e| Fault::Other(e.to_string()))?,
    ))?;
    let mut pause_error = None;
    for a in &agents {
        if !old.allowed_agents.contains(&a.id) {
            continue;
        }
        let before = effective(a, Some(&old));
        let after = effective(a, Some(&r.public));
        let revoked = cleanup.contains(&a.id);
        if !revoked && before.no_files != after.no_files {
            hub.attachment_change(a, &r.public);
        }
        if before != after
            || revoked
            || old.full_agents.contains(&a.id) != r.public.full_agents.contains(&a.id)
        {
            for chat in db(hub.store.chats())?
                .iter()
                .filter(|c| c.people.contains(&old.id) && c.members.contains(&a.id))
            {
                crate::run::reset_chat(hub, &chat.id);
            }
            if (before.lan != after.lan || before.offline != after.offline || revoked)
                && hub.rights_of(&a.id)? == RightsMode::Shielded
                && let Err(e) =
                    crate::boxes::pause(&hub.config, &hub.member_box_key(&old.id, &a.id)).await
            {
                // Revoking sockets and copied logins must still run if the box service failed.
                pause_error = Some(Fault::Other(e));
            }
        }
    }
    crate::settings::audit(
        hub,
        "member.save",
        &old.name,
        &format!(
            "role {} active {} agents {}",
            old.role,
            old.active,
            old.allowed_agents.len()
        ),
        &format!(
            "role {} active {} agents {}",
            r.public.role,
            r.public.active,
            r.public.allowed_agents.len()
        ),
    )?;
    // Apply revoked or changed access to live sockets and running turns right away.
    hub.refresh_member_access();
    if !r.public.active {
        let gone = db(hub.store.drop_member_devices(&r.public.id))?;
        let mut live = hub.live();
        live.close(|d| gone.iter().any(|x| x == d));
    } else {
        for agent in &r.public.allowed_agents {
            ensure_chat(hub, &r.public, agent)?;
        }
    }
    for chat in &member_chats {
        crate::run::reset_chat(hub, chat);
    }
    for agent in &cleanup {
        crate::accounts::clear_member_access(hub, &old.id, agent).await?;
    }
    let _ = device;
    if let Some(e) = pause_error {
        return Err(e);
    }
    Ok(r.public)
}

/// Changes a member password and signs out every other device of that member.
pub async fn change_password(
    hub: &Arc<Hub>,
    member_id: &str,
    current_device: &str,
    old: String,
    new: String,
) -> Result<(), Fault> {
    let mut r = record(hub, member_id)?.ok_or(Fault::Gone)?;
    if !r.public.active {
        return Err(Fault::Gone);
    }
    if !crate::auth::verify_hash(r.hash.clone(), old).await? {
        return Err(Fault::WrongPassword);
    }
    let new_hash = crate::auth::hash(new).await?;
    r.hash = new_hash;
    r.public.updated = now();
    db(hub.store.item_put(
        MEMBER,
        member_id,
        &serde_json::to_string(&r).map_err(|e| Fault::Other(e.to_string()))?,
    ))?;
    let gone = db(hub
        .store
        .drop_member_devices_except(member_id, current_device))?;
    {
        let mut live = hub.live();
        live.close(|d| gone.iter().any(|x| x == d));
    }
    crate::settings::audit(
        hub,
        "member.password",
        &r.public.name,
        "changed",
        "other sessions revoked",
    )?;
    Ok(())
}

pub async fn delete(hub: &Arc<Hub>, device: &str, id: &str, confirm: bool) -> Result<(), Fault> {
    if !confirm {
        return Err(Fault::Other("confirmation is required".into()));
    }
    if id == "owner" {
        return Err(Fault::Other("the owner cannot be removed".into()));
    }
    let r = record(hub, id)?.ok_or(Fault::Gone)?;
    let chats: Vec<Chat> = db(hub.store.chats())?
        .into_iter()
        .filter(|c| c.people.iter().any(|p| p == id))
        .collect();
    let mut boxes_to_remove: HashSet<String> = r.public.allowed_agents.iter().cloned().collect();
    for c in &chats {
        boxes_to_remove.extend(c.members.iter().cloned());
        crate::run::reset_chat(hub, &c.id);
    }
    let box_keys: Vec<String> = boxes_to_remove
        .into_iter()
        .map(|agent| hub.member_box_key(&r.public.id, &agent))
        .collect();
    for file in db(hub.store.member_files(id))? {
        let _ = crate::files::delete(hub, &file);
    }
    let gone = db(hub.store.drop_member_devices(id))?;
    {
        let mut live = hub.live();
        live.close(|d| gone.iter().any(|x| x == d));
    }
    for c in &chats {
        hub.stop(&c.id, None);
        db(hub.store.drop_chat(&c.id))?;
        hub.live().publish(Event::ChatGone { id: c.id.clone() });
    }
    db(hub.store.item_drop(MEMBER, id))?;
    let workspace = hub.config.data.join("members").join(id);
    match std::fs::remove_dir_all(&workspace) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(Fault::Other(format!("{}: {e}", workspace.display()))),
    }
    crate::settings::audit(
        hub,
        "member.delete",
        &r.public.name,
        &r.public.name,
        "deleted",
    )?;
    crate::accounts::remove_member_boxes(&hub.config, &box_keys).await;
    let _ = device;
    Ok(())
}

pub async fn create_from_invite(
    hub: &Arc<Hub>,
    code: &str,
    name: &str,
    password: String,
) -> Result<Member, Fault> {
    let name = check_name(name)?;
    if duplicate_name(hub, &name, None)? {
        return Err(Fault::Other("that member name is already in use".into()));
    }
    let hash = crate::auth::hash(password).await?;
    if duplicate_name(hub, &name, None)? {
        return Err(Fault::Other("that member name is already in use".into()));
    }
    let invite = crate::settings::redeem_invite(hub, code)?;
    if !valid_role(&invite.role) {
        return Err(Fault::Other("the invite role is not valid".into()));
    }
    let at = now();
    let public = Member {
        id: format!("m_{}", random(8)),
        name,
        role: invite.role,
        owner: false,
        at,
        active: true,
        allowed_agents: Vec::new(),
        full_agents: Vec::new(),
        limits: None,
        updated: at,
    };
    let r = MemberRecord {
        public: public.clone(),
        hash,
    };
    db(hub.store.item_put(
        MEMBER,
        &public.id,
        &serde_json::to_string(&r).map_err(|e| Fault::Other(e.to_string()))?,
    ))?;
    crate::settings::audit(
        hub,
        "member.join",
        &public.name,
        &format!("invite from {}", invite.label),
        &format!("role {} active", public.role),
    )?;
    Ok(public)
}

#[cfg(test)]
mod permission_tests {
    use super::*;
    #[test]
    fn member_grants_never_expand_agent_limits() {
        let mut a = Agent {
            id: "a".into(),
            ..Default::default()
        };
        let mut m = Member::default();
        let other = Member::default();
        let grant = MemberLimits {
            lan: true,
            ..Default::default()
        };
        m.limits = Some([(a.id.clone(), grant)].into());
        assert!(!effective(&a, Some(&m)).lan);
        a.network = true;
        assert!(effective(&a, Some(&m)).lan);
        assert!(!effective(&a, Some(&other)).lan);
        a.limits = Some(AgentLimits {
            offline: true,
            no_files: true,
        });
        let denied = effective(&a, Some(&m));
        assert!(denied.offline && denied.no_files && !denied.lan);
    }

    #[test]
    fn limits_apply_to_one_pair_and_old_data_still_works() {
        let a: Agent = serde_json::from_str(r#"{"id":"a"}"#).unwrap();
        let b = Agent {
            id: "b".into(),
            ..Default::default()
        };
        let m: Member =
            serde_json::from_str(r#"{"limits":{"a":{"offline":true,"no_files":true}}}"#).unwrap();
        assert_eq!(effective(&a, None), MemberLimits::default());
        assert_eq!(effective(&b, Some(&m)), MemberLimits::default());
        let access = effective(&a, Some(&m));
        assert!(access.no_files && access.offline);
        assert_eq!(
            effective(&a, Some(&Member::default())),
            MemberLimits::default()
        );
    }
}
