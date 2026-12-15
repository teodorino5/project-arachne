use chrono::Utc;
use project_arachne_lib::agents;
use project_arachne_lib::content;
use project_arachne_lib::mcp_server::{start_mcp_server, EventHook, MAX_BODY_BYTES};
use project_arachne_lib::models::{Studio, WorkspaceEvent};
use project_arachne_lib::workspace::{
    create_room, create_studio, ensure_workspace_initialized, read_config, read_json,
    write_json_atomic,
};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

struct TempWorkspace {
    path: PathBuf,
}

impl TempWorkspace {
    fn new(label: &str) -> Self {
        let ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("arachne-integ-{label}-{ns}-{seq}"));
        ensure_workspace_initialized(&path).expect("initialize temp workspace");
        Self { path }
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn noop_hook() -> EventHook {
    Arc::new(|_evt: WorkspaceEvent| {})
}

fn http_exchange(port: u16, raw_req: &[u8]) -> (u16, String, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect to test server");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("set read timeout");
    stream.write_all(raw_req).expect("write request");
    stream.flush().expect("flush request");

    let mut resp = Vec::new();
    stream.read_to_end(&mut resp).expect("read response");
    let text = String::from_utf8_lossy(&resp).to_string();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status: u16 = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (status, head.to_string(), body.to_string())
}

fn http_post_json(port: u16, path: &str, body: &Value, bearer: Option<&str>) -> (u16, Value) {
    let body_str = serde_json::to_string(body).expect("serialize request json");
    let auth_hdr = bearer
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n{auth_hdr}Content-Length: {}\r\n\r\n{body_str}",
        body_str.len()
    );
    let (status, _, resp_body) = http_exchange(port, req.as_bytes());
    let json_val = if resp_body.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&resp_body).unwrap_or(Value::String(resp_body))
    };
    (status, json_val)
}

fn http_get(port: u16, path: &str, bearer: Option<&str>) -> (u16, Value) {
    let auth_hdr = bearer
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{auth_hdr}\r\n");
    let (status, _, resp_body) = http_exchange(port, req.as_bytes());
    let json_val = if resp_body.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&resp_body).unwrap_or(Value::String(resp_body))
    };
    (status, json_val)
}

fn mcp_tool_call(
    port: u16,
    id: u64,
    tool_name: &str,
    arguments: Value,
    bearer: Option<&str>,
) -> (u16, bool, Value) {
    let (status, resp) = http_post_json(
        port,
        "/mcp",
        &json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {
                "name": tool_name,
                "arguments": arguments
            }
        }),
        bearer,
    );
    assert_eq!(resp["jsonrpc"], "2.0");
    assert_eq!(resp["id"], id);
    let content = resp["result"]["content"]
        .as_array()
        .expect("MCP tools/call content array");
    assert_eq!(content.len(), 1);
    assert_eq!(content[0]["type"], "text");
    let text = content[0]["text"].as_str().expect("MCP content[0].text");
    let is_error = resp["result"]["isError"]
        .as_bool()
        .expect("MCP isError bool");
    let parsed = serde_json::from_str::<Value>(text).unwrap_or_else(|_| Value::String(text.to_string()));
    (status, is_error, parsed)
}

#[test]
fn http_mcp_rest_and_approval_lifecycle() {
    let ws = TempWorkspace::new("http-rest");
    let studio = create_studio(&ws.path, "KDP".into(), "book".into(), "#247b50".into())
        .expect("create studio");
    let room = create_room(
        &ws.path,
        studio.studio.id.clone(),
        "Manuscript QA".into(),
        "Continuity & compliance".into(),
    )
    .expect("create room");

    // Seed a checklist question in studio.json so arachne_checklist list + answer can be verified
    let studio_json_path = ws.path.join("studios").join(&studio.studio.id).join("studio.json");
    let mut studio_obj: Studio = read_json(&studio_json_path).expect("read studio.json");
    studio_obj.checklist_questions = vec!["Are chapters 6 and 7 timeline-consistent?".to_string()];
    write_json_atomic(&studio_json_path, &studio_obj).expect("update studio checklist_questions");

    let recorded_events: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(Vec::new()));
    let rec_clone = recorded_events.clone();
    let hook: EventHook = Arc::new(move |evt| {
        let label = match evt {
            WorkspaceEvent::AgentsChanged => "agents",
            WorkspaceEvent::ApprovalsChanged => "approvals",
            WorkspaceEvent::WorkspaceChanged => "workspace",
            WorkspaceEvent::ActivityAdded(_) => "activity",
            WorkspaceEvent::MessagesChanged(_) => "messages",
        };
        rec_clone.lock().unwrap().push(label);
    });

    let ws_arc = Arc::new(Mutex::new(ws.path.clone()));
    let server = start_mcp_server(ws_arc, 0, true, hook).expect("start mcp server");
    let port = server.port();

    // 1. GET /health
    let (health_status, health_body) = http_get(port, "/health", None);
    assert_eq!(health_status, 200);
    assert_eq!(health_body["ok"], true);
    assert_eq!(health_body["service"], "project-arachne");
    assert_eq!(
        health_body["workspacePath"].as_str().unwrap(),
        ws.path.to_string_lossy()
    );

    // 2. OPTIONS /mcp CORS 204 for allowed origins (localhost, 127.0.0.1, null)
    for origin in [
        "http://localhost:1420",
        "http://127.0.0.1:5173",
        "null",
    ] {
        let cors_req = format!(
            "OPTIONS /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {origin}\r\n\r\n"
        );
        let (cors_status, cors_headers, cors_body) = http_exchange(port, cors_req.as_bytes());
        assert_eq!(cors_status, 204);
        assert!(cors_body.is_empty());
        assert!(cors_headers.contains(&format!("Access-Control-Allow-Origin: {origin}")));
        assert!(cors_headers.contains("Access-Control-Allow-Methods: GET, POST, OPTIONS"));
    }

    // 3. Oversized > 2 MiB body -> 413 Payload Too Large
    let oversized_req = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        MAX_BODY_BYTES + 1
    );
    let (too_big_status, _, too_big_body) = http_exchange(port, oversized_req.as_bytes());
    assert_eq!(too_big_status, 413);
    let too_big_json: Value = serde_json::from_str(&too_big_body).expect("413 json");
    assert!(too_big_json["error"].as_str().unwrap().contains("2 MiB"));

    // 4. POST /mcp: initialize, notifications/initialized -> 202 empty body, tools/list (all 11 tools), tools/call
    let (init_status, init_resp) = http_post_json(
        port,
        "/mcp",
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-03-26" }
        }),
        None,
    );
    assert_eq!(init_status, 200);
    assert_eq!(init_resp["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(init_resp["result"]["serverInfo"]["name"], "project-arachne");

    let notif_body = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    let (notif_status, _, notif_raw_body) = http_exchange(
        port,
        format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{notif_body}",
            notif_body.len()
        )
        .as_bytes(),
    );
    assert_eq!(notif_status, 202);
    assert!(notif_raw_body.is_empty());

    let (list_status, list_resp) = http_post_json(
        port,
        "/mcp",
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        None,
    );
    assert_eq!(list_status, 200);
    let listed_names: HashSet<String> = list_resp["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    let expected_tools: HashSet<String> = [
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
        "arachne_request_approval",
        "arachne_post_message",
        "arachne_read_messages",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    assert_eq!(listed_names, expected_tools);

    // MCP tools/call: arachne_handbook + arachne_join + pending gate check
    let (hb_mcp_s, hb_mcp_err, hb_mcp_payload) = mcp_tool_call(
        port,
        3,
        "arachne_handbook",
        json!({ "studio_id": "kdp" }),
        None,
    );
    assert_eq!(hb_mcp_s, 200);
    assert!(!hb_mcp_err);
    assert_eq!(hb_mcp_payload["focusedStudio"]["id"], "kdp");

    let (join_mcp_s, join_mcp_err, join_mcp_payload) = mcp_tool_call(
        port,
        4,
        "arachne_join",
        json!({
            "name": "MCP Reviewer",
            "role": "Continuity Editor",
            "studio_id": "kdp",
            "room_id": room.id
        }),
        None,
    );
    assert_eq!(join_mcp_s, 200);
    assert!(!join_mcp_err);
    let mcp_agent_id = join_mcp_payload["agentId"].as_str().unwrap().to_string();
    assert_eq!(join_mcp_payload["approvalStatus"], "pending");

    let (blocked_mcp_s, blocked_mcp_err, blocked_mcp_payload) = mcp_tool_call(
        port,
        5,
        "arachne_write_note",
        json!({
            "agent_id": mcp_agent_id,
            "studio_id": "kdp",
            "filename": "should-fail.md",
            "content": "blocked while pending"
        }),
        None,
    );
    assert_eq!(blocked_mcp_s, 200);
    assert!(blocked_mcp_err);
    assert!(blocked_mcp_payload
        .as_str()
        .unwrap()
        .to_lowercase()
        .contains("pending"));

    // 5. REST fallback flow: join (including idempotent re-join), handbook, character, heartbeat, gate checks, token mismatch
    let (r_join_s, r_join) = http_post_json(
        port,
        "/api/v1/join",
        &json!({
            "name": "REST Editor",
            "role": "Manuscript QA",
            "studio_id": "kdp",
            "room_id": room.id,
            "skills": ["continuity-qa"],
            "client_type": "claude-chat"
        }),
        None,
    );
    assert_eq!(r_join_s, 200);
    let agent_id = r_join["agentId"].as_str().unwrap().to_string();
    let apr_id = r_join["approvalId"].as_str().unwrap().to_string();
    let token = r_join["token"].as_str().unwrap().to_string();
    assert_eq!(r_join["approvalStatus"], "pending");
    assert!(token.starts_with("arc-"));

    // Idempotent re-join preserves token & approvalId without duplicating pending approvals
    let approvals_before = agents::list_approvals(&ws.path).unwrap().items.len();
    let (rejoin_s, rejoin_body) = http_post_json(
        port,
        "/api/v1/join",
        &json!({
            "agent_id": agent_id,
            "name": "REST Editor",
            "role": "Manuscript QA Updated",
            "studio_id": "kdp",
            "room_id": room.id
        }),
        None,
    );
    assert_eq!(rejoin_s, 200);
    assert_eq!(rejoin_body["agentId"], agent_id);
    assert_eq!(rejoin_body["approvalId"], apr_id);
    assert_eq!(rejoin_body["approvalStatus"], "pending");
    assert_eq!(rejoin_body["token"], token);
    assert_eq!(
        agents::list_approvals(&ws.path).unwrap().items.len(),
        approvals_before
    );

    // GET /api/v1/handbook
    let (r_hb_s, r_hb) = http_get(
        port,
        &format!("/api/v1/handbook?studio_id=kdp&agent_id={agent_id}"),
        None,
    );
    assert_eq!(r_hb_s, 200);
    assert_eq!(r_hb["focusedStudio"]["id"], "kdp");
    assert_eq!(r_hb["agent"]["id"], agent_id);

    // POST /api/v1/character allowed while pending
    let (r_char_s, r_char) = http_post_json(
        port,
        "/api/v1/character",
        &json!({
            "agent_id": agent_id,
            "visual_spec": {
                "body": "suit",
                "primaryColour": "#1d4ed8",
                "hairStyle": "spiky",
                "accessory": "glasses",
                "prop": "book"
            }
        }),
        Some(&token),
    );
    assert_eq!(r_char_s, 200);
    assert_eq!(r_char["visualSpec"]["body"], "suit");
    assert_eq!(r_char["visualSpec"]["accessory"], "glasses");

    // POST /api/v1/heartbeat while pending returns approvalStatus + recentApprovals
    let (r_hb_beat_s, r_hb_beat) = http_post_json(
        port,
        "/api/v1/heartbeat",
        &json!({ "agent_id": agent_id, "status_line": "Waiting patiently" }),
        Some(&token),
    );
    assert_eq!(r_hb_beat_s, 200);
    assert_eq!(r_hb_beat["approvalStatus"], "pending");
    let recent = r_hb_beat["recentApprovals"].as_array().unwrap();
    assert!(!recent.is_empty());
    assert_eq!(recent[0]["id"], apr_id);
    assert_eq!(recent[0]["status"], "pending");

    // Pending agent cannot enter active working state via heartbeat
    let (pending_work_s, _) = http_post_json(
        port,
        "/api/v1/heartbeat",
        &json!({ "agent_id": agent_id, "state": "working" }),
        Some(&token),
    );
    assert_eq!(pending_work_s, 403);

    // Token mismatch / missing token rejection (401)
    let (bad_tok_s, _) = http_post_json(
        port,
        "/api/v1/heartbeat",
        &json!({ "agent_id": agent_id }),
        Some("arc-mismatch"),
    );
    assert_eq!(bad_tok_s, 401);

    let (no_tok_char_s, _) = http_post_json(
        port,
        "/api/v1/character",
        &json!({ "agent_id": agent_id, "visual_spec": { "body": "hoodie" } }),
        None,
    );
    assert_eq!(no_tok_char_s, 401);

    // Gate blocking while pending (403 on state, notes write, canvas/pin, showcase/pin, checklist answer, approvals/request)
    let pending_blocked_calls: [(&str, Value); 6] = [
        (
            "/api/v1/state",
            json!({ "agent_id": agent_id, "state": "working", "status_line": "Editing" }),
        ),
        (
            "/api/v1/notes",
            json!({ "agent_id": agent_id, "studio_id": "kdp", "filename": "blocked.md", "content": "nope" }),
        ),
        (
            "/api/v1/canvas/pin",
            json!({ "agent_id": agent_id, "studio_id": "kdp", "room_id": room.id, "type": "text", "text": "nope" }),
        ),
        (
            "/api/v1/showcase/pin",
            json!({ "agent_id": agent_id, "studio_id": "kdp", "title": "Nope", "kind": "markdown", "summary": "nope" }),
        ),
        (
            "/api/v1/checklist",
            json!({
                "agent_id": agent_id,
                "studio_id": "kdp",
                "action": "answer",
                "question": "Are chapters 6 and 7 timeline-consistent?",
                "answer": "Blocked"
            }),
        ),
        (
            "/api/v1/approvals/request",
            json!({ "agent_id": agent_id, "action_title": "Publish", "summary": "Blocked" }),
        ),
    ];
    for (route, payload) in pending_blocked_calls {
        let (status, _) = http_post_json(port, route, &payload, Some(&token));
        assert_eq!(status, 403, "expected 403 while pending for {route}");
    }

    // 6. Approve agent -> approved agent succeeds across all tools
    let (decided_apr, decided_agent) =
        agents::decide_approval(&ws.path, &apr_id, "approved", Some("Cleared to work".into()))
            .expect("approve agent");
    assert_eq!(decided_apr.status, "approved");
    assert_eq!(decided_agent.unwrap().approval_status, "approved");

    // Token mismatch rejected on approved mutating endpoint (401)
    let (bad_state_tok_s, _) = http_post_json(
        port,
        "/api/v1/state",
        &json!({ "agent_id": agent_id, "state": "working", "status_line": "Nope" }),
        Some("arc-wrong-token"),
    );
    assert_eq!(bad_state_tok_s, 401);

    // Heartbeat reflects approved status + updated recentApprovals
    let (beat_ok_s, beat_ok) = http_post_json(
        port,
        "/api/v1/heartbeat",
        &json!({ "agent_id": agent_id }),
        Some(&token),
    );
    assert_eq!(beat_ok_s, 200);
    assert_eq!(beat_ok["approvalStatus"], "approved");
    assert_eq!(beat_ok["recentApprovals"][0]["status"], "approved");

    // set_state
    let (state_s, state_body) = http_post_json(
        port,
        "/api/v1/state",
        &json!({
            "agent_id": agent_id,
            "state": "working",
            "status_line": "Checking Ch 6-7 continuity"
        }),
        Some(&token),
    );
    assert_eq!(state_s, 200);
    assert_eq!(state_body["state"], "working");
    assert_eq!(state_body["statusLine"], "Checking Ch 6-7 continuity");

    // write_note (studio brain + room note) & read_notes
    let (wn_brain_s, wn_brain) = http_post_json(
        port,
        "/api/v1/notes",
        &json!({
            "agent_id": agent_id,
            "studio_id": "kdp",
            "scope": "brain",
            "filename": "continuity-audit.md",
            "content": "# Continuity Audit\nChapter 6-7 fixed."
        }),
        Some(&token),
    );
    assert_eq!(wn_brain_s, 200);
    assert_eq!(wn_brain["scope"], "brain");

    let (wn_room_s, wn_room) = http_post_json(
        port,
        "/api/v1/notes",
        &json!({
            "agent_id": agent_id,
            "studio_id": "kdp",
            "room_id": room.id,
            "scope": "room",
            "filename": "qa-checklist.md",
            "content": "- Timeline verified"
        }),
        Some(&token),
    );
    assert_eq!(wn_room_s, 200);
    assert_eq!(wn_room["scope"], "room");

    let (rn_list_s, rn_list) = http_get(port, "/api/v1/notes?studio_id=kdp&scope=all", None);
    assert_eq!(rn_list_s, 200);
    assert_eq!(rn_list["notes"].as_array().unwrap().len(), 2);

    let (rn_one_s, rn_one) = http_get(
        port,
        "/api/v1/notes?studio_id=kdp&scope=brain&filename=continuity-audit.md",
        None,
    );
    assert_eq!(rn_one_s, 200);
    assert_eq!(
        rn_one["content"],
        "# Continuity Audit\nChapter 6-7 fixed."
    );

    // pin_canvas: pin 5 cards without x/y to verify auto-staggering
    let expected_coords = [
        (40.0, 40.0),
        (280.0, 40.0),
        (520.0, 40.0),
        (760.0, 40.0),
        (40.0, 200.0),
    ];
    for (idx, (ex, ey)) in expected_coords.iter().enumerate() {
        let (pin_s, pin_body) = http_post_json(
            port,
            "/api/v1/canvas/pin",
            &json!({
                "agent_id": agent_id,
                "studio_id": "kdp",
                "room_id": room.id,
                "type": "text",
                "title": format!("Card {idx}"),
                "text": format!("Body {idx}")
            }),
            Some(&token),
        );
        assert_eq!(pin_s, 200);
        assert_eq!(pin_body["card"]["x"].as_f64().unwrap(), *ex);
        assert_eq!(pin_body["card"]["y"].as_f64().unwrap(), *ey);
    }
    let canvas = content::get_canvas(&ws.path, "kdp", &room.id).expect("read canvas");
    assert_eq!(canvas.cards.len(), 5);

    // pin_showcase: studio-level AND room-level
    let (sh_studio_s, sh_studio) = http_post_json(
        port,
        "/api/v1/showcase/pin",
        &json!({
            "agent_id": agent_id,
            "studio_id": "kdp",
            "title": "KDP Continuity Report",
            "kind": "markdown",
            "summary": "Studio-wide continuity signoff",
            "path": "continuity-signoff.md",
            "content": "# Signoff\nPassed."
        }),
        Some(&token),
    );
    assert_eq!(sh_studio_s, 200);
    assert!(sh_studio["item"]["roomId"].is_null());
    assert!(ws
        .path
        .join("studios/kdp/showcase/continuity-signoff.md")
        .exists());

    let (sh_room_s, sh_room) = http_post_json(
        port,
        "/api/v1/showcase/pin",
        &json!({
            "agent_id": agent_id,
            "studio_id": "kdp",
            "room_id": room.id,
            "title": "QA Diff Sheet",
            "kind": "artifact",
            "summary": "Room-level QA diff",
            "path": "qa-diff.txt",
            "content": "Ch6->Ch7 fixed"
        }),
        Some(&token),
    );
    assert_eq!(sh_room_s, 200);
    assert_eq!(sh_room["item"]["roomId"], room.id);
    assert!(ws
        .path
        .join(format!("studios/kdp/rooms/{}/showcase/qa-diff.txt", room.id))
        .exists());
    assert_eq!(
        content::get_showcase(&ws.path, "kdp", None)
            .unwrap()
            .items
            .len(),
        1
    );
    assert_eq!(
        content::get_showcase(&ws.path, "kdp", Some(&room.id))
            .unwrap()
            .items
            .len(),
        1
    );

    // checklist list + answer
    let (chk_list_s, chk_list) = http_post_json(
        port,
        "/api/v1/checklist",
        &json!({ "studio_id": "kdp", "action": "list" }),
        Some(&token),
    );
    assert_eq!(chk_list_s, 200);
    let q_id = chk_list["items"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(chk_list["items"][0]["status"], "open");

    let (chk_ans_s, chk_ans) = http_post_json(
        port,
        "/api/v1/checklist",
        &json!({
            "agent_id": agent_id,
            "studio_id": "kdp",
            "action": "answer",
            "question_id": q_id,
            "answer": "Yes, dates in Ch 6 and Ch 7 now match.",
            "status": "answered"
        }),
        Some(&token),
    );
    assert_eq!(chk_ans_s, 200);
    assert_eq!(chk_ans["item"]["status"], "answered");
    assert_eq!(chk_ans["item"]["updatedBy"], format!("agent:{agent_id}"));

    // request_approval -> GET /api/v1/approvals/{id}
    let (req_apr_s, req_apr) = http_post_json(
        port,
        "/api/v1/approvals/request",
        &json!({
            "agent_id": agent_id,
            "action_title": "Export KDP paperback PDF",
            "summary": "Ready for final KDP upload",
            "studio_id": "kdp",
            "room_id": room.id,
            "payload": { "edition": "paperback" }
        }),
        Some(&token),
    );
    assert_eq!(req_apr_s, 200);
    assert_eq!(req_apr["status"], "pending");
    let action_apr_id = req_apr["approvalId"].as_str().unwrap().to_string();

    let (get_apr_s, get_apr) = http_get(
        port,
        &format!("/api/v1/approvals/{action_apr_id}"),
        Some(&token),
    );
    assert_eq!(get_apr_s, 200);
    assert_eq!(get_apr["kind"], "action_request");
    assert_eq!(get_apr["status"], "pending");

    // Wrong token on GET /api/v1/approvals/{id} -> 401
    let (get_apr_bad_s, _) = http_get(
        port,
        &format!("/api/v1/approvals/{action_apr_id}"),
        Some("arc-wrong"),
    );
    assert_eq!(get_apr_bad_s, 401);

    // Agency Chat: post & read via MCP and REST (room thread + central message board)
    let (pm_s, pm_err, pm_val) = mcp_tool_call(
        port,
        30,
        "arachne_post_message",
        json!({
            "agent_id": agent_id,
            "studio_id": "kdp",
            "room_id": room.id,
            "text": "@kdp-scout Continuity check finished on ch. 6-7!"
        }),
        Some(&token),
    );
    assert_eq!(pm_s, 200);
    assert!(!pm_err);
    assert_eq!(pm_val["seq"], 1);
    assert_eq!(pm_val["mentions"], json!(["kdp-scout"]));

    let (rm_s, rm_body) = http_get(
        port,
        &format!("/api/v1/messages?studio_id=kdp&room_id={}", room.id),
        Some(&token),
    );
    assert_eq!(rm_s, 200);
    assert_eq!(rm_body["count"], 1);

    let (cm_s, cm_body) = http_post_json(
        port,
        "/api/v1/messages",
        &json!({
            "agent_id": agent_id,
            "text": "@all Central board ping from integration test"
        }),
        Some(&token),
    );
    assert_eq!(cm_s, 200);
    assert_eq!(cm_body["seq"], 1);
    let (rcm_s, rcm_body) = http_get(port, "/api/v1/messages", Some(&token));
    assert_eq!(rcm_s, 200);
    assert_eq!(rcm_body["count"], 1);

    // 7. Reject a second agent via decide_approval -> blocked even on heartbeat, character, read_notes, checklist list
    let (join2_s, join2) = http_post_json(
        port,
        "/api/v1/join",
        &json!({
            "name": "Untrusted Bot",
            "role": "Spammer",
            "studio_id": "kdp"
        }),
        None,
    );
    assert_eq!(join2_s, 200);
    let agent2_id = join2["agentId"].as_str().unwrap().to_string();
    let apr2_id = join2["approvalId"].as_str().unwrap().to_string();
    let token2 = join2["token"].as_str().unwrap().to_string();

    let (rej_item, rej_agent) =
        agents::decide_approval(&ws.path, &apr2_id, "rejected", Some("Unauthorized".into()))
            .expect("reject second agent");
    assert_eq!(rej_item.status, "rejected");
    assert_eq!(rej_agent.unwrap().approval_status, "rejected");

    let (rej_beat_s, _) = http_post_json(
        port,
        "/api/v1/heartbeat",
        &json!({ "agent_id": agent2_id }),
        Some(&token2),
    );
    assert_eq!(rej_beat_s, 403);

    let (rej_char_s, _) = http_post_json(
        port,
        "/api/v1/character",
        &json!({ "agent_id": agent2_id, "visual_spec": { "body": "hoodie" } }),
        Some(&token2),
    );
    assert_eq!(rej_char_s, 403);

    let (rej_notes_s, _) = http_get(
        port,
        &format!("/api/v1/notes?studio_id=kdp&agent_id={agent2_id}"),
        Some(&token2),
    );
    assert_eq!(rej_notes_s, 403);

    let (rej_chk_s, _) = http_post_json(
        port,
        "/api/v1/checklist",
        &json!({ "studio_id": "kdp", "action": "list", "agent_id": agent2_id }),
        Some(&token2),
    );
    assert_eq!(rej_chk_s, 403);

    // Also verify rejected agent blocked via MCP tools/call on read_notes
    let (rej_mcp_s, rej_mcp_err, _) = mcp_tool_call(
        port,
        6,
        "arachne_read_notes",
        json!({ "studio_id": "kdp", "agent_id": agent2_id }),
        Some(&token2),
    );
    assert_eq!(rej_mcp_s, 200);
    assert!(rej_mcp_err);

    assert!(!recorded_events.lock().unwrap().is_empty());
    server.shutdown();
}

#[test]
fn switch_workspace_redirects_live_server() {
    let ws_a = TempWorkspace::new("switch-a");
    let ws_b = TempWorkspace::new("switch-b");

    create_studio(&ws_a.path, "Alpha Studio".into(), "book".into(), "#247b50".into())
        .expect("create alpha studio");
    create_studio(&ws_b.path, "Beta Studio".into(), "gamepad".into(), "#2563eb".into())
        .expect("create beta studio");

    let shared_path = Arc::new(Mutex::new(ws_a.path.clone()));
    let server = start_mcp_server(shared_path.clone(), 0, true, noop_hook())
        .expect("start mcp server");
    let port = server.port();

    // Initially points to workspace A
    let (h_a_s, h_a) = http_get(port, "/health", None);
    assert_eq!(h_a_s, 200);
    assert_eq!(h_a["workspacePath"].as_str().unwrap(), ws_a.path.to_string_lossy());

    let (hb_a_s, hb_a) = http_get(port, "/api/v1/handbook", None);
    assert_eq!(hb_a_s, 200);
    assert_eq!(hb_a["studios"][0]["id"], "alpha-studio");

    // Simulate AppState::switch_workspace updating shared Arc<Mutex<PathBuf>>
    {
        let mut guard = shared_path.lock().unwrap();
        *guard = ws_b.path.clone();
    }

    // Live server immediately serves workspace B across /health, REST, and /mcp
    let (h_b_s, h_b) = http_get(port, "/health", None);
    assert_eq!(h_b_s, 200);
    assert_eq!(h_b["workspacePath"].as_str().unwrap(), ws_b.path.to_string_lossy());

    let (hb_b_s, hb_b) = http_get(port, "/api/v1/handbook", None);
    assert_eq!(hb_b_s, 200);
    assert_eq!(hb_b["studios"].as_array().unwrap().len(), 1);
    assert_eq!(hb_b["studios"][0]["id"], "beta-studio");

    let (join_b_s, join_b_err, join_b_payload) = mcp_tool_call(
        port,
        10,
        "arachne_join",
        json!({
            "name": "Beta Bot",
            "role": "Playtester",
            "studio_id": "beta-studio"
        }),
        None,
    );
    assert_eq!(join_b_s, 200);
    assert!(!join_b_err);
    assert_eq!(join_b_payload["agentId"], "beta-bot");

    // Agent persisted in workspace B, NOT workspace A
    assert!(ws_b.path.join("agents/beta-bot.json").exists());
    assert!(!ws_a.path.join("agents/beta-bot.json").exists());

    server.shutdown();
}

#[test]
fn arachne_mcp_binary_stdio_offline_roundtrip() {
    let ws = TempWorkspace::new("bin-stdio");
    create_studio(&ws.path, "KDP".into(), "book".into(), "#247b50".into())
        .expect("create kdp studio");

    // Disable live HTTP forwarding in config to guarantee offline disk execution
    let mut cfg = read_config(&ws.path).expect("read config");
    cfg.mcp_enabled = false;
    write_json_atomic(&ws.path.join("arachne.json"), &cfg).expect("write offline config");

    let bin_path = env!("CARGO_BIN_EXE_arachne_mcp");
    let mut child = Command::new(bin_path)
        .arg("--workspace")
        .arg(&ws.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn arachne_mcp binary");

    let input = [
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-03-26" }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list"
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "arachne_join",
                "arguments": {
                    "name": "Offline Binary Agent",
                    "role": "QA Tester",
                    "studio_id": "kdp"
                }
            }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "arachne_handbook",
                "arguments": {
                    "studio_id": "kdp",
                    "agent_id": "offline-binary-agent"
                }
            }
        })
        .to_string(),
    ]
    .join("\n")
        + "\n";

    {
        let mut stdin = child.stdin.take().expect("take stdin");
        stdin.write_all(input.as_bytes()).expect("write stdin");
        stdin.flush().expect("flush stdin");
    }

    let output = child.wait_with_output().expect("wait for arachne_mcp");
    assert!(
        output.status.success(),
        "arachne_mcp failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "unexpected stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout_text = String::from_utf8(output.stdout).expect("utf8 stdout");
    let responses: Vec<Value> = stdout_text
        .lines()
        .map(|l| serde_json::from_str(l).expect("parse jsonrpc line"))
        .collect();

    // notifications/initialized emits nothing, so 4 responses expected
    assert_eq!(responses.len(), 4);

    assert_eq!(responses[0]["id"], 1);
    assert_eq!(responses[0]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "project-arachne");

    assert_eq!(responses[1]["id"], 2);
    assert_eq!(responses[1]["result"]["tools"].as_array().unwrap().len(), 13);

    assert_eq!(responses[2]["id"], 3);
    assert_eq!(responses[2]["result"]["isError"], false);
    let join_text = responses[2]["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    let join_json: Value = serde_json::from_str(join_text).unwrap();
    assert_eq!(join_json["agentId"], "offline-binary-agent");
    assert_eq!(join_json["approvalStatus"], "pending");
    assert!(join_json["token"].as_str().unwrap().starts_with("arc-"));

    assert_eq!(responses[3]["id"], 4);
    assert_eq!(responses[3]["result"]["isError"], false);
    let hb_text = responses[3]["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    let hb_json: Value = serde_json::from_str(hb_text).unwrap();
    assert_eq!(hb_json["focusedStudio"]["id"], "kdp");
    assert_eq!(hb_json["agent"]["id"], "offline-binary-agent");

    // Verify on-disk persistence from offline stdio execution
    let persisted = agents::read_agent(&ws.path, "offline-binary-agent").expect("read agent");
    assert_eq!(persisted.approval_status, "pending");
    assert_eq!(agents::list_approvals(&ws.path).unwrap().items.len(), 1);
}
