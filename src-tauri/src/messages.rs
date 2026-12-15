use crate::models::AgencyMessage;
use crate::workspace::{now_iso, read_room, read_studio, workspace_write_lock};
use chrono::Utc;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static MSG_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_msg_id() -> String {
    let ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let seq = MSG_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("msg-{ns}-{seq}")
}

pub fn extract_mentions(text: &str) -> Vec<String> {
    let mut mentions = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            let valid_boundary = i == 0
                || !(bytes[i - 1].is_ascii_alphanumeric()
                    || bytes[i - 1] == b'_'
                    || bytes[i - 1] == b'-');
            if valid_boundary {
                let start = i + 1;
                let mut end = start;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric()
                        || bytes[end] == b'_'
                        || bytes[end] == b'-')
                {
                    end += 1;
                }
                if end > start {
                    let handle = &text[start..end];
                    if !mentions
                        .iter()
                        .any(|m: &String| m.eq_ignore_ascii_case(handle))
                    {
                        mentions.push(handle.to_string());
                    }
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }
    mentions
}

fn messages_file_path(
    root: &Path,
    studio_id: Option<&str>,
    room_id: Option<&str>,
) -> Result<PathBuf, String> {
    let eff_studio = studio_id.map(str::trim).filter(|s| !s.is_empty());
    let eff_room = room_id.map(str::trim).filter(|s| !s.is_empty());

    match (eff_studio, eff_room) {
        (None, Some(_)) => Err("studio_id is required when room_id is specified".to_string()),
        (None, None) => Ok(root.join("messages.jsonl")),
        (Some(sid), None) => {
            let _ = read_studio(root, sid)?;
            Ok(root.join("studios").join(sid).join("messages.jsonl"))
        }
        (Some(sid), Some(rid)) => {
            let _ = read_studio(root, sid)?;
            let _ = read_room(root, sid, rid)?;
            Ok(root
                .join("studios")
                .join(sid)
                .join("rooms")
                .join(rid)
                .join("messages.jsonl"))
        }
    }
}

fn next_board_seq(path: &Path) -> u64 {
    if !path.exists() {
        return 1;
    }
    let Ok(file) = fs::File::open(path) else {
        return 1;
    };
    let mut max_seq: u64 = 0;
    let mut count: u64 = 0;
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        count += 1;
        if let Ok(msg) = serde_json::from_str::<AgencyMessage>(trimmed) {
            if msg.seq > max_seq {
                max_seq = msg.seq;
            }
        }
    }
    max_seq.max(count) + 1
}

#[allow(clippy::too_many_arguments)]
pub fn post_message(
    root: &Path,
    studio_id: Option<&str>,
    room_id: Option<&str>,
    from_agent_id: String,
    from_name: String,
    from_platform: String,
    to_agent_id: Option<String>,
    reply_to: Option<String>,
    text: String,
) -> Result<AgencyMessage, String> {
    let clean_text = text.trim().to_string();
    if clean_text.is_empty() {
        return Err("Message text cannot be empty".to_string());
    }
    let path = messages_file_path(root, studio_id, room_id)?;
    let mentions = extract_mentions(&clean_text);

    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let seq = next_board_seq(&path);

    let msg = AgencyMessage {
        seq,
        id: next_msg_id(),
        timestamp: now_iso(),
        studio_id: studio_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string()),
        room_id: room_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string()),
        from_agent_id,
        from_name,
        from_platform,
        to_agent_id: to_agent_id.filter(|s| !s.trim().is_empty()),
        reply_to: reply_to.filter(|s| !s.trim().is_empty()),
        mentions,
        text: clean_text,
    };

    let line = serde_json::to_string(&msg)
        .map_err(|e| format!("Failed to serialize agency message: {e}"))?;

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create messages parent dir: {e}"))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("Failed to open messages.jsonl: {e}"))?;
    writeln!(file, "{line}").map_err(|e| format!("Failed to append message: {e}"))?;
    file.sync_all()
        .map_err(|e| format!("Failed to sync messages.jsonl: {e}"))?;

    Ok(msg)
}

pub fn list_messages(
    root: &Path,
    studio_id: Option<&str>,
    room_id: Option<&str>,
    since_id: Option<&str>,
    limit: usize,
) -> Result<Vec<AgencyMessage>, String> {
    let path = messages_file_path(root, studio_id, room_id)?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let file =
        fs::File::open(&path).map_err(|e| format!("Failed to read messages.jsonl: {e}"))?;
    let reader = BufReader::new(file);
    let mut all: Vec<AgencyMessage> = Vec::new();
    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(mut msg) = serde_json::from_str::<AgencyMessage>(trimmed) {
            if msg.seq == 0 {
                msg.seq = (all.len() + 1) as u64;
            }
            all.push(msg);
        }
    }

    if let Some(sid) = since_id.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(pos) = all.iter().position(|m| m.id == sid) {
            all = all.into_iter().skip(pos + 1).collect();
        }
    }

    if limit > 0 && all.len() > limit {
        let skip = all.len() - limit;
        all = all.into_iter().skip(skip).collect();
    }

    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{create_room, create_studio, ensure_workspace_initialized};

    #[test]
    fn extract_mentions_and_agency_messages_roundtrip() {
        assert_eq!(
            extract_mentions(
                "Hey @roblox-codex-impl and @roblox_architect, email test@example.com ignored!"
            ),
            vec!["roblox-codex-impl", "roblox_architect"]
        );

        let tmp = std::env::temp_dir().join(format!(
            "arachne-messages-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        ensure_workspace_initialized(&tmp).unwrap();
        let st = create_studio(&tmp, "Roblox Games".into(), "gamepad".into(), "#2563eb".into())
            .unwrap();
        let rm = create_room(
            &tmp,
            st.studio.id.clone(),
            "Studio Engineering".into(),
            "Luau".into(),
        )
        .unwrap();

        // Central message board (studio_id = None)
        let c1 = post_message(
            &tmp,
            None,
            None,
            "human".into(),
            "You".into(),
            "human".into(),
            None,
            None,
            "@all Kickoff across studios!".into(),
        )
        .unwrap();
        assert_eq!(c1.seq, 1);
        assert_eq!(c1.studio_id, None);
        assert_eq!(c1.mentions, vec!["all"]);
        assert_eq!(list_messages(&tmp, None, None, None, 50).unwrap().len(), 1);

        // Room message board
        let m1 = post_message(
            &tmp,
            Some(&st.studio.id),
            Some(&rm.id),
            "roblox-architect".into(),
            "Roblox Architect".into(),
            "claude-chat".into(),
            Some("roblox-codex-impl".into()),
            None,
            "@roblox-codex-impl Please implement ProcessReceipt idempotency guard.".into(),
        )
        .unwrap();
        assert_eq!(m1.seq, 1);
        assert_eq!(m1.mentions, vec!["roblox-codex-impl"]);

        let m2 = post_message(
            &tmp,
            Some(&st.studio.id),
            Some(&rm.id),
            "roblox-codex-impl".into(),
            "Codex Builder".into(),
            "codex".into(),
            Some("roblox-architect".into()),
            Some(m1.id.clone()),
            "@roblox-architect Done! Added receipt cache + retry backoff.".into(),
        )
        .unwrap();
        assert_eq!(m2.seq, 2);
        assert_eq!(m2.reply_to.as_deref(), Some(m1.id.as_str()));

        let all = list_messages(&tmp, Some(&st.studio.id), Some(&rm.id), None, 50).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].seq, 1);
        assert_eq!(all[1].seq, 2);

        let after_m1 =
            list_messages(&tmp, Some(&st.studio.id), Some(&rm.id), Some(&m1.id), 50).unwrap();
        assert_eq!(after_m1.len(), 1);
        assert_eq!(after_m1[0].id, m2.id);

        let limited = list_messages(&tmp, Some(&st.studio.id), Some(&rm.id), None, 1).unwrap();
        assert_eq!(limited.len(), 1);
        assert_eq!(limited[0].id, m2.id);

        let _ = fs::remove_dir_all(&tmp);
    }
}
