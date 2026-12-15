use crate::agents;
use crate::mcp_tools::{self, ToolContext};
use crate::models::{McpStatus, WorkspaceEvent};
use crate::workspace::now_iso;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub const MAX_BODY_BYTES: usize = 2 * 1024 * 1024; // 2 MiB
const MAX_HEADER_BYTES: usize = 64 * 1024;

pub type EventHook = Arc<dyn Fn(WorkspaceEvent) + Send + Sync>;

static SSE_SEQ: AtomicU64 = AtomicU64::new(1);

type SseClients = Arc<Mutex<HashMap<String, Arc<Mutex<TcpStream>>>>>;

#[derive(Clone)]
pub struct McpServerHandle {
    enabled: bool,
    running: Arc<AtomicBool>,
    shutdown_flag: Arc<AtomicBool>,
    port: u16,
    started_at: Option<String>,
    sse_clients: SseClients,
}

impl McpServerHandle {
    pub fn disabled(port: u16) -> Self {
        Self {
            enabled: false,
            running: Arc::new(AtomicBool::new(false)),
            shutdown_flag: Arc::new(AtomicBool::new(true)),
            port,
            started_at: None,
            sse_clients: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn status(&self) -> McpStatus {
        let active_sse = self.sse_clients.lock().map(|m| m.len()).unwrap_or(0);
        let url = format!("http://127.0.0.1:{}", self.port);
        McpStatus {
            enabled: self.enabled,
            running: self.running.load(Ordering::Relaxed),
            port: self.port,
            mcp_url: format!("{url}/mcp"),
            sse_url: format!("{url}/sse"),
            rest_url: format!("{url}/api/v1"),
            url,
            started_at: self.started_at.clone(),
            active_sse_clients: active_sse,
        }
    }

    pub fn shutdown(&self) {
        self.shutdown_flag.store(true, Ordering::Relaxed);
        self.running.store(false, Ordering::Relaxed);
        let _ = TcpStream::connect_timeout(
            &format!("127.0.0.1:{}", self.port).parse().unwrap(),
            Duration::from_millis(200),
        );
    }
}

pub fn start_mcp_server(
    workspace_path: Arc<Mutex<PathBuf>>,
    preferred_port: u16,
    enabled: bool,
    event_hook: EventHook,
) -> Result<McpServerHandle, String> {
    if !enabled {
        return Ok(McpServerHandle::disabled(preferred_port));
    }

    let listener = match TcpListener::bind(("127.0.0.1", preferred_port)) {
        Ok(l) => l,
        Err(_) if preferred_port != 0 => TcpListener::bind(("127.0.0.1", 0))
            .map_err(|e| format!("Failed to bind fallback MCP port: {e}"))?,
        Err(e) => return Err(format!("Failed to bind MCP port {preferred_port}: {e}")),
    };

    let bound_port = listener
        .local_addr()
        .map_err(|e| format!("Failed to inspect MCP local_addr: {e}"))?
        .port();

    let started_at = Some(now_iso());
    let running = Arc::new(AtomicBool::new(true));
    let shutdown_flag = Arc::new(AtomicBool::new(false));
    let sse_clients: SseClients = Arc::new(Mutex::new(HashMap::new()));

    let handle = McpServerHandle {
        enabled: true,
        running: running.clone(),
        shutdown_flag: shutdown_flag.clone(),
        port: bound_port,
        started_at,
        sse_clients: sse_clients.clone(),
    };

    // Keepalive & dead SSE client reaper thread
    {
        let clients_ref = sse_clients.clone();
        let stop_ref = shutdown_flag.clone();
        thread::spawn(move || {
            while !stop_ref.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_secs(15));
                if stop_ref.load(Ordering::Relaxed) {
                    break;
                }
                let snapshot: Vec<(String, Arc<Mutex<TcpStream>>)> = clients_ref
                    .lock()
                    .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();
                let mut dead = Vec::new();
                for (id, stream_arc) in snapshot {
                    if let Ok(mut st) = stream_arc.lock() {
                        if st.write_all(b": keepalive\n\n").is_err() || st.flush().is_err() {
                            dead.push(id);
                        }
                    } else {
                        dead.push(id);
                    }
                }
                if !dead.is_empty() {
                    if let Ok(mut map) = clients_ref.lock() {
                        for id in dead {
                            map.remove(&id);
                        }
                    }
                }
            }
        });
    }

    // Main blocking accept loop (0% idle CPU)
    thread::spawn(move || {
        for conn in listener.incoming() {
            if shutdown_flag.load(Ordering::Relaxed) {
                break;
            }
            match conn {
                Ok(stream) => {
                    let ws = workspace_path.clone();
                    let hook = event_hook.clone();
                    let clients = sse_clients.clone();
                    thread::spawn(move || {
                        handle_connection(stream, ws, hook, clients);
                    });
                }
                Err(_) => {
                    if shutdown_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(25));
                }
            }
        }
        running.store(false, Ordering::Relaxed);
    });

    Ok(handle)
}

struct HttpRequest {
    method: String,
    path: String,
    query: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

enum ReadRequestError {
    Closed,
    BadRequest(String),
    PayloadTooLarge,
}

fn read_http_request(stream: &mut TcpStream) -> Result<HttpRequest, ReadRequestError> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];

    let header_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if buf.len() > MAX_HEADER_BYTES {
            return Err(ReadRequestError::BadRequest(
                "HTTP headers exceed maximum size".to_string(),
            ));
        }
        match stream.read(&mut chunk) {
            Ok(0) => {
                if buf.is_empty() {
                    return Err(ReadRequestError::Closed);
                }
                return Err(ReadRequestError::BadRequest(
                    "Unexpected EOF while reading headers".to_string(),
                ));
            }
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e) => {
                return Err(ReadRequestError::BadRequest(format!(
                    "Failed reading request: {e}"
                )))
            }
        }
    };

    let header_bytes = &buf[..header_end];
    let header_text = std::str::from_utf8(header_bytes)
        .map_err(|_| ReadRequestError::BadRequest("Invalid UTF-8 in HTTP headers".to_string()))?;

    let mut lines = header_text.split("\r\n");
    let request_line = lines
        .next()
        .ok_or_else(|| ReadRequestError::BadRequest("Empty HTTP request".to_string()))?;
    let mut parts = request_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| ReadRequestError::BadRequest("Missing HTTP method".to_string()))?
        .to_uppercase();
    let target = parts
        .next()
        .ok_or_else(|| ReadRequestError::BadRequest("Missing HTTP target".to_string()))?;

    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.to_string(), String::new()),
    };

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let body_start = header_end + 4;
    let mut body = Vec::new();

    if let Some(te) = headers.get("transfer-encoding") {
        if te.to_ascii_lowercase().contains("chunked") {
            // Drain any remaining bytes up to MAX_BODY_BYTES for chunked body
            let mut raw_chunked = buf[body_start..].to_vec();
            body = read_chunked_body(stream, &mut raw_chunked)?;
            return Ok(HttpRequest {
                method,
                path,
                query,
                headers,
                body,
            });
        }
    }

    if let Some(cl_str) = headers.get("content-length") {
        let content_len: usize = cl_str
            .parse()
            .map_err(|_| ReadRequestError::BadRequest("Invalid Content-Length".to_string()))?;
        if content_len > MAX_BODY_BYTES {
            return Err(ReadRequestError::PayloadTooLarge);
        }
        body.extend_from_slice(&buf[body_start..]);
        if body.len() > content_len {
            body.truncate(content_len);
        }
        while body.len() < content_len {
            let remaining = content_len - body.len();
            let to_read = remaining.min(chunk.len());
            match stream.read(&mut chunk[..to_read]) {
                Ok(0) => {
                    return Err(ReadRequestError::BadRequest(
                        "Unexpected EOF before Content-Length satisfied".to_string(),
                    ))
                }
                Ok(n) => body.extend_from_slice(&chunk[..n]),
                Err(e) => {
                    return Err(ReadRequestError::BadRequest(format!(
                        "Failed reading request body: {e}"
                    )))
                }
            }
        }
    }

    Ok(HttpRequest {
        method,
        path,
        query,
        headers,
        body,
    })
}

fn read_chunked_body(
    stream: &mut TcpStream,
    buf: &mut Vec<u8>,
) -> Result<Vec<u8>, ReadRequestError> {
    let mut out = Vec::new();
    let mut tmp = [0u8; 4096];
    let mut cursor = 0usize;

    loop {
        while !buf[cursor..].windows(2).any(|w| w == b"\r\n") {
            match stream.read(&mut tmp) {
                Ok(0) => {
                    return Err(ReadRequestError::BadRequest(
                        "Unexpected EOF in chunked body".to_string(),
                    ))
                }
                Ok(n) => {
                    if buf.len() + n > MAX_BODY_BYTES + 65536 {
                        return Err(ReadRequestError::PayloadTooLarge);
                    }
                    buf.extend_from_slice(&tmp[..n]);
                }
                Err(e) => {
                    return Err(ReadRequestError::BadRequest(format!(
                        "Chunk read error: {e}"
                    )))
                }
            }
        }

        let rel_crlf = buf[cursor..]
            .windows(2)
            .position(|w| w == b"\r\n")
            .unwrap();
        let size_line = std::str::from_utf8(&buf[cursor..cursor + rel_crlf])
            .map_err(|_| ReadRequestError::BadRequest("Invalid chunk size".to_string()))?;
        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        let chunk_size = usize::from_str_radix(size_hex, 16)
            .map_err(|_| ReadRequestError::BadRequest("Invalid hex chunk size".to_string()))?;
        cursor += rel_crlf + 2;

        if chunk_size == 0 {
            break;
        }
        if out.len() + chunk_size > MAX_BODY_BYTES {
            return Err(ReadRequestError::PayloadTooLarge);
        }

        while buf.len() - cursor < chunk_size + 2 {
            match stream.read(&mut tmp) {
                Ok(0) => {
                    return Err(ReadRequestError::BadRequest(
                        "Unexpected EOF in chunk payload".to_string(),
                    ))
                }
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
                Err(e) => {
                    return Err(ReadRequestError::BadRequest(format!(
                        "Chunk payload read error: {e}"
                    )))
                }
            }
        }

        out.extend_from_slice(&buf[cursor..cursor + chunk_size]);
        cursor += chunk_size + 2; // skip data + \r\n
    }

    Ok(out)
}

fn cors_origin(headers: &HashMap<String, String>) -> Option<&str> {
    let origin = headers.get("origin")?.trim();
    if origin == "null"
        || origin.starts_with("http://localhost")
        || origin.starts_with("https://localhost")
        || origin.starts_with("http://127.0.0.1")
        || origin.starts_with("https://127.0.0.1")
    {
        Some(origin)
    } else {
        None
    }
}

fn status_reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        _ => "OK",
    }
}

fn write_http_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: Option<&str>,
    body: &[u8],
    cors_origin_val: Option<&str>,
    extra_headers: &[(&str, &str)],
) {
    let mut head = format!(
        "HTTP/1.1 {status} {}\r\nContent-Length: {}\r\nConnection: close\r\nVary: Origin\r\n",
        status_reason(status),
        body.len()
    );
    if let Some(ct) = content_type {
        head.push_str(&format!("Content-Type: {ct}\r\n"));
    }
    if let Some(origin) = cors_origin_val {
        head.push_str(&format!("Access-Control-Allow-Origin: {origin}\r\n"));
        head.push_str("Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n");
        head.push_str(
            "Access-Control-Allow-Headers: Content-Type, Authorization, Mcp-Session-Id\r\n",
        );
    }
    for (k, v) in extra_headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");

    let _ = stream.write_all(head.as_bytes());
    if !body.is_empty() {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

fn write_json_response(
    stream: &mut TcpStream,
    status: u16,
    value: &Value,
    cors_origin_val: Option<&str>,
) {
    let bytes = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    write_http_response(
        stream,
        status,
        Some("application/json; charset=utf-8"),
        &bytes,
        cors_origin_val,
        &[],
    );
}

fn percent_decode(input: &str) -> String {
    let mut out = Vec::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(hi), Some(lo)) = (
                    (bytes[i + 1] as char).to_digit(16),
                    (bytes[i + 2] as char).to_digit(16),
                ) {
                    out.push(((hi << 4) | lo) as u8);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn parse_query_params(query: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((a, b)) => (percent_decode(a), percent_decode(b)),
            None => (percent_decode(pair), String::new()),
        };
        if !k.is_empty() {
            map.insert(k, v);
        }
    }
    map
}

fn extract_bearer_token(headers: &HashMap<String, String>) -> Option<String> {
    let auth = headers.get("authorization")?;
    let trimmed = auth.trim();
    if let Some(rest) = trimmed
        .strip_prefix("Bearer ")
        .or_else(|| trimmed.strip_prefix("bearer "))
    {
        let tok = rest.trim();
        if !tok.is_empty() {
            return Some(tok.to_string());
        }
    }
    None
}

fn emit_events(hook: &EventHook, events: Vec<WorkspaceEvent>) {
    for evt in events {
        hook(evt);
    }
}

fn handle_connection(
    mut stream: TcpStream,
    workspace_path: Arc<Mutex<PathBuf>>,
    event_hook: EventHook,
    sse_clients: SseClients,
) {
    let req = match read_http_request(&mut stream) {
        Ok(r) => r,
        Err(ReadRequestError::Closed) => return,
        Err(ReadRequestError::PayloadTooLarge) => {
            write_json_response(
                &mut stream,
                413,
                &json!({ "error": "Payload too large (max 2 MiB)" }),
                None,
            );
            return;
        }
        Err(ReadRequestError::BadRequest(msg)) => {
            write_json_response(&mut stream, 400, &json!({ "error": msg }), None);
            return;
        }
    };

    let origin = cors_origin(&req.headers).map(|s| s.to_string());
    let origin_ref = origin.as_deref();

    if req.method == "OPTIONS" {
        let allow_origin = origin_ref.unwrap_or("http://127.0.0.1");
        write_http_response(&mut stream, 204, None, b"", Some(allow_origin), &[]);
        return;
    }

    let root = match workspace_path.lock() {
        Ok(g) => g.clone(),
        Err(_) => {
            write_json_response(
                &mut stream,
                500,
                &json!({ "error": "Workspace lock poisoned" }),
                origin_ref,
            );
            return;
        }
    };

    let bearer = extract_bearer_token(&req.headers);

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/health") => {
            write_json_response(
                &mut stream,
                200,
                &json!({
                    "ok": true,
                    "service": "project-arachne",
                    "workspacePath": root.to_string_lossy()
                }),
                origin_ref,
            );
        }

        ("POST", "/mcp") => {
            let msg: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(e) => {
                    write_json_response(
                        &mut stream,
                        400,
                        &json!({
                            "jsonrpc": "2.0",
                            "id": null,
                            "error": { "code": -32700, "message": format!("Parse error: {e}") }
                        }),
                        origin_ref,
                    );
                    return;
                }
            };
            let ctx = ToolContext {
                bearer_token: bearer,
                require_token: false,
            };
            let (resp_opt, events) = mcp_tools::handle_jsonrpc_message(&root, &msg, &ctx);
            emit_events(&event_hook, events);
            match resp_opt {
                None => {
                    write_http_response(&mut stream, 202, None, b"", origin_ref, &[]);
                }
                Some(resp) => {
                    write_json_response(&mut stream, 200, &resp, origin_ref);
                }
            }
        }

        ("GET", "/mcp") | ("GET", "/sse") => {
            let _ = stream.set_read_timeout(None);
            let session_id = format!("sse-{}", SSE_SEQ.fetch_add(1, Ordering::Relaxed));
            let mut head = String::from(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n",
            );
            if let Some(o) = origin_ref {
                head.push_str(&format!("Access-Control-Allow-Origin: {o}\r\n"));
            }
            head.push_str("\r\n");
            let init_evt = format!("event: endpoint\ndata: /messages?sessionId={session_id}\n\n");

            if stream.write_all(head.as_bytes()).is_err()
                || stream.write_all(init_evt.as_bytes()).is_err()
                || stream.flush().is_err()
            {
                return;
            }
            if let Ok(mut map) = sse_clients.lock() {
                map.insert(session_id, Arc::new(Mutex::new(stream)));
            }
        }

        ("POST", "/messages") => {
            let params = parse_query_params(&req.query);
            let session_id = params.get("sessionId").cloned();
            let msg: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(e) => {
                    write_json_response(
                        &mut stream,
                        400,
                        &json!({
                            "jsonrpc": "2.0",
                            "id": null,
                            "error": { "code": -32700, "message": format!("Parse error: {e}") }
                        }),
                        origin_ref,
                    );
                    return;
                }
            };
            let ctx = ToolContext {
                bearer_token: bearer,
                require_token: false,
            };
            let (resp_opt, events) = mcp_tools::handle_jsonrpc_message(&root, &msg, &ctx);
            emit_events(&event_hook, events);

            let Some(resp) = resp_opt else {
                write_http_response(&mut stream, 202, None, b"", origin_ref, &[]);
                return;
            };

            if let Some(sid) = session_id {
                let target_opt = sse_clients
                    .lock()
                    .ok()
                    .and_then(|m| m.get(&sid).cloned());
                if let Some(sse_arc) = target_opt {
                    let payload = format!("event: message\ndata: {}\n\n", resp);
                    let pushed = sse_arc
                        .lock()
                        .map(|mut s| s.write_all(payload.as_bytes()).is_ok() && s.flush().is_ok())
                        .unwrap_or(false);
                    if pushed {
                        write_http_response(&mut stream, 202, None, b"", origin_ref, &[]);
                        return;
                    } else if let Ok(mut map) = sse_clients.lock() {
                        map.remove(&sid);
                    }
                }
            }

            write_json_response(&mut stream, 200, &resp, origin_ref);
        }

        // REST Fallback: 12 routes under /api/v1/*
        ("GET", "/api/v1/handbook") => {
            let params = parse_query_params(&req.query);
            let mut args = json!({});
            if let Some(s) = params.get("studio_id").or_else(|| params.get("studioId")) {
                args["studio_id"] = json!(s);
            }
            if let Some(a) = params.get("agent_id").or_else(|| params.get("agentId")) {
                args["agent_id"] = json!(a);
            }
            run_rest_tool(
                &mut stream,
                &root,
                "arachne_handbook",
                &args,
                bearer,
                false,
                origin_ref,
                &event_hook,
            );
        }

        ("POST", "/api/v1/join") => {
            handle_rest_post(
                &mut stream,
                &root,
                "arachne_join",
                &req.body,
                bearer,
                false,
                origin_ref,
                &event_hook,
            );
        }
        ("POST", "/api/v1/character") => {
            handle_rest_post(
                &mut stream,
                &root,
                "arachne_set_character",
                &req.body,
                bearer,
                true,
                origin_ref,
                &event_hook,
            );
        }
        ("POST", "/api/v1/heartbeat") => {
            handle_rest_post(
                &mut stream,
                &root,
                "arachne_heartbeat",
                &req.body,
                bearer,
                true,
                origin_ref,
                &event_hook,
            );
        }
        ("POST", "/api/v1/state") => {
            handle_rest_post(
                &mut stream,
                &root,
                "arachne_set_state",
                &req.body,
                bearer,
                true,
                origin_ref,
                &event_hook,
            );
        }
        ("GET", "/api/v1/notes") => {
            let params = parse_query_params(&req.query);
            let mut args = json!({});
            for (qk, tk) in [
                ("studio_id", "studio_id"),
                ("studioId", "studio_id"),
                ("room_id", "room_id"),
                ("roomId", "room_id"),
                ("scope", "scope"),
                ("filename", "filename"),
                ("agent_id", "agent_id"),
                ("agentId", "agent_id"),
            ] {
                if let Some(v) = params.get(qk) {
                    args[tk] = json!(v);
                }
            }
            run_rest_tool(
                &mut stream,
                &root,
                "arachne_read_notes",
                &args,
                bearer,
                false,
                origin_ref,
                &event_hook,
            );
        }
        ("POST", "/api/v1/notes") => {
            handle_rest_post(
                &mut stream,
                &root,
                "arachne_write_note",
                &req.body,
                bearer,
                true,
                origin_ref,
                &event_hook,
            );
        }
        ("POST", "/api/v1/canvas/pin") => {
            handle_rest_post(
                &mut stream,
                &root,
                "arachne_pin_canvas",
                &req.body,
                bearer,
                true,
                origin_ref,
                &event_hook,
            );
        }
        ("POST", "/api/v1/showcase/pin") => {
            handle_rest_post(
                &mut stream,
                &root,
                "arachne_pin_showcase",
                &req.body,
                bearer,
                true,
                origin_ref,
                &event_hook,
            );
        }
        ("POST", "/api/v1/checklist") => {
            handle_rest_post(
                &mut stream,
                &root,
                "arachne_checklist",
                &req.body,
                bearer,
                true,
                origin_ref,
                &event_hook,
            );
        }
        ("POST", "/api/v1/approvals/request") => {
            handle_rest_post(
                &mut stream,
                &root,
                "arachne_request_approval",
                &req.body,
                bearer,
                true,
                origin_ref,
                &event_hook,
            );
        }
        ("GET", "/api/v1/messages") => {
            let params = parse_query_params(&req.query);
            let mut args = serde_json::Map::new();
            if let Some(s) = params.get("studio_id").or_else(|| params.get("studioId")) {
                args.insert("studio_id".to_string(), Value::String(s.clone()));
            }
            if let Some(r) = params.get("room_id").or_else(|| params.get("roomId")) {
                args.insert("room_id".to_string(), Value::String(r.clone()));
            }
            if let Some(sid) = params.get("since_id").or_else(|| params.get("sinceId")) {
                args.insert("since_id".to_string(), Value::String(sid.clone()));
            }
            if let Some(lim) = params.get("limit").and_then(|v| v.parse::<u64>().ok()) {
                args.insert("limit".to_string(), Value::Number(lim.into()));
            }
            let ctx = ToolContext {
                bearer_token: bearer,
                require_token: false,
            };
            let outcome = mcp_tools::dispatch_tool(
                &root,
                "arachne_read_messages",
                &Value::Object(args),
                &ctx,
            );
            write_json_response(&mut stream, outcome.http_status, &outcome.payload, origin_ref);
        }
        ("POST", "/api/v1/messages") => {
            handle_rest_post(
                &mut stream,
                &root,
                "arachne_post_message",
                &req.body,
                bearer,
                true,
                origin_ref,
                &event_hook,
            );
        }
        ("GET", p) if p.starts_with("/api/v1/approvals/") => {
            let approval_id = p.trim_start_matches("/api/v1/approvals/");
            if approval_id.is_empty() || approval_id.contains('/') {
                write_json_response(
                    &mut stream,
                    400,
                    &json!({ "error": "Invalid approval id" }),
                    origin_ref,
                );
                return;
            }
            match agents::get_approval(&root, approval_id) {
                Ok(item) => {
                    if let Ok(agent) = agents::read_agent(&root, &item.agent_id) {
                        if let Err((code, msg)) =
                            agents::check_agent_token(&agent, bearer.as_deref(), false)
                        {
                            write_json_response(
                                &mut stream,
                                code,
                                &json!({ "error": msg, "status": code }),
                                origin_ref,
                            );
                            return;
                        }
                    }
                    let val = serde_json::to_value(&item).unwrap_or(json!({}));
                    write_json_response(&mut stream, 200, &val, origin_ref);
                }
                Err(msg) => {
                    write_json_response(
                        &mut stream,
                        404,
                        &json!({ "error": msg, "status": 404 }),
                        origin_ref,
                    );
                }
            }
        }

        _ => {
            write_json_response(
                &mut stream,
                404,
                &json!({ "error": format!("Route not found: {} {}", req.method, req.path) }),
                origin_ref,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_rest_post(
    stream: &mut TcpStream,
    root: &PathBuf,
    tool_name: &str,
    body: &[u8],
    bearer: Option<String>,
    require_token: bool,
    origin: Option<&str>,
    event_hook: &EventHook,
) {
    let args: Value = if body.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(body) {
            Ok(v) => v,
            Err(e) => {
                write_json_response(
                    stream,
                    400,
                    &json!({ "error": format!("Invalid JSON body: {e}") }),
                    origin,
                );
                return;
            }
        }
    };
    run_rest_tool(
        stream,
        root,
        tool_name,
        &args,
        bearer,
        require_token,
        origin,
        event_hook,
    );
}

#[allow(clippy::too_many_arguments)]
fn run_rest_tool(
    stream: &mut TcpStream,
    root: &PathBuf,
    tool_name: &str,
    args: &Value,
    bearer: Option<String>,
    require_token: bool,
    origin: Option<&str>,
    event_hook: &EventHook,
) {
    let ctx = ToolContext {
        bearer_token: bearer,
        require_token,
    };
    let outcome = mcp_tools::dispatch_tool(root, tool_name, args, &ctx);
    emit_events(event_hook, outcome.events);
    write_json_response(stream, outcome.http_status, &outcome.payload, origin);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{create_room, create_studio, ensure_workspace_initialized};
    use chrono::Utc;
    use std::fs;

    fn http_exchange(port: u16, raw_req: &[u8]) -> (u16, String, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        stream.write_all(raw_req).unwrap();
        stream.flush().unwrap();

        let mut resp = Vec::new();
        stream.read_to_end(&mut resp).unwrap();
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

    fn http_post_json(
        port: u16,
        path: &str,
        body: &Value,
        bearer: Option<&str>,
    ) -> (u16, Value) {
        let body_str = serde_json::to_string(body).unwrap();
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
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{auth_hdr}\r\n"
        );
        let (status, _, resp_body) = http_exchange(port, req.as_bytes());
        let json_val = serde_json::from_str(&resp_body).unwrap_or(Value::String(resp_body));
        (status, json_val)
    }

    #[test]
    fn http_mcp_cors_413_rest_and_approval_gates() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-http-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        ensure_workspace_initialized(&tmp).unwrap();
        let st = create_studio(&tmp, "KDP".into(), "book".into(), "#247b50".into()).unwrap();
        let rm = create_room(&tmp, st.studio.id.clone(), "QA".into(), "".into()).unwrap();

        let ws_arc = Arc::new(Mutex::new(tmp.clone()));
        let recorded_events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let rec_clone = recorded_events.clone();
        let hook: EventHook = Arc::new(move |evt| {
            let label = match evt {
                WorkspaceEvent::AgentsChanged => "agents",
                WorkspaceEvent::ApprovalsChanged => "approvals",
                WorkspaceEvent::WorkspaceChanged => "workspace",
                WorkspaceEvent::ActivityAdded(_) => "activity",
                WorkspaceEvent::MessagesChanged(_) => "messages",
            };
            rec_clone.lock().unwrap().push(label.to_string());
        });

        let server = start_mcp_server(ws_arc, 0, true, hook).expect("start server");
        let port = server.port();

        // 1. GET /health
        let (hs, hbody) = http_get(port, "/health", None);
        assert_eq!(hs, 200);
        assert_eq!(hbody["ok"], true);

        // 2. OPTIONS CORS preflight
        let cors_req = format!(
            "OPTIONS /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://localhost:1420\r\n\r\n"
        );
        let (cs, chead, _) = http_exchange(port, cors_req.as_bytes());
        assert_eq!(cs, 204);
        assert!(chead.contains("Access-Control-Allow-Origin: http://localhost:1420"));

        // 3. 413 Payload Too Large (> 2 MiB)
        let big_hdr = format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {}\r\n\r\n",
            MAX_BODY_BYTES + 1
        );
        let (bs, _, _) = http_exchange(port, big_hdr.as_bytes());
        assert_eq!(bs, 413);

        // 4. MCP initialize + notifications/initialized (202) + tools/list
        let (is, init_resp) = http_post_json(
            port,
            "/mcp",
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } }),
            None,
        );
        assert_eq!(is, 200);
        assert_eq!(init_resp["result"]["serverInfo"]["name"], "project-arachne");

        let (ns, notif_resp) = http_post_json(
            port,
            "/mcp",
            &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            None,
        );
        assert_eq!(ns, 202);
        assert_eq!(notif_resp, Value::Null);

        let (ls, list_resp) = http_post_json(
            port,
            "/mcp",
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
            None,
        );
        assert_eq!(ls, 200);
        assert_eq!(list_resp["result"]["tools"].as_array().unwrap().len(), 13);

        // 5. MCP tools/call arachne_join
        let (js, join_resp) = http_post_json(
            port,
            "/mcp",
            &json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "arachne_join",
                    "arguments": {
                        "name": "Claude Reviewer",
                        "role": "Continuity QA",
                        "studio_id": "kdp",
                        "room_id": rm.id
                    }
                }
            }),
            None,
        );
        assert_eq!(js, 200);
        assert_eq!(join_resp["result"]["isError"], false);
        let join_data: Value =
            serde_json::from_str(join_resp["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        let agent_id = join_data["agentId"].as_str().unwrap().to_string();
        let apr_id = join_data["approvalId"].as_str().unwrap().to_string();
        let token = join_data["token"].as_str().unwrap().to_string();

        // 6. Pending agent blocked via MCP tools/call (isError: true) and REST (403)
        let (m_block_s, m_block_r) = http_post_json(
            port,
            "/mcp",
            &json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": {
                    "name": "arachne_write_note",
                    "arguments": {
                        "agent_id": agent_id,
                        "studio_id": "kdp",
                        "filename": "blocked.md",
                        "content": "nope"
                    }
                }
            }),
            None,
        );
        assert_eq!(m_block_s, 200);
        assert_eq!(m_block_r["result"]["isError"], true);

        let (r_block_s, _) = http_post_json(
            port,
            "/api/v1/notes",
            &json!({
                "agent_id": agent_id,
                "studio_id": "kdp",
                "filename": "blocked.md",
                "content": "nope"
            }),
            Some(&token),
        );
        assert_eq!(r_block_s, 403);

        // 7. REST GET /api/v1/approvals/{id} & REST handbook
        let (as_code, apr_body) =
            http_get(port, &format!("/api/v1/approvals/{apr_id}"), Some(&token));
        assert_eq!(as_code, 200);
        assert_eq!(apr_body["status"], "pending");

        let (hb_s, hb_body) = http_get(port, "/api/v1/handbook?studio_id=kdp", None);
        assert_eq!(hb_s, 200);
        assert_eq!(hb_body["focusedStudio"]["id"], "kdp");

        // 8. Approve agent, then exercise all remaining REST endpoints with Bearer token
        agents::decide_approval(&tmp, &apr_id, "approved", None).unwrap();

        let (c_s, _) = http_post_json(
            port,
            "/api/v1/character",
            &json!({ "agent_id": agent_id, "visual_spec": { "body": "robe", "prop": "book" } }),
            Some(&token),
        );
        assert_eq!(c_s, 200);

        let (beat_s, beat_b) = http_post_json(
            port,
            "/api/v1/heartbeat",
            &json!({ "agent_id": agent_id }),
            Some(&token),
        );
        assert_eq!(beat_s, 200);
        assert_eq!(beat_b["approvalStatus"], "approved");

        let (st_s, _) = http_post_json(
            port,
            "/api/v1/state",
            &json!({ "agent_id": agent_id, "state": "working", "status_line": "Editing" }),
            Some(&token),
        );
        assert_eq!(st_s, 200);

        let (wn_s, _) = http_post_json(
            port,
            "/api/v1/notes",
            &json!({ "agent_id": agent_id, "studio_id": "kdp", "filename": "live.md", "content": "# Live" }),
            Some(&token),
        );
        assert_eq!(wn_s, 200);

        let (rn_s, rn_b) = http_get(port, "/api/v1/notes?studio_id=kdp&filename=live.md", None);
        assert_eq!(rn_s, 200);
        assert_eq!(rn_b["content"], "# Live");

        let (pin_s, _) = http_post_json(
            port,
            "/api/v1/canvas/pin",
            &json!({ "agent_id": agent_id, "studio_id": "kdp", "room_id": rm.id, "type": "text", "text": "Hi" }),
            Some(&token),
        );
        assert_eq!(pin_s, 200);

        let (sh_s, _) = http_post_json(
            port,
            "/api/v1/showcase/pin",
            &json!({ "agent_id": agent_id, "studio_id": "kdp", "title": "Deck", "kind": "markdown", "summary": "Ready" }),
            Some(&token),
        );
        assert_eq!(sh_s, 200);

        let (chk_s, _) = http_post_json(
            port,
            "/api/v1/checklist",
            &json!({ "studio_id": "kdp", "action": "list" }),
            Some(&token),
        );
        assert_eq!(chk_s, 200);

        let (req_s, req_b) = http_post_json(
            port,
            "/api/v1/approvals/request",
            &json!({ "agent_id": agent_id, "action_title": "Upload", "summary": "Upload paperback" }),
            Some(&token),
        );
        assert_eq!(req_s, 200);
        let action_apr_id = req_b["approvalId"].as_str().unwrap().to_string();

        // Reject agent join and verify 403 gate
        agents::decide_approval(&tmp, &apr_id, "rejected", Some("No thanks".into())).unwrap();
        let (rej_s, _) = http_post_json(
            port,
            "/api/v1/heartbeat",
            &json!({ "agent_id": agent_id }),
            Some(&token),
        );
        assert_eq!(rej_s, 403);

        // Verify action approval still readable
        let (apr2_s, apr2_b) =
            http_get(port, &format!("/api/v1/approvals/{action_apr_id}"), Some(&token));
        assert_eq!(apr2_s, 200);
        assert_eq!(apr2_b["status"], "pending");

        // Missing token on REST mutating endpoint -> 401
        let (unauth_s, _) = http_post_json(
            port,
            "/api/v1/join",
            &json!({ "name": "Second", "role": "Helper" }),
            None,
        );
        assert_eq!(unauth_s, 200); // join is public
        let (unauth_state_s, _) = http_post_json(
            port,
            "/api/v1/state",
            &json!({ "agent_id": "second", "state": "idle", "status_line": "hi" }),
            None,
        );
        assert_eq!(unauth_state_s, 403); // pending check runs before/with token

        assert!(!recorded_events.lock().unwrap().is_empty());

        // 9. SSE /sse + POST /messages?sessionId=...
        {
            let mut sse_stream = TcpStream::connect(("127.0.0.1", port)).expect("connect sse");
            sse_stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let sse_req = format!(
                "GET /sse HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:1420\r\n\r\n"
            );
            sse_stream.write_all(sse_req.as_bytes()).unwrap();
            sse_stream.flush().unwrap();

            let mut buf = [0u8; 2048];
            let mut sse_text = String::new();
            for _ in 0..10 {
                let n = sse_stream.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    break;
                }
                sse_text.push_str(&String::from_utf8_lossy(&buf[..n]));
                if sse_text.contains("data: /messages?sessionId=") {
                    break;
                }
            }
            assert!(sse_text.contains("event: endpoint"));
            let endpoint_line = sse_text
                .lines()
                .find(|l| l.starts_with("data: /messages?sessionId="))
                .expect("endpoint data line");
            let msg_path = endpoint_line.trim_start_matches("data: ").trim().to_string();
            assert_eq!(server.status().active_sse_clients, 1);

            let (post_s, _) = http_post_json(
                port,
                &msg_path,
                &json!({ "jsonrpc": "2.0", "id": 99, "method": "ping" }),
                None,
            );
            assert_eq!(post_s, 202);

            let mut msg_buf = [0u8; 2048];
            let n = sse_stream.read(&mut msg_buf).unwrap();
            let evt_text = String::from_utf8_lossy(&msg_buf[..n]).to_string();
            assert!(evt_text.contains("event: message"));
            assert!(evt_text.contains("\"id\":99"));
        }

        server.shutdown();
        let _ = fs::remove_dir_all(&tmp);
    }
}
