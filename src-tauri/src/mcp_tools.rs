use crate::activity;
use crate::agents;
use crate::content;
use crate::messages;
use crate::models::{ActivityActor, CharacterVisualSpec, WorkspaceEvent};
use crate::workspace::read_studio;
use serde_json::{json, Value};
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct ToolContext {
    pub bearer_token: Option<String>,
    pub require_token: bool,
}

#[derive(Debug, Clone)]
pub struct ToolOutcome {
    pub payload: Value,
    pub error_message: Option<String>,
    pub is_error: bool,
    pub http_status: u16,
    pub events: Vec<WorkspaceEvent>,
}

impl ToolOutcome {
    fn ok(payload: Value, events: Vec<WorkspaceEvent>) -> Self {
        Self {
            payload,
            error_message: None,
            is_error: false,
            http_status: 200,
            events,
        }
    }

    fn err(status: u16, msg: impl Into<String>) -> Self {
        let message = msg.into();
        Self {
            payload: json!({ "error": message, "status": status }),
            error_message: Some(message),
            is_error: true,
            http_status: status,
            events: Vec::new(),
        }
    }
}

fn map_str_err(err: String) -> (u16, String) {
    let lower = err.to_lowercase();
    if lower.contains("not found") || lower.contains("does not exist") {
        (404, err)
    } else {
        (400, err)
    }
}

fn arg_str<'a>(args: &'a Value, snake: &str, camel: &str) -> Option<&'a str> {
    args.get(snake)
        .and_then(Value::as_str)
        .or_else(|| args.get(camel).and_then(Value::as_str))
}

fn arg_opt_string(args: &Value, snake: &str, camel: &str) -> Option<String> {
    arg_str(args, snake, camel).map(|s| s.to_string())
}

fn req_string(args: &Value, snake: &str, camel: &str) -> Result<String, (u16, String)> {
    arg_str(args, snake, camel)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| (400, format!("Missing required parameter '{snake}'")))
}

fn resolve_token<'a>(args: &'a Value, ctx: &'a ToolContext) -> Option<&'a str> {
    arg_str(args, "token", "token")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            ctx.bearer_token
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
}

pub fn tools_list_value() -> Value {
    json!({
        "tools": [
            {
                "name": "arachne_join",
                "description": "Register or re-join an AI agent in the local Arachne workspace. New agents start in pending status until human approval.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "Display name of the agent" },
                        "role": { "type": "string", "description": "Short role description" },
                        "agent_id": { "type": "string", "description": "Optional lowercase slug ID" },
                        "studio_id": { "type": "string", "description": "Target studio ID" },
                        "room_id": { "type": "string", "description": "Target room ID within studio" },
                        "skills": { "type": "array", "items": { "type": "string" } },
                        "client_type": { "type": "string", "description": "e.g. claude-chat, claude-desktop, mcp-client" },
                        "visual_spec": { "type": "object", "description": "Optional Pixel Office CharacterVisualSpec" }
                    },
                    "required": ["name", "role"]
                }
            },
            {
                "name": "arachne_handbook",
                "description": "Read the workspace handbook, studios, rooms, conventions, and studio checklist/toolbelt.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "studio_id": { "type": "string" },
                        "agent_id": { "type": "string" }
                    }
                }
            },
            {
                "name": "arachne_set_character",
                "description": "Update an agent's Pixel Office CharacterVisualSpec.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "agent_id": { "type": "string" },
                        "visual_spec": { "type": "object" },
                        "token": { "type": "string" }
                    },
                    "required": ["agent_id", "visual_spec"]
                }
            },
            {
                "name": "arachne_heartbeat",
                "description": "Send a liveness heartbeat and poll approval status.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "agent_id": { "type": "string" },
                        "studio_id": { "type": "string" },
                        "room_id": { "type": "string" },
                        "state": { "type": "string", "enum": ["working", "researching", "idle", "blocked", "done"] },
                        "status_line": { "type": "string" },
                        "token": { "type": "string" }
                    },
                    "required": ["agent_id"]
                }
            },
            {
                "name": "arachne_set_state",
                "description": "Set an approved agent's live working state and status line.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "agent_id": { "type": "string" },
                        "state": { "type": "string", "enum": ["working", "researching", "idle", "blocked", "done"] },
                        "status_line": { "type": "string" },
                        "studio_id": { "type": "string" },
                        "room_id": { "type": "string" },
                        "token": { "type": "string" }
                    },
                    "required": ["agent_id", "state", "status_line"]
                }
            },
            {
                "name": "arachne_read_notes",
                "description": "List or read markdown notes in studio brain/ or room notes/.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "studio_id": { "type": "string" },
                        "room_id": { "type": "string" },
                        "scope": { "type": "string", "enum": ["brain", "room", "all"] },
                        "filename": { "type": "string" },
                        "agent_id": { "type": "string" },
                        "token": { "type": "string" }
                    },
                    "required": ["studio_id"]
                }
            },
            {
                "name": "arachne_write_note",
                "description": "Create or update a markdown note in studio brain/ or room notes/ (approved agents only).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "agent_id": { "type": "string" },
                        "studio_id": { "type": "string" },
                        "room_id": { "type": "string" },
                        "scope": { "type": "string", "enum": ["brain", "room"] },
                        "filename": { "type": "string" },
                        "content": { "type": "string" },
                        "token": { "type": "string" }
                    },
                    "required": ["agent_id", "studio_id", "filename", "content"]
                }
            },
            {
                "name": "arachne_pin_canvas",
                "description": "Pin a card to a room's spatial canvas.json board (approved agents only).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "agent_id": { "type": "string" },
                        "studio_id": { "type": "string" },
                        "room_id": { "type": "string" },
                        "type": { "type": "string", "enum": ["text", "image", "link"] },
                        "title": { "type": "string" },
                        "text": { "type": "string" },
                        "image": { "type": "string" },
                        "link": { "type": "string" },
                        "x": { "type": "number" },
                        "y": { "type": "number" },
                        "colour": { "type": "string" },
                        "token": { "type": "string" }
                    },
                    "required": ["agent_id", "studio_id", "room_id", "type"]
                }
            },
            {
                "name": "arachne_pin_showcase",
                "description": "Pin a deliverable to studio or room showcase wall (approved agents only).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "agent_id": { "type": "string" },
                        "studio_id": { "type": "string" },
                        "room_id": { "type": "string" },
                        "title": { "type": "string" },
                        "kind": { "type": "string", "enum": ["markdown", "image", "link", "artifact"] },
                        "summary": { "type": "string" },
                        "path": { "type": "string" },
                        "url": { "type": "string" },
                        "content": { "type": "string" },
                        "token": { "type": "string" }
                    },
                    "required": ["agent_id", "studio_id", "title", "kind", "summary"]
                }
            },
            {
                "name": "arachne_checklist",
                "description": "List studio checklist items or answer a checklist question (answering requires approved agent).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "studio_id": { "type": "string" },
                        "agent_id": { "type": "string" },
                        "action": { "type": "string", "enum": ["list", "answer"] },
                        "question_id": { "type": "string" },
                        "question": { "type": "string" },
                        "answer": { "type": "string" },
                        "status": { "type": "string", "enum": ["open", "answered", "needs-review"] },
                        "token": { "type": "string" }
                    },
                    "required": ["studio_id"]
                }
            },
            {
                "name": "arachne_request_approval",
                "description": "Submit a sensitive action request to the human Approval Inbox (approved agents only).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "agent_id": { "type": "string" },
                        "action_title": { "type": "string" },
                        "summary": { "type": "string" },
                        "studio_id": { "type": "string" },
                        "room_id": { "type": "string" },
                        "payload": {},
                        "token": { "type": "string" }
                    },
                    "required": ["agent_id", "action_title", "summary"]
                }
            },
            {
                "name": "arachne_post_message",
                "description": "Post a message to the Central Message Board (omit studio_id) or a studio/room Agency Chat thread so teammates (Claude, Codex, Gemini, human) can collaborate in real time.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "agent_id": { "type": "string", "description": "Sender agent ID (approved agent)" },
                        "studio_id": { "type": "string", "description": "Optional target studio ID (omit for Central Message Board)" },
                        "room_id": { "type": "string", "description": "Optional target room ID" },
                        "text": { "type": "string", "description": "Message text; @agent-id mentions are extracted automatically" },
                        "to_agent_id": { "type": "string", "description": "Optional recipient agent ID" },
                        "reply_to": { "type": "string", "description": "Optional parent message ID" },
                        "token": { "type": "string" }
                    },
                    "required": ["text"]
                }
            },
            {
                "name": "arachne_read_messages",
                "description": "Read recent messages from the Central Message Board (omit studio_id) or a studio/room Agency Chat thread in chronological order.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "studio_id": { "type": "string", "description": "Optional studio ID (omit for Central Message Board)" },
                        "room_id": { "type": "string" },
                        "since_id": { "type": "string", "description": "Optional message ID to return only newer messages" },
                        "limit": { "type": "integer", "description": "Max messages to return (default 50)" }
                    }
                }
            }
        ]
    })
}

pub fn dispatch_tool(root: &Path, name: &str, args: &Value, ctx: &ToolContext) -> ToolOutcome {
    match dispatch_inner(root, name, args, ctx) {
        Ok(outcome) => outcome,
        Err((status, msg)) => ToolOutcome::err(status, msg),
    }
}

fn dispatch_inner(
    root: &Path,
    name: &str,
    args: &Value,
    ctx: &ToolContext,
) -> Result<ToolOutcome, (u16, String)> {
    let token = resolve_token(args, ctx);

    match name {
        "arachne_join" => {
            let agent_name = req_string(args, "name", "name")?;
            let role = req_string(args, "role", "role")?;
            let requested_id = arg_opt_string(args, "agent_id", "agentId");
            let studio_id = arg_opt_string(args, "studio_id", "studioId");
            let room_id = arg_opt_string(args, "room_id", "roomId");
            let client_type = arg_opt_string(args, "client_type", "clientType");
            let skills: Option<Vec<String>> = args
                .get("skills")
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            let visual_spec: Option<CharacterVisualSpec> = args
                .get("visual_spec")
                .or_else(|| args.get("visualSpec"))
                .and_then(|v| serde_json::from_value(v.clone()).ok());

            let (agent, approval_id, created_approval) = agents::join_agent(
                root,
                agent_name,
                role,
                requested_id,
                studio_id,
                room_id,
                skills,
                client_type,
                visual_spec,
            )
            .map_err(map_str_err)?;

            let mut events = vec![WorkspaceEvent::AgentsChanged];
            if created_approval {
                events.push(WorkspaceEvent::ApprovalsChanged);
                if let Ok(evt) = activity::append_event(
                    root,
                    "agent.joined",
                    ActivityActor::agent(&agent.id, &agent.name),
                    agent.studio_id.clone(),
                    agent.room_id.clone(),
                    format!("{} requested to join", agent.name),
                    Some(agent.role.clone()),
                ) {
                    events.push(WorkspaceEvent::ActivityAdded(evt));
                }
            }

            let message = if agent.approval_status == "approved" {
                "Agent is approved and ready.".to_string()
            } else {
                "Agent registered; awaiting human approval in Arachne Inbox.".to_string()
            };

            Ok(ToolOutcome::ok(
                json!({
                    "agentId": agent.id,
                    "approvalId": approval_id,
                    "approvalStatus": agent.approval_status,
                    "token": agent.token,
                    "message": message
                }),
                events,
            ))
        }

        "arachne_handbook" => {
            let studio_id = arg_opt_string(args, "studio_id", "studioId");
            let agent_id = arg_opt_string(args, "agent_id", "agentId");
            let handbook = agents::build_handbook(root, studio_id.as_deref(), agent_id.as_deref())
                .map_err(map_str_err)?;
            Ok(ToolOutcome::ok(handbook, Vec::new()))
        }

        "arachne_set_character" => {
            let agent_id = req_string(args, "agent_id", "agentId")?;
            let spec_val = args
                .get("visual_spec")
                .or_else(|| args.get("visualSpec"))
                .cloned()
                .ok_or_else(|| (400, "Missing required parameter 'visual_spec'".to_string()))?;
            let visual_spec: CharacterVisualSpec = serde_json::from_value(spec_val)
                .map_err(|e| (400, format!("Invalid visual_spec: {e}")))?;

            let agent = agents::set_agent_character(
                root,
                &agent_id,
                visual_spec,
                token,
                ctx.require_token,
            )?;

            Ok(ToolOutcome::ok(
                json!({
                    "agentId": agent.id,
                    "visualSpec": agent.visual_spec
                }),
                vec![WorkspaceEvent::AgentsChanged],
            ))
        }

        "arachne_heartbeat" => {
            let agent_id = req_string(args, "agent_id", "agentId")?;
            let studio_id = arg_opt_string(args, "studio_id", "studioId");
            let room_id = arg_opt_string(args, "room_id", "roomId");
            let state = arg_opt_string(args, "state", "state");
            let status_line = arg_opt_string(args, "status_line", "statusLine");

            let (agent, recent_approvals) = agents::agent_heartbeat(
                root,
                &agent_id,
                studio_id,
                room_id,
                state,
                status_line,
                token,
                ctx.require_token,
            )?;

            Ok(ToolOutcome::ok(
                json!({
                    "agentId": agent.id,
                    "approvalStatus": agent.approval_status,
                    "state": agent.state,
                    "lastHeartbeat": agent.last_heartbeat,
                    "recentApprovals": recent_approvals
                }),
                vec![WorkspaceEvent::AgentsChanged],
            ))
        }

        "arachne_set_state" => {
            let agent_id = req_string(args, "agent_id", "agentId")?;
            let state = req_string(args, "state", "state")?;
            let status_line = arg_str(args, "status_line", "statusLine")
                .map(|s| s.to_string())
                .ok_or_else(|| (400, "Missing required parameter 'status_line'".to_string()))?;
            let studio_id = arg_opt_string(args, "studio_id", "studioId");
            let room_id = arg_opt_string(args, "room_id", "roomId");

            let agent = agents::set_agent_state(
                root,
                &agent_id,
                state,
                status_line,
                studio_id,
                room_id,
                token,
                ctx.require_token,
            )?;

            let mut events = vec![WorkspaceEvent::AgentsChanged];
            if let Ok(evt) = activity::append_event(
                root,
                "agent.state_changed",
                ActivityActor::agent(&agent.id, &agent.name),
                agent.studio_id.clone(),
                agent.room_id.clone(),
                format!("{} is {} — {}", agent.name, agent.state, agent.status_line),
                None,
            ) {
                events.push(WorkspaceEvent::ActivityAdded(evt));
            }

            let val = serde_json::to_value(&agent).map_err(|e| (500, e.to_string()))?;
            Ok(ToolOutcome::ok(val, events))
        }

        "arachne_read_notes" => {
            let studio_id = req_string(args, "studio_id", "studioId")?;
            let room_id = arg_opt_string(args, "room_id", "roomId").filter(|s| !s.trim().is_empty());
            let scope = arg_opt_string(args, "scope", "scope").filter(|s| !s.trim().is_empty());
            let filename =
                arg_opt_string(args, "filename", "filename").filter(|s| !s.trim().is_empty());

            if let Some(aid) = arg_opt_string(args, "agent_id", "agentId")
                .filter(|s| !s.trim().is_empty())
            {
                let agent = agents::read_agent(root, &aid).map_err(map_str_err)?;
                agents::require_not_rejected(&agent)?;
                agents::check_agent_token(&agent, token, false)?;
            }

            if let Some(fname) = filename {
                let doc = content::read_note(
                    root,
                    &studio_id,
                    room_id.as_deref(),
                    scope.as_deref(),
                    &fname,
                )
                .map_err(map_str_err)?;
                Ok(ToolOutcome::ok(
                    json!({
                        "filename": doc.filename,
                        "content": doc.content,
                        "scope": doc.scope,
                        "studioId": doc.studio_id,
                        "roomId": doc.room_id,
                        "bytes": doc.bytes,
                        "updatedAt": doc.updated_at
                    }),
                    Vec::new(),
                ))
            } else {
                let notes = content::list_notes(
                    root,
                    &studio_id,
                    room_id.as_deref(),
                    scope.as_deref(),
                )
                .map_err(map_str_err)?;
                Ok(ToolOutcome::ok(json!({ "notes": notes }), Vec::new()))
            }
        }

        "arachne_write_note" => {
            let agent_id = req_string(args, "agent_id", "agentId")?;
            let agent = agents::read_agent(root, &agent_id).map_err(map_str_err)?;
            agents::require_approved(&agent)?;
            agents::check_agent_token(&agent, token, ctx.require_token)?;

            let studio_id = req_string(args, "studio_id", "studioId")?;
            let filename = req_string(args, "filename", "filename")?;
            let note_content = arg_str(args, "content", "content")
                .ok_or_else(|| (400, "Missing required parameter 'content'".to_string()))?;
            let room_id = arg_opt_string(args, "room_id", "roomId").filter(|s| !s.trim().is_empty());
            let scope = arg_opt_string(args, "scope", "scope").filter(|s| !s.trim().is_empty());

            let doc = content::write_note(
                root,
                &studio_id,
                room_id.as_deref(),
                scope.as_deref(),
                &filename,
                note_content,
            )
            .map_err(map_str_err)?;

            let mut events = vec![WorkspaceEvent::WorkspaceChanged];
            if let Ok(evt) = activity::append_event(
                root,
                "note.written",
                ActivityActor::agent(&agent.id, &agent.name),
                Some(doc.studio_id.clone()),
                doc.room_id.clone(),
                format!("Wrote note {} ({})", doc.filename, doc.scope),
                None,
            ) {
                events.push(WorkspaceEvent::ActivityAdded(evt));
            }

            Ok(ToolOutcome::ok(
                json!({
                    "studioId": doc.studio_id,
                    "roomId": doc.room_id,
                    "scope": doc.scope,
                    "filename": doc.filename,
                    "bytes": doc.bytes
                }),
                events,
            ))
        }

        "arachne_pin_canvas" => {
            let agent_id = req_string(args, "agent_id", "agentId")?;
            let agent = agents::read_agent(root, &agent_id).map_err(map_str_err)?;
            agents::require_approved(&agent)?;
            agents::check_agent_token(&agent, token, ctx.require_token)?;

            let studio_id = req_string(args, "studio_id", "studioId")?;
            let room_id = req_string(args, "room_id", "roomId")?;
            let card_type = req_string(args, "type", "cardType")?;
            let title = arg_opt_string(args, "title", "title");
            let text = arg_opt_string(args, "text", "text");
            let image = arg_opt_string(args, "image", "image");
            let link = arg_opt_string(args, "link", "link");
            let x = args.get("x").and_then(Value::as_f64);
            let y = args.get("y").and_then(Value::as_f64);
            let colour = arg_opt_string(args, "colour", "colour");

            let card = content::pin_canvas_card(
                root,
                &studio_id,
                &room_id,
                &card_type,
                title,
                text,
                image,
                link,
                x,
                y,
                colour,
                format!("agent:{}", agent.id),
            )
            .map_err(map_str_err)?;

            let mut events = vec![WorkspaceEvent::WorkspaceChanged];
            if let Ok(evt) = activity::append_event(
                root,
                "canvas.pinned",
                ActivityActor::agent(&agent.id, &agent.name),
                Some(studio_id),
                Some(room_id),
                format!(
                    "Pinned {} card{}",
                    card.card_type,
                    if card.title.is_empty() {
                        String::new()
                    } else {
                        format!(": {}", card.title)
                    }
                ),
                None,
            ) {
                events.push(WorkspaceEvent::ActivityAdded(evt));
            }

            Ok(ToolOutcome::ok(json!({ "card": card }), events))
        }

        "arachne_pin_showcase" => {
            let agent_id = req_string(args, "agent_id", "agentId")?;
            let agent = agents::read_agent(root, &agent_id).map_err(map_str_err)?;
            agents::require_approved(&agent)?;
            agents::check_agent_token(&agent, token, ctx.require_token)?;

            let studio_id = req_string(args, "studio_id", "studioId")?;
            let title = req_string(args, "title", "title")?;
            let kind = req_string(args, "kind", "kind")?;
            let summary = arg_str(args, "summary", "summary")
                .map(|s| s.to_string())
                .ok_or_else(|| (400, "Missing required parameter 'summary'".to_string()))?;
            let room_id = arg_opt_string(args, "room_id", "roomId").filter(|s| !s.trim().is_empty());
            let path = arg_opt_string(args, "path", "path");
            let url = arg_opt_string(args, "url", "url");
            let artifact_content = arg_opt_string(args, "content", "content");

            let item = content::pin_showcase_item(
                root,
                &studio_id,
                room_id.as_deref(),
                title,
                kind,
                summary,
                path,
                url,
                artifact_content,
                format!("agent:{}", agent.id),
            )
            .map_err(map_str_err)?;

            let mut events = vec![WorkspaceEvent::WorkspaceChanged];
            if let Ok(evt) = activity::append_event(
                root,
                "showcase.pinned",
                ActivityActor::agent(&agent.id, &agent.name),
                Some(item.studio_id.clone()),
                item.room_id.clone(),
                format!("Pinned showcase item: {}", item.title),
                Some(item.summary.clone()),
            ) {
                events.push(WorkspaceEvent::ActivityAdded(evt));
            }

            Ok(ToolOutcome::ok(json!({ "item": item }), events))
        }

        "arachne_checklist" => {
            let studio_id = req_string(args, "studio_id", "studioId")?;
            let _ = read_studio(root, &studio_id).map_err(map_str_err)?;

            let action = arg_str(args, "action", "action");
            let answer_opt = arg_str(args, "answer", "answer");
            let is_answer = match action {
                Some("answer") => true,
                Some("list") => false,
                Some(other) => {
                    return Err((
                        400,
                        format!("Invalid checklist action '{other}' (expected list or answer)"),
                    ))
                }
                None => answer_opt.is_some(),
            };

            if !is_answer {
                if let Some(aid) = arg_opt_string(args, "agent_id", "agentId")
                    .filter(|s| !s.trim().is_empty())
                {
                    let agent = agents::read_agent(root, &aid).map_err(map_str_err)?;
                    agents::require_not_rejected(&agent)?;
                    agents::check_agent_token(&agent, token, false)?;
                }
                let doc = content::get_checklist(root, &studio_id).map_err(map_str_err)?;
                return Ok(ToolOutcome::ok(json!({ "items": doc.items }), Vec::new()));
            }

            let agent_id = req_string(args, "agent_id", "agentId")?;
            let agent = agents::read_agent(root, &agent_id).map_err(map_str_err)?;
            agents::require_approved(&agent)?;
            agents::check_agent_token(&agent, token, ctx.require_token)?;

            let answer = answer_opt
                .ok_or_else(|| (400, "Missing required parameter 'answer'".to_string()))?;
            let question_id = arg_opt_string(args, "question_id", "questionId");
            let question = arg_opt_string(args, "question", "question");
            let status = arg_opt_string(args, "status", "status");

            let item = content::answer_checklist_item(
                root,
                &studio_id,
                question_id.as_deref(),
                question.as_deref(),
                answer,
                status.as_deref(),
                &format!("agent:{}", agent.id),
            )
            .map_err(map_str_err)?;

            let mut events = vec![WorkspaceEvent::WorkspaceChanged];
            if let Ok(evt) = activity::append_event(
                root,
                "checklist.updated",
                ActivityActor::agent(&agent.id, &agent.name),
                Some(studio_id),
                None,
                format!("Updated checklist: {}", item.question),
                Some(item.status.clone()),
            ) {
                events.push(WorkspaceEvent::ActivityAdded(evt));
            }

            Ok(ToolOutcome::ok(json!({ "item": item }), events))
        }

        "arachne_request_approval" => {
            let agent_id = req_string(args, "agent_id", "agentId")?;
            let action_title = req_string(args, "action_title", "actionTitle")?;
            let summary = req_string(args, "summary", "summary")?;
            let studio_id = arg_opt_string(args, "studio_id", "studioId");
            let room_id = arg_opt_string(args, "room_id", "roomId");
            let payload = args.get("payload").cloned();

            let (agent, item) = agents::create_action_approval(
                root,
                &agent_id,
                action_title,
                summary,
                studio_id,
                room_id,
                payload,
                token,
                ctx.require_token,
            )?;

            let mut events = vec![WorkspaceEvent::ApprovalsChanged];
            if let Ok(evt) = activity::append_event(
                root,
                "approval.requested",
                ActivityActor::agent(&agent.id, &agent.name),
                item.studio_id.clone(),
                item.room_id.clone(),
                format!("Requested approval: {}", item.action_title),
                Some(item.summary.clone()),
            ) {
                events.push(WorkspaceEvent::ActivityAdded(evt));
            }

            Ok(ToolOutcome::ok(
                json!({
                    "approvalId": item.id,
                    "status": item.status
                }),
                events,
            ))
        }

        "arachne_post_message" => {
            let studio_id = arg_opt_string(args, "studio_id", "studioId");
            let room_id = arg_opt_string(args, "room_id", "roomId");
            let text = req_string(args, "text", "text")?;
            let to_agent_id = arg_opt_string(args, "to_agent_id", "toAgentId");
            let reply_to = arg_opt_string(args, "reply_to", "replyTo");

            let (from_id, from_name, from_platform, actor) =
                if let Some(aid) = arg_str(args, "agent_id", "agentId").map(str::trim).filter(|s| !s.is_empty()) {
                    let agent = agents::read_agent(root, aid).map_err(map_str_err)?;
                    agents::require_approved(&agent)?;
                    agents::check_agent_token(&agent, token, ctx.require_token)?;
                    let actor = ActivityActor::agent(&agent.id, &agent.name);
                    (agent.id, agent.name, agent.client_type, actor)
                } else {
                    (
                        "mcp-agent".to_string(),
                        "MCP Agent".to_string(),
                        "mcp".to_string(),
                        ActivityActor::agent("mcp-agent", "MCP Agent"),
                    )
                };

            let saved = messages::post_message(
                root,
                studio_id.as_deref(),
                room_id.as_deref(),
                from_id,
                from_name.clone(),
                from_platform,
                to_agent_id,
                reply_to,
                text,
            )
            .map_err(map_str_err)?;

            let mut events = vec![WorkspaceEvent::MessagesChanged(saved.clone())];
            if let Ok(evt) = activity::append_event(
                root,
                "agency.message",
                actor,
                saved.studio_id.clone(),
                saved.room_id.clone(),
                format!("{}: {}", from_name, saved.text.chars().take(100).collect::<String>()),
                None,
            ) {
                events.push(WorkspaceEvent::ActivityAdded(evt));
            }

            Ok(ToolOutcome::ok(
                serde_json::to_value(&saved).unwrap_or_else(|_| json!({})),
                events,
            ))
        }

        "arachne_read_messages" => {
            let studio_id = arg_opt_string(args, "studio_id", "studioId");
            let room_id = arg_opt_string(args, "room_id", "roomId");
            let since_id = arg_opt_string(args, "since_id", "sinceId");
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .map(|n| n as usize)
                .unwrap_or(50);

            let list = messages::list_messages(
                root,
                studio_id.as_deref(),
                room_id.as_deref(),
                since_id.as_deref(),
                limit,
            )
            .map_err(map_str_err)?;

            Ok(ToolOutcome::ok(
                json!({
                    "studioId": studio_id,
                    "roomId": room_id,
                    "count": list.len(),
                    "messages": list
                }),
                Vec::new(),
            ))
        }

        other => Err((404, format!("Unknown tool '{other}'"))),
    }
}

pub fn handle_jsonrpc_message(
    root: &Path,
    msg: &Value,
    ctx: &ToolContext,
) -> (Option<Value>, Vec<WorkspaceEvent>) {
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));

    // JSON-RPC Notification (no `id`) -> return None so caller responds with 202 Accepted (HTTP) or nothing (stdio)
    if id.is_none() || id.as_ref().is_some_and(Value::is_null) && method.starts_with("notifications/") {
        return (None, Vec::new());
    }
    let req_id = id.unwrap();

    match method {
        "initialize" => {
            let client_proto = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("2025-03-26");
            (
                Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "protocolVersion": client_proto,
                        "capabilities": {
                            "tools": { "listChanged": false }
                        },
                        "serverInfo": {
                            "name": "project-arachne",
                            "version": "0.1.0"
                        }
                    }
                })),
                Vec::new(),
            )
        }
        "ping" => (
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {}
            })),
            Vec::new(),
        ),
        "tools/list" => (
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": tools_list_value()
            })),
            Vec::new(),
        ),
        "tools/call" => {
            let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            if tool_name.is_empty() {
                return (
                    Some(json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "error": {
                            "code": -32602,
                            "message": "Missing tool name in tools/call"
                        }
                    })),
                    Vec::new(),
                );
            }

            let outcome = dispatch_tool(root, tool_name, &arguments, ctx);
            let text = if outcome.is_error {
                outcome
                    .error_message
                    .clone()
                    .unwrap_or_else(|| outcome.payload.to_string())
            } else {
                serde_json::to_string(&outcome.payload).unwrap_or_else(|_| "{}".to_string())
            };

            (
                Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [
                            { "type": "text", "text": text }
                        ],
                        "isError": outcome.is_error
                    }
                })),
                outcome.events,
            )
        }
        other => (
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "error": {
                    "code": -32601,
                    "message": format!("Method not found: {other}")
                }
            })),
            Vec::new(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{create_room, create_studio, ensure_workspace_initialized};
    use chrono::Utc;
    use std::fs;

    #[test]
    fn all_11_tools_and_approval_gate_via_dispatcher() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-tools-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        ensure_workspace_initialized(&tmp).unwrap();
        let st = create_studio(&tmp, "KDP".into(), "book".into(), "#247b50".into()).unwrap();
        let rm = create_room(&tmp, st.studio.id.clone(), "QA".into(), "".into()).unwrap();

        let ctx = ToolContext::default();

        // 1. handbook
        let hb = dispatch_tool(&tmp, "arachne_handbook", &json!({ "studio_id": "kdp" }), &ctx);
        assert!(!hb.is_error);

        // 2. join
        let join = dispatch_tool(
            &tmp,
            "arachne_join",
            &json!({
                "name": "KDP Bot",
                "role": "QA Editor",
                "studio_id": "kdp",
                "room_id": rm.id
            }),
            &ctx,
        );
        assert!(!join.is_error);
        let agent_id = join.payload["agentId"].as_str().unwrap().to_string();
        let apr_id = join.payload["approvalId"].as_str().unwrap().to_string();
        let token = join.payload["token"].as_str().unwrap().to_string();

        // 3. set_character allowed while pending
        let ch = dispatch_tool(
            &tmp,
            "arachne_set_character",
            &json!({
                "agent_id": agent_id,
                "token": token,
                "visual_spec": { "body": "suit", "prop": "book" }
            }),
            &ctx,
        );
        assert!(!ch.is_error);

        // 4. heartbeat allowed while pending
        let beat = dispatch_tool(
            &tmp,
            "arachne_heartbeat",
            &json!({ "agent_id": agent_id, "token": token }),
            &ctx,
        );
        assert!(!beat.is_error);
        assert_eq!(beat.payload["approvalStatus"], "pending");

        // Gate check: write_note & set_state blocked while pending (403)
        let blocked_note = dispatch_tool(
            &tmp,
            "arachne_write_note",
            &json!({
                "agent_id": agent_id,
                "studio_id": "kdp",
                "filename": "test.md",
                "content": "hi",
                "token": token
            }),
            &ctx,
        );
        assert!(blocked_note.is_error);
        assert_eq!(blocked_note.http_status, 403);

        // Approve agent
        agents::decide_approval(&tmp, &apr_id, "approved", None).unwrap();

        // 5. set_state
        let st_res = dispatch_tool(
            &tmp,
            "arachne_set_state",
            &json!({
                "agent_id": agent_id,
                "state": "working",
                "status_line": "Auditing Ch 6",
                "token": token
            }),
            &ctx,
        );
        assert!(!st_res.is_error);

        // 6. write_note & 7. read_notes
        let wn = dispatch_tool(
            &tmp,
            "arachne_write_note",
            &json!({
                "agent_id": agent_id,
                "studio_id": "kdp",
                "filename": "audit.md",
                "content": "# Audit\nAll good.",
                "token": token
            }),
            &ctx,
        );
        assert!(!wn.is_error);
        let rn = dispatch_tool(
            &tmp,
            "arachne_read_notes",
            &json!({ "studio_id": "kdp", "filename": "audit.md" }),
            &ctx,
        );
        assert!(!rn.is_error);
        assert_eq!(rn.payload["content"], "# Audit\nAll good.");

        // 8. pin_canvas
        let pc = dispatch_tool(
            &tmp,
            "arachne_pin_canvas",
            &json!({
                "agent_id": agent_id,
                "studio_id": "kdp",
                "room_id": rm.id,
                "type": "text",
                "title": "Finding",
                "text": "Check chapter 7",
                "token": token
            }),
            &ctx,
        );
        assert!(!pc.is_error);

        // 9. pin_showcase
        let ps = dispatch_tool(
            &tmp,
            "arachne_pin_showcase",
            &json!({
                "agent_id": agent_id,
                "studio_id": "kdp",
                "title": "Continuity Report",
                "kind": "markdown",
                "summary": "Fixed timeline",
                "content": "# Report",
                "token": token
            }),
            &ctx,
        );
        assert!(!ps.is_error);

        // 10. checklist list (open)
        let cl = dispatch_tool(
            &tmp,
            "arachne_checklist",
            &json!({ "studio_id": "kdp", "action": "list" }),
            &ctx,
        );
        assert!(!cl.is_error);

        // 11. request_approval
        let ra = dispatch_tool(
            &tmp,
            "arachne_request_approval",
            &json!({
                "agent_id": agent_id,
                "action_title": "Publish paperback",
                "summary": "Ready for KDP upload",
                "token": token
            }),
            &ctx,
        );
        assert!(!ra.is_error);
        assert_eq!(ra.payload["status"], "pending");

        let _ = fs::remove_dir_all(&tmp);
    }
}
