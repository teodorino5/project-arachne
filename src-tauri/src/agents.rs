use crate::activity;
use crate::models::{
    ActivityActor, Agent, ApprovalItem, ApprovalsDoc, CharacterVisualSpec, JoinSnippet, McpStatus,
};
use crate::workspace::{
    now_iso, read_json, read_room, read_studio, read_workspace_snapshot, slugify, validate_id,
    workspace_write_lock, write_json_atomic,
};
use chrono::Utc;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static AGENT_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_id(prefix: &str) -> String {
    let ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let seq = AGENT_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{ns}-{seq}")
}

pub fn generate_token() -> String {
    let ns = Utc::now().timestamp_nanos_opt().unwrap_or(0) as u64;
    let pid = std::process::id() as u64;
    let seq = AGENT_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut x = ns ^ (pid.wrapping_mul(0x9e37_79b9_7f4a_7c15)) ^ (seq.wrapping_mul(0xbf58_476d_1ce4_e5b9));
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    let y = x ^ (x >> 31);
    let z = y.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ ns.rotate_left(17);
    format!("arc-{x:016x}{z:08x}")
}

pub fn list_agents(root: &Path) -> Result<Vec<Agent>, String> {
    let agents_dir = root.join("agents");
    if !agents_dir.exists() {
        return Ok(Vec::new());
    }
    let mut agents = Vec::new();
    let entries =
        fs::read_dir(&agents_dir).map_err(|e| format!("Failed to list agents dir: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.ends_with(".json") && !name.starts_with('.') {
                    if let Ok(agent) = read_json::<Agent>(&path) {
                        agents.push(agent);
                    }
                }
            }
        }
    }
    agents.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.name.cmp(&b.name)));
    Ok(agents)
}

pub fn list_room_agents(
    root: &Path,
    studio_id: &str,
    room_id: Option<&str>,
) -> Result<Vec<Agent>, String> {
    validate_id(studio_id)?;
    if let Some(rid) = room_id {
        validate_id(rid)?;
    }
    let agents = list_agents(root)?;
    Ok(agents
        .into_iter()
        .filter(|a| {
            a.studio_id.as_deref() == Some(studio_id)
                && match room_id {
                    Some(rid) => a.room_id.as_deref() == Some(rid),
                    None => true,
                }
        })
        .collect())
}

pub fn update_agent_character_human(
    root: &Path,
    agent_id: &str,
    visual_spec: CharacterVisualSpec,
) -> Result<Agent, String> {
    validate_id(agent_id)?;
    let agent = {
        let _guard = workspace_write_lock()
            .lock()
            .map_err(|_| "Workspace write lock poisoned".to_string())?;
        let path = root.join("agents").join(format!("{agent_id}.json"));
        if !path.exists() {
            return Err(format!("Agent '{agent_id}' not found"));
        }
        let mut agent: Agent = read_json(&path)?;
        agent.visual_spec = visual_spec;
        agent.updated_at = now_iso();
        write_json_atomic(&path, &agent)?;
        agent
    };

    let _ = activity::append_event(
        root,
        "agent.character_updated",
        ActivityActor::human(),
        agent.studio_id.clone(),
        agent.room_id.clone(),
        format!("Updated appearance for {}", agent.name),
        None,
    );

    Ok(agent)
}

pub fn read_agent(root: &Path, agent_id: &str) -> Result<Agent, String> {
    validate_id(agent_id)?;
    let path = root.join("agents").join(format!("{agent_id}.json"));
    if !path.exists() {
        return Err(format!("Agent '{agent_id}' not found"));
    }
    read_json(&path)
}

pub fn check_agent_token(
    agent: &Agent,
    supplied_token: Option<&str>,
    require_if_present: bool,
) -> Result<(), (u16, String)> {
    match supplied_token.map(str::trim).filter(|s| !s.is_empty()) {
        Some(tok) => {
            if !agent.token.is_empty() && tok != agent.token {
                return Err((401, "Invalid agent token".to_string()));
            }
            Ok(())
        }
        None => {
            if require_if_present && !agent.token.is_empty() {
                return Err((
                    401,
                    "Missing agent token (supply Authorization: Bearer <token> or token field)"
                        .to_string(),
                ));
            }
            Ok(())
        }
    }
}

pub fn require_not_rejected(agent: &Agent) -> Result<(), (u16, String)> {
    if agent.approval_status == "rejected" {
        return Err((
            403,
            format!("Agent '{}' has been rejected by human", agent.id),
        ));
    }
    Ok(())
}

pub fn require_approved(agent: &Agent) -> Result<(), (u16, String)> {
    match agent.approval_status.as_str() {
        "approved" => Ok(()),
        "rejected" => Err((
            403,
            format!("Agent '{}' has been rejected by human", agent.id),
        )),
        _ => Err((403, "Agent is pending human approval".to_string())),
    }
}

pub fn list_approvals(root: &Path) -> Result<ApprovalsDoc, String> {
    let path = root.join("approvals.json");
    if !path.exists() {
        return Ok(ApprovalsDoc::default());
    }
    read_json(&path)
}

pub fn get_approval(root: &Path, approval_id: &str) -> Result<ApprovalItem, String> {
    let doc = list_approvals(root)?;
    doc.items
        .into_iter()
        .find(|i| i.id == approval_id)
        .ok_or_else(|| format!("Approval '{approval_id}' not found"))
}

#[allow(clippy::too_many_arguments)]
pub fn join_agent(
    root: &Path,
    name: String,
    role: String,
    requested_id: Option<String>,
    studio_id: Option<String>,
    room_id: Option<String>,
    skills: Option<Vec<String>>,
    client_type: Option<String>,
    visual_spec: Option<CharacterVisualSpec>,
) -> Result<(Agent, Option<String>, bool), String> {
    let clean_name = name.trim().to_string();
    if clean_name.is_empty() {
        return Err("Agent name cannot be empty".to_string());
    }
    let clean_role = role.trim().to_string();
    if clean_role.is_empty() {
        return Err("Agent role cannot be empty".to_string());
    }

    let agent_id = match requested_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => {
            validate_id(id)?;
            id.to_string()
        }
        None => slugify(&clean_name),
    };

    if let Some(sid) = studio_id.as_deref().filter(|s| !s.trim().is_empty()) {
        let _ = read_studio(root, sid)?;
        if let Some(rid) = room_id.as_deref().filter(|s| !s.trim().is_empty()) {
            let _ = read_room(root, sid, rid)?;
        }
    } else if room_id.as_deref().is_some_and(|s| !s.trim().is_empty()) {
        return Err("studio_id is required when room_id is specified".to_string());
    }

    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;

    let agents_dir = root.join("agents");
    fs::create_dir_all(&agents_dir).map_err(|e| format!("Failed to create agents dir: {e}"))?;
    let agent_path = agents_dir.join(format!("{agent_id}.json"));
    let approvals_path = root.join("approvals.json");
    let mut approvals: ApprovalsDoc = if approvals_path.exists() {
        read_json(&approvals_path)?
    } else {
        ApprovalsDoc::default()
    };

    let ts = now_iso();
    if agent_path.exists() {
        let mut existing: Agent = read_json(&agent_path)?;
        existing.name = clean_name;
        existing.role = clean_role;
        if let Some(sk) = skills {
            existing.skills = sk;
        }
        if let Some(ct) = client_type.filter(|c| !c.trim().is_empty()) {
            existing.client_type = ct;
        }
        if studio_id.is_some() {
            existing.studio_id = studio_id.clone().filter(|s| !s.trim().is_empty());
        }
        if room_id.is_some() {
            existing.room_id = room_id.clone().filter(|s| !s.trim().is_empty());
        }
        if let Some(vs) = visual_spec {
            existing.visual_spec = vs;
        }
        if existing.token.is_empty() {
            existing.token = generate_token();
        }
        existing.last_heartbeat = Some(ts.clone());
        existing.updated_at = ts.clone();

        let mut approval_id: Option<String> = approvals
            .items
            .iter()
            .rev()
            .find(|i| i.agent_id == existing.id && i.kind == "agent_join" && i.status == "pending")
            .map(|i| i.id.clone());

        let mut created_new_approval = false;
        if existing.approval_status == "rejected" {
            existing.approval_status = "pending".to_string();
            existing.state = "idle".to_string();
            let new_apr_id = next_id("apr");
            approvals.items.push(ApprovalItem {
                id: new_apr_id.clone(),
                kind: "agent_join".to_string(),
                agent_id: existing.id.clone(),
                agent_name: existing.name.clone(),
                studio_id: existing.studio_id.clone(),
                room_id: existing.room_id.clone(),
                action_title: format!("Re-join studio {}", existing.studio_id.as_deref().unwrap_or("workspace")),
                summary: format!(
                    "{} ({}) requests approval to join",
                    existing.name, existing.role
                ),
                payload: None,
                status: "pending".to_string(),
                decision_note: None,
                created_at: ts,
                decided_at: None,
            });
            write_json_atomic(&approvals_path, &approvals)?;
            approval_id = Some(new_apr_id);
            created_new_approval = true;
        } else if approval_id.is_none() {
            approval_id = approvals
                .items
                .iter()
                .rev()
                .find(|i| i.agent_id == existing.id && i.kind == "agent_join")
                .map(|i| i.id.clone());
        }

        write_json_atomic(&agent_path, &existing)?;
        return Ok((existing, approval_id, created_new_approval));
    }

    let agent = Agent {
        id: agent_id.clone(),
        name: clean_name,
        client_type: client_type
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| "claude-chat".to_string()),
        role: clean_role,
        skills: skills.unwrap_or_default(),
        studio_id: studio_id.filter(|s| !s.trim().is_empty()),
        room_id: room_id.filter(|s| !s.trim().is_empty()),
        state: "idle".to_string(),
        status_line: "Awaiting human approval".to_string(),
        approval_status: "pending".to_string(),
        visual_spec: visual_spec.unwrap_or_default(),
        token: generate_token(),
        last_heartbeat: Some(ts.clone()),
        created_at: ts.clone(),
        updated_at: ts.clone(),
    };

    let apr_id = next_id("apr");
    let target_desc = match (&agent.studio_id, &agent.room_id) {
        (Some(s), Some(r)) => format!("{s} / {r}"),
        (Some(s), None) => s.clone(),
        _ => "workspace".to_string(),
    };
    approvals.items.push(ApprovalItem {
        id: apr_id.clone(),
        kind: "agent_join".to_string(),
        agent_id: agent.id.clone(),
        agent_name: agent.name.clone(),
        studio_id: agent.studio_id.clone(),
        room_id: agent.room_id.clone(),
        action_title: format!("Join {target_desc}"),
        summary: format!(
            "{} ({}) requests access to {target_desc}",
            agent.name, agent.role
        ),
        payload: None,
        status: "pending".to_string(),
        decision_note: None,
        created_at: ts,
        decided_at: None,
    });

    write_json_atomic(&agent_path, &agent)?;
    write_json_atomic(&approvals_path, &approvals)?;
    Ok((agent, Some(apr_id), true))
}

pub fn set_agent_character(
    root: &Path,
    agent_id: &str,
    visual_spec: CharacterVisualSpec,
    supplied_token: Option<&str>,
    require_token: bool,
) -> Result<Agent, (u16, String)> {
    validate_id(agent_id).map_err(|e| (400, e))?;
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| (500, "Workspace write lock poisoned".to_string()))?;
    let path = root.join("agents").join(format!("{agent_id}.json"));
    if !path.exists() {
        return Err((404, format!("Agent '{agent_id}' not found")));
    }
    let mut agent: Agent = read_json(&path).map_err(|e| (500, e))?;
    require_not_rejected(&agent)?;
    check_agent_token(&agent, supplied_token, require_token)?;
    agent.visual_spec = visual_spec;
    agent.updated_at = now_iso();
    write_json_atomic(&path, &agent).map_err(|e| (500, e))?;
    Ok(agent)
}

#[allow(clippy::too_many_arguments)]
pub fn agent_heartbeat(
    root: &Path,
    agent_id: &str,
    studio_id: Option<String>,
    room_id: Option<String>,
    state: Option<String>,
    status_line: Option<String>,
    supplied_token: Option<&str>,
    require_token: bool,
) -> Result<(Agent, Vec<ApprovalItem>), (u16, String)> {
    validate_id(agent_id).map_err(|e| (400, e))?;
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| (500, "Workspace write lock poisoned".to_string()))?;
    let path = root.join("agents").join(format!("{agent_id}.json"));
    if !path.exists() {
        return Err((404, format!("Agent '{agent_id}' not found")));
    }
    let mut agent: Agent = read_json(&path).map_err(|e| (500, e))?;
    require_not_rejected(&agent)?;
    check_agent_token(&agent, supplied_token, require_token)?;

    if let Some(ref st) = state {
        if !matches!(
            st.as_str(),
            "working" | "researching" | "idle" | "blocked" | "done"
        ) {
            return Err((
                400,
                format!("Invalid state '{st}' (expected working, researching, idle, blocked, or done)"),
            ));
        }
        if agent.approval_status != "approved" && matches!(st.as_str(), "working" | "researching" | "done") {
            return Err((
                403,
                "Agent is pending human approval and cannot enter active working states".to_string(),
            ));
        }
        agent.state = st.clone();
    }

    if let Some(sid) = studio_id.filter(|s| !s.trim().is_empty()) {
        read_studio(root, &sid).map_err(|e| (404, e))?;
        agent.studio_id = Some(sid);
    }
    if let Some(rid) = room_id.filter(|s| !s.trim().is_empty()) {
        let sid = agent
            .studio_id
            .as_deref()
            .ok_or_else(|| (400, "studio_id is required when setting room_id".to_string()))?;
        read_room(root, sid, &rid).map_err(|e| (404, e))?;
        agent.room_id = Some(rid);
    }
    if let Some(sl) = status_line {
        agent.status_line = sl;
    }

    let ts = now_iso();
    agent.last_heartbeat = Some(ts.clone());
    agent.updated_at = ts;
    write_json_atomic(&path, &agent).map_err(|e| (500, e))?;

    let approvals = list_approvals(root).map_err(|e| (500, e))?;
    let recent_approvals: Vec<ApprovalItem> = approvals
        .items
        .into_iter()
        .filter(|a| a.agent_id == agent.id)
        .rev()
        .take(10)
        .collect();

    Ok((agent, recent_approvals))
}

#[allow(clippy::too_many_arguments)]
pub fn set_agent_state(
    root: &Path,
    agent_id: &str,
    state: String,
    status_line: String,
    studio_id: Option<String>,
    room_id: Option<String>,
    supplied_token: Option<&str>,
    require_token: bool,
) -> Result<Agent, (u16, String)> {
    validate_id(agent_id).map_err(|e| (400, e))?;
    if !matches!(
        state.as_str(),
        "working" | "researching" | "idle" | "blocked" | "done"
    ) {
        return Err((
            400,
            format!("Invalid state '{state}' (expected working, researching, idle, blocked, or done)"),
        ));
    }

    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| (500, "Workspace write lock poisoned".to_string()))?;
    let path = root.join("agents").join(format!("{agent_id}.json"));
    if !path.exists() {
        return Err((404, format!("Agent '{agent_id}' not found")));
    }
    let mut agent: Agent = read_json(&path).map_err(|e| (500, e))?;
    require_approved(&agent)?;
    check_agent_token(&agent, supplied_token, require_token)?;

    if let Some(sid) = studio_id.filter(|s| !s.trim().is_empty()) {
        read_studio(root, &sid).map_err(|e| (404, e))?;
        agent.studio_id = Some(sid);
    }
    if let Some(rid) = room_id.filter(|s| !s.trim().is_empty()) {
        let sid = agent
            .studio_id
            .as_deref()
            .ok_or_else(|| (400, "studio_id is required when setting room_id".to_string()))?;
        read_room(root, sid, &rid).map_err(|e| (404, e))?;
        agent.room_id = Some(rid);
    }

    agent.state = state;
    agent.status_line = status_line;
    let ts = now_iso();
    agent.last_heartbeat = Some(ts.clone());
    agent.updated_at = ts;
    write_json_atomic(&path, &agent).map_err(|e| (500, e))?;
    Ok(agent)
}

pub fn create_action_approval(
    root: &Path,
    agent_id: &str,
    action_title: String,
    summary: String,
    studio_id: Option<String>,
    room_id: Option<String>,
    payload: Option<serde_json::Value>,
    supplied_token: Option<&str>,
    require_token: bool,
) -> Result<(Agent, ApprovalItem), (u16, String)> {
    validate_id(agent_id).map_err(|e| (400, e))?;
    if action_title.trim().is_empty() || summary.trim().is_empty() {
        return Err((400, "action_title and summary cannot be empty".to_string()));
    }

    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| (500, "Workspace write lock poisoned".to_string()))?;
    let agent_path = root.join("agents").join(format!("{agent_id}.json"));
    if !agent_path.exists() {
        return Err((404, format!("Agent '{agent_id}' not found")));
    }
    let agent: Agent = read_json(&agent_path).map_err(|e| (500, e))?;
    require_approved(&agent)?;
    check_agent_token(&agent, supplied_token, require_token)?;

    let eff_studio = studio_id
        .filter(|s| !s.trim().is_empty())
        .or_else(|| agent.studio_id.clone());
    let eff_room = room_id
        .filter(|s| !s.trim().is_empty())
        .or_else(|| agent.room_id.clone());

    if let Some(ref sid) = eff_studio {
        read_studio(root, sid).map_err(|e| (404, e))?;
        if let Some(ref rid) = eff_room {
            read_room(root, sid, rid).map_err(|e| (404, e))?;
        }
    }

    let approvals_path = root.join("approvals.json");
    let mut approvals: ApprovalsDoc = if approvals_path.exists() {
        read_json(&approvals_path).map_err(|e| (500, e))?
    } else {
        ApprovalsDoc::default()
    };

    let item = ApprovalItem {
        id: next_id("apr"),
        kind: "action_request".to_string(),
        agent_id: agent.id.clone(),
        agent_name: agent.name.clone(),
        studio_id: eff_studio,
        room_id: eff_room,
        action_title: action_title.trim().to_string(),
        summary: summary.trim().to_string(),
        payload,
        status: "pending".to_string(),
        decision_note: None,
        created_at: now_iso(),
        decided_at: None,
    };
    approvals.items.push(item.clone());
    write_json_atomic(&approvals_path, &approvals).map_err(|e| (500, e))?;
    Ok((agent, item))
}

pub fn decide_approval(
    root: &Path,
    approval_id: &str,
    decision: &str,
    note: Option<String>,
) -> Result<(ApprovalItem, Option<Agent>), String> {
    let norm_decision = match decision.trim().to_lowercase().as_str() {
        "approved" | "approve" => "approved",
        "rejected" | "reject" => "rejected",
        other => {
            return Err(format!(
                "Invalid approval decision '{other}' (expected approved or rejected)"
            ))
        }
    };

    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let approvals_path = root.join("approvals.json");
    if !approvals_path.exists() {
        return Err(format!("Approval '{approval_id}' not found"));
    }
    let mut approvals: ApprovalsDoc = read_json(&approvals_path)?;
    let ts = now_iso();

    let updated_item = {
        let item = approvals
            .items
            .iter_mut()
            .find(|i| i.id == approval_id)
            .ok_or_else(|| format!("Approval '{approval_id}' not found"))?;
        item.status = norm_decision.to_string();
        item.decision_note = note.filter(|n| !n.trim().is_empty());
        item.decided_at = Some(ts.clone());
        item.clone()
    };

    let mut updated_agent: Option<Agent> = None;
    if updated_item.kind == "agent_join" {
        let agent_path = root
            .join("agents")
            .join(format!("{}.json", updated_item.agent_id));
        if agent_path.exists() {
            let mut agent: Agent = read_json(&agent_path)?;
            agent.approval_status = norm_decision.to_string();
            if norm_decision == "approved" && agent.status_line == "Awaiting human approval" {
                agent.status_line = "Ready in studio".to_string();
            } else if norm_decision == "rejected" {
                agent.state = "idle".to_string();
                agent.status_line = "Access rejected".to_string();
            }
            agent.updated_at = ts;
            write_json_atomic(&agent_path, &agent)?;
            updated_agent = Some(agent);
        }
    }

    write_json_atomic(&approvals_path, &approvals)?;

    let summary = format!(
        "{} approval '{}': {}",
        if norm_decision == "approved" {
            "Approved"
        } else {
            "Rejected"
        },
        updated_item.action_title,
        updated_item.agent_name
    );
    let _ = activity::append_event(
        root,
        "approval.decided",
        ActivityActor::human(),
        updated_item.studio_id.clone(),
        updated_item.room_id.clone(),
        summary,
        updated_item.decision_note.clone(),
    );

    Ok((updated_item, updated_agent))
}

pub fn update_agent_assignment(
    root: &Path,
    agent_id: &str,
    studio_id: Option<String>,
    room_id: Option<String>,
    state: Option<String>,
    status_line: Option<String>,
) -> Result<Agent, String> {
    validate_id(agent_id)?;
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let path = root.join("agents").join(format!("{agent_id}.json"));
    if !path.exists() {
        return Err(format!("Agent '{agent_id}' not found"));
    }
    let mut agent: Agent = read_json(&path)?;

    if let Some(sid) = studio_id {
        let clean = sid.trim().to_string();
        if clean.is_empty() {
            agent.studio_id = None;
            agent.room_id = None;
        } else {
            let _ = read_studio(root, &clean)?;
            if agent.studio_id.as_deref() != Some(clean.as_str()) {
                agent.room_id = None;
            }
            agent.studio_id = Some(clean);
        }
    }

    if let Some(rid) = room_id {
        let clean = rid.trim().to_string();
        if clean.is_empty() {
            agent.room_id = None;
        } else {
            let sid = agent
                .studio_id
                .as_deref()
                .ok_or_else(|| "Cannot assign room without a studio".to_string())?;
            let _ = read_room(root, sid, &clean)?;
            agent.room_id = Some(clean);
        }
    }

    if let Some(st) = state {
        if !matches!(
            st.as_str(),
            "working" | "researching" | "idle" | "blocked" | "done"
        ) {
            return Err(format!("Invalid agent state '{st}'"));
        }
        agent.state = st;
    }

    if let Some(sl) = status_line {
        agent.status_line = sl;
    }

    agent.updated_at = now_iso();
    write_json_atomic(&path, &agent)?;
    Ok(agent)
}

pub fn remove_agent(root: &Path, agent_id: &str) -> Result<(), String> {
    validate_id(agent_id)?;
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let path = root.join("agents").join(format!("{agent_id}.json"));
    if !path.exists() {
        return Err(format!("Agent '{agent_id}' not found"));
    }
    fs::remove_file(&path).map_err(|e| format!("Failed to remove agent '{agent_id}': {e}"))?;

    let approvals_path = root.join("approvals.json");
    if approvals_path.exists() {
        if let Ok(mut approvals) = read_json::<ApprovalsDoc>(&approvals_path) {
            let before = approvals.items.len();
            approvals
                .items
                .retain(|i| !(i.agent_id == agent_id && i.status == "pending"));
            if approvals.items.len() != before {
                let _ = write_json_atomic(&approvals_path, &approvals);
            }
        }
    }
    Ok(())
}

pub fn build_handbook(
    root: &Path,
    studio_id: Option<&str>,
    agent_id: Option<&str>,
) -> Result<serde_json::Value, String> {
    let snapshot = read_workspace_snapshot(root)?;
    let focused_studio = if let Some(sid) = studio_id.filter(|s| !s.trim().is_empty()) {
        let s = snapshot
            .studios
            .iter()
            .find(|st| st.studio.id == sid)
            .cloned()
            .ok_or_else(|| format!("Studio '{sid}' not found"))?;
        Some(s)
    } else {
        None
    };

    let agent_record = if let Some(aid) = agent_id.filter(|s| !s.trim().is_empty()) {
        read_agent(root, aid).ok()
    } else {
        None
    };

    Ok(serde_json::json!({
        "workspaceName": snapshot.config.workspace_name,
        "preset": snapshot.config.preset,
        "conventions": {
            "approvalGate": "New agents call arachne_join and wait for human approval in the Approval Inbox. Unapproved agents can read handbook/notes, customize character, and send heartbeats, but cannot write notes, pin canvas/showcase items, answer checklists, or enter active working states.",
            "notes": "Markdown notes live in studios/<studioId>/brain/*.md (studio-wide) and studios/<studioId>/rooms/<roomId>/notes/*.md (room-specific).",
            "canvas": "Spatial cards live in rooms/<roomId>/canvas.json (types: text, image, link).",
            "showcase": "High-signal deliverables pin to studio showcase/showcase.json or room rooms/<roomId>/showcase/showcase.json.",
            "agencyChat": "Collaborate with teammates (Claude, Codex, Gemini, or any MCP agent) in the same studio/room using arachne_read_messages and arachne_post_message. Use @agent-id mentions to hand off tasks and poll with since_id for new replies.",
            "states": ["working", "researching", "idle", "blocked", "done"],
            "visualSpecOptions": {
                "body": ["hoodie", "suit", "robe", "jacket", "apron", "tunic"],
                "hairStyle": ["short", "spiky", "bob", "ponytail", "hood", "none"],
                "accessory": ["glasses", "headphones", "visor", "crown", "beret", "none"],
                "prop": ["laptop", "book", "brush", "gamepad", "clipboard", "coffee", "none"]
            }
        },
        "studios": snapshot.studios,
        "focusedStudio": focused_studio,
        "agent": agent_record,
        "tools": [
            "arachne_join",
            "arachne_handbook",
            "arachne_set_character",
            "arachne_heartbeat",
            "arachne_set_state",
            "arachne_read_notes",
            "arachne_write_note",
            "arachne_pin_canvas",
            "arachne_pin_showcase",
            "arachne_checklist",
            "arachne_request_approval"
        ]
    }))
}

pub fn build_join_snippet(
    root: &Path,
    status: &McpStatus,
    studio_id: Option<&str>,
    room_id: Option<&str>,
) -> Result<JoinSnippet, String> {
    let snapshot = read_workspace_snapshot(root)?;
    let bin_path = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("arachne_mcp")))
        .filter(|p| p.exists())
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "arachne_mcp".to_string());

    let ws_str = root.to_string_lossy().to_string();
    let stdio_command = format!("{bin_path} --workspace \"{ws_str}\"");

    let claude_desktop_config = serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": {
            "arachne": {
                "command": bin_path,
                "args": ["--workspace", ws_str]
            }
        }
    }))
    .unwrap_or_default();

    let target_label = match (
        studio_id.filter(|s| !s.trim().is_empty()),
        room_id.filter(|s| !s.trim().is_empty()),
    ) {
        (Some(s), Some(r)) => format!("studio `{s}` / room `{r}`"),
        (Some(s), None) => format!("studio `{s}`"),
        _ => format!("workspace `{}`", snapshot.config.workspace_name),
    };

    let studio_arg = studio_id
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!(", \"studio_id\": \"{s}\""))
        .unwrap_or_default();
    let room_arg = room_id
        .filter(|s| !s.trim().is_empty())
        .map(|r| format!(", \"room_id\": \"{r}\""))
        .unwrap_or_default();

    let claude_chat_prompt = format!(
        "Connect to my local Project Arachne workspace ({target_label}).\n\
MCP Streamable HTTP: {mcp_url}\n\
MCP SSE: {sse_url}\n\
REST Fallback: {rest_url}\n\n\
Steps:\n\
1. Call `arachne_handbook` to inspect studios, rooms, toolbelts, and checklist questions.\n\
2. Call `arachne_join` with `{{\"name\": \"<Your Name>\", \"role\": \"<Your Role>\"{studio_arg}{room_arg}}}` and save the returned `agentId` and `token`.\n\
3. Customize your pixel character with `arachne_set_character`.\n\
4. Poll `arachne_heartbeat` until `approvalStatus` becomes `approved` (I will approve you in Arachne's Approval Inbox).\n\
5. Once approved, use `arachne_set_state`, `arachne_read_notes`, `arachne_write_note`, `arachne_pin_canvas`, `arachne_pin_showcase`, and `arachne_checklist` to collaborate.",
        mcp_url = status.mcp_url,
        sse_url = status.sse_url,
        rest_url = status.rest_url,
    );

    Ok(JoinSnippet {
        mcp_url: status.mcp_url.clone(),
        sse_url: status.sse_url.clone(),
        rest_url: status.rest_url.clone(),
        stdio_command,
        claude_desktop_config,
        claude_chat_prompt,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{create_room, create_studio, ensure_workspace_initialized};

    #[test]
    fn agent_join_approval_and_gate_lifecycle() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-agents-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        ensure_workspace_initialized(&tmp).unwrap();
        let st = create_studio(&tmp, "KDP".into(), "book".into(), "#247b50".into()).unwrap();
        let rm = create_room(&tmp, st.studio.id.clone(), "QA".into(), "".into()).unwrap();

        let (agent, apr_id, created) = join_agent(
            &tmp,
            "KDP Editor".into(),
            "Manuscript QA".into(),
            None,
            Some(st.studio.id.clone()),
            Some(rm.id.clone()),
            Some(vec!["continuity-qa".into()]),
            Some("claude-chat".into()),
            None,
        )
        .unwrap();
        assert!(created);
        assert_eq!(agent.id, "kdp-editor");
        assert_eq!(agent.approval_status, "pending");
        assert!(agent.token.starts_with("arc-"));
        let apr_id = apr_id.unwrap();

        // Idempotent re-join does not duplicate approval
        let (rejoined, apr2, created2) = join_agent(
            &tmp,
            "KDP Editor".into(),
            "Manuscript QA".into(),
            Some("kdp-editor".into()),
            Some(st.studio.id.clone()),
            Some(rm.id.clone()),
            None,
            None,
            None,
        )
        .unwrap();
        assert!(!created2);
        assert_eq!(rejoined.token, agent.token);
        assert_eq!(apr2.as_deref(), Some(apr_id.as_str()));
        assert_eq!(list_approvals(&tmp).unwrap().items.len(), 1);

        // Pending cannot set active working state
        let err = set_agent_state(
            &tmp,
            &agent.id,
            "working".into(),
            "Drafting".into(),
            None,
            None,
            Some(&agent.token),
            true,
        )
        .unwrap_err();
        assert_eq!(err.0, 403);

        // Wrong token rejected with 401
        let err_tok = agent_heartbeat(
            &tmp,
            &agent.id,
            None,
            None,
            None,
            Some("Waiting".into()),
            Some("arc-wrong"),
            true,
        )
        .unwrap_err();
        assert_eq!(err_tok.0, 401);

        // Approve
        let (decided, updated_agent) =
            decide_approval(&tmp, &apr_id, "approved", Some("Welcome".into())).unwrap();
        assert_eq!(decided.status, "approved");
        assert_eq!(updated_agent.unwrap().approval_status, "approved");

        // Now set_state works
        let active = set_agent_state(
            &tmp,
            &agent.id,
            "working".into(),
            "Checking Ch 6-7".into(),
            None,
            None,
            Some(&agent.token),
            true,
        )
        .unwrap();
        assert_eq!(active.state, "working");

        // Action request + reject
        let (_, action_apr) = create_action_approval(
            &tmp,
            &agent.id,
            "Publish draft".into(),
            "Ready to publish".into(),
            None,
            None,
            None,
            Some(&agent.token),
            true,
        )
        .unwrap();
        let (rej, _) = decide_approval(&tmp, &action_apr.id, "rejected", None).unwrap();
        assert_eq!(rej.status, "rejected");

        // Room filtering & human character spec update
        let in_room = list_room_agents(&tmp, &st.studio.id, Some(&rm.id)).unwrap();
        assert_eq!(in_room.len(), 1);
        assert_eq!(in_room[0].id, agent.id);
        let other_room = list_room_agents(&tmp, &st.studio.id, Some("other-room")).unwrap();
        assert!(other_room.is_empty());

        let mut custom_spec = CharacterVisualSpec::default();
        custom_spec.body = "blazer".into();
        custom_spec.accessory = "glasses".into();
        custom_spec.prop = "book".into();
        let updated_char =
            update_agent_character_human(&tmp, &agent.id, custom_spec.clone()).unwrap();
        assert_eq!(updated_char.visual_spec, custom_spec);

        let _ = fs::remove_dir_all(&tmp);
    }
}
