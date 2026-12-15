use project_arachne_lib::mcp_tools::{self, ToolContext};
use project_arachne_lib::workspace;
use serde_json::{json, Value};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn default_workspace_path() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join("Arachne");
    }
    PathBuf::from("Arachne")
}

fn parse_workspace_arg() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--workspace" {
            if let Some(val) = args.next() {
                return PathBuf::from(val);
            }
        } else if let Some(rest) = arg.strip_prefix("--workspace=") {
            return PathBuf::from(rest);
        }
    }
    default_workspace_path()
}

fn read_http_body(stream: &mut TcpStream) -> Option<(u16, Vec<u8>)> {
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];

    let header_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return None,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
        if buf.len() > 64 * 1024 {
            return None;
        }
    };

    let header_text = std::str::from_utf8(&buf[..header_end]).ok()?;
    let mut lines = header_text.split("\r\n");
    let status_line = lines.next()?;
    let status: u16 = status_line.split_whitespace().nth(1)?.parse().ok()?;

    let mut content_len: Option<usize> = None;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().ok();
            }
        }
    }

    let body_start = header_end + 4;
    let mut body = buf[body_start..].to_vec();
    if let Some(cl) = content_len {
        while body.len() < cl {
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => body.extend_from_slice(&chunk[..n]),
            }
        }
        body.truncate(cl);
    } else {
        loop {
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => body.extend_from_slice(&chunk[..n]),
            }
        }
    }
    Some((status, body))
}

fn paths_match(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

fn check_live_gui_mcp(root: &Path, port: u16) -> bool {
    if port == 0 {
        return false;
    }
    let addr: SocketAddr = match format!("127.0.0.1:{port}").parse() {
        Ok(a) => a,
        Err(_) => return false,
    };
    let mut stream = match TcpStream::connect_timeout(&addr, Duration::from_millis(200)) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let req = format!("GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    if stream.write_all(req.as_bytes()).is_err() || stream.flush().is_err() {
        return false;
    }
    let Some((status, body)) = read_http_body(&mut stream) else {
        return false;
    };
    if status != 200 {
        return false;
    }
    let Ok(val) = serde_json::from_slice::<Value>(&body) else {
        return false;
    };
    if val.get("ok") != Some(&Value::Bool(true))
        || val.get("service").and_then(Value::as_str) != Some("project-arachne")
    {
        return false;
    }
    if let Some(ws) = val.get("workspacePath").and_then(Value::as_str) {
        return paths_match(root, Path::new(ws));
    }
    true
}

fn forward_jsonrpc_to_gui(port: u16, msg: &Value) -> Option<Value> {
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

    let body = serde_json::to_string(msg).ok()?;
    let req = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).ok()?;
    stream.flush().ok()?;

    let (status, resp_body) = read_http_body(&mut stream)?;
    if status == 202 || resp_body.is_empty() {
        return None;
    }
    serde_json::from_slice(&resp_body).ok()
}

pub fn run_stdio_loop<R: BufRead, W: Write>(root: &Path, reader: R, mut writer: W) -> io::Result<()> {
    if !root.join("arachne.json").exists() {
        let _ = workspace::ensure_workspace_initialized(root);
    }

    for line_res in reader.lines() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let msg: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err_resp = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                writeln!(writer, "{err_resp}")?;
                writer.flush()?;
                continue;
            }
        };

        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let resp_opt = if method == "tools/call" {
            let port = workspace::read_config(root)
                .map(|c| if c.mcp_enabled { c.mcp_port } else { 0 })
                .unwrap_or(43110);

            if check_live_gui_mcp(root, port) {
                if let Some(forwarded) = forward_jsonrpc_to_gui(port, &msg) {
                    Some(forwarded)
                } else {
                    mcp_tools::handle_jsonrpc_message(root, &msg, &ToolContext::default()).0
                }
            } else {
                mcp_tools::handle_jsonrpc_message(root, &msg, &ToolContext::default()).0
            }
        } else {
            mcp_tools::handle_jsonrpc_message(root, &msg, &ToolContext::default()).0
        };

        if let Some(resp) = resp_opt {
            writeln!(writer, "{resp}")?;
            writer.flush()?;
        }
    }
    Ok(())
}

fn main() {
    let root = parse_workspace_arg();
    let stdin = io::stdin();
    let stdout = io::stdout();
    let reader = BufReader::new(stdin.lock());
    let writer = stdout.lock();
    if let Err(e) = run_stdio_loop(&root, reader, writer) {
        eprintln!("arachne_mcp error: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use project_arachne_lib::workspace::create_studio;
    use std::fs;
    use std::io::Cursor;

    #[test]
    fn stdio_jsonrpc_framing_offline_and_live_forward() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-stdio-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        workspace::ensure_workspace_initialized(&tmp).unwrap();
        create_studio(&tmp, "KDP".into(), "book".into(), "#247b50".into()).unwrap();

        let input = [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}).to_string(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string(),
            json!({"jsonrpc":"2.0","id":2,"method":"ping"}).to_string(),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/list"}).to_string(),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"arachne_join","arguments":{"name":"Stdio Agent","role":"Tester","studio_id":"kdp"}}}).to_string(),
        ]
        .join("\n")
            + "\n";

        let mut out = Vec::new();
        run_stdio_loop(&tmp, Cursor::new(input.as_bytes()), &mut out).unwrap();

        let text = String::from_utf8(out).unwrap();
        let lines: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        // notifications/initialized emits nothing, so 4 response lines
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0]["id"], 1);
        assert_eq!(lines[0]["result"]["serverInfo"]["name"], "project-arachne");
        assert_eq!(lines[1]["id"], 2);
        assert_eq!(lines[2]["id"], 3);
        assert_eq!(lines[2]["result"]["tools"].as_array().unwrap().len(), 13);
        assert_eq!(lines[3]["id"], 4);
        assert_eq!(lines[3]["result"]["isError"], false);

        // Now start a live mcp_server on ephemeral port and configure arachne.json to point to it;
        // verify stdio tools/call forwards to the live server and triggers its EventHook!
        let ws_arc = std::sync::Arc::new(std::sync::Mutex::new(tmp.clone()));
        let hook_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let hits_clone = hook_hits.clone();
        let hook: project_arachne_lib::mcp_server::EventHook = std::sync::Arc::new(move |_| {
            hits_clone.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        });
        let server = project_arachne_lib::mcp_server::start_mcp_server(ws_arc, 0, true, hook).unwrap();
        let mut cfg = workspace::read_config(&tmp).unwrap();
        cfg.mcp_port = server.port();
        cfg.mcp_enabled = true;
        workspace::write_json_atomic(&tmp.join("arachne.json"), &cfg).unwrap();

        let fwd_input = json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "arachne_join",
                "arguments": { "name": "Forwarded Agent", "role": "Helper", "studio_id": "kdp" }
            }
        })
        .to_string()
            + "\n";
        let mut fwd_out = Vec::new();
        run_stdio_loop(&tmp, Cursor::new(fwd_input.as_bytes()), &mut fwd_out).unwrap();
        let fwd_resp: Value = serde_json::from_str(std::str::from_utf8(&fwd_out).unwrap().trim()).unwrap();
        assert_eq!(fwd_resp["id"], 5);
        assert_eq!(fwd_resp["result"]["isError"], false);
        assert!(hook_hits.load(std::sync::atomic::Ordering::Relaxed) >= 1);

        server.shutdown();
        let _ = fs::remove_dir_all(&tmp);
    }
}
