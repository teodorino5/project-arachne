use crate::models::{ActivityActor, ActivityEvent};
use chrono::{DateTime, FixedOffset, Utc};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

fn is_after_since(
    event_ts: &str,
    since_ts: &str,
    parsed_since: Option<DateTime<FixedOffset>>,
) -> bool {
    if let Some(since_dt) = parsed_since {
        if let Ok(evt_dt) = DateTime::parse_from_rfc3339(event_ts) {
            return evt_dt > since_dt;
        }
    }
    event_ts > since_ts
}

pub fn unread_by_studio(events: &[ActivityEvent]) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for evt in events {
        if let Some(sid) = &evt.studio_id {
            *counts.entry(sid.clone()).or_insert(0) += 1;
        }
    }
    counts
}

pub fn append_event(
    root: &Path,
    kind: &str,
    actor: ActivityActor,
    studio_id: Option<String>,
    room_id: Option<String>,
    summary: String,
    detail: Option<String>,
) -> Result<ActivityEvent, String> {
    let now = Utc::now();
    let event = ActivityEvent {
        id: format!("evt-{}", now.timestamp_nanos_opt().unwrap_or(0)),
        timestamp: now.to_rfc3339(),
        kind: kind.to_string(),
        actor,
        studio_id,
        room_id,
        summary,
        detail,
    };

    let log_path = root.join("activity.log.jsonl");
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|e| format!("Failed to open activity.log.jsonl: {e}"))?;

    let line = serde_json::to_string(&event)
        .map_err(|e| format!("Failed to serialize activity event: {e}"))?;
    writeln!(file, "{line}").map_err(|e| format!("Failed to append activity event: {e}"))?;

    Ok(event)
}

pub fn read_events(
    root: &Path,
    since_iso: Option<&str>,
    limit: usize,
) -> Result<Vec<ActivityEvent>, String> {
    let log_path = root.join("activity.log.jsonl");
    if !log_path.exists() {
        return Ok(Vec::new());
    }
    let file =
        fs::File::open(&log_path).map_err(|e| format!("Failed to read activity.log.jsonl: {e}"))?;
    let reader = BufReader::new(file);
    let parsed_since = since_iso.and_then(|s| DateTime::parse_from_rfc3339(s).ok());
    let mut events = Vec::new();

    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(evt) = serde_json::from_str::<ActivityEvent>(trimmed) {
            if let Some(since) = since_iso {
                if !is_after_since(&evt.timestamp, since, parsed_since) {
                    continue;
                }
            }
            events.push(evt);
        }
    }

    // Newest first
    events.reverse();
    if limit > 0 && events.len() > limit {
        events.truncate(limit);
    }
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_and_read_activity_log() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-activity-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&tmp).unwrap();

        let e1 = append_event(
            &tmp,
            "studio.created",
            ActivityActor::human(),
            Some("kdp".into()),
            None,
            "Created studio KDP".into(),
            None,
        )
        .unwrap();

        std::thread::sleep(std::time::Duration::from_millis(2));

        let e2 = append_event(
            &tmp,
            "room.created",
            ActivityActor::human(),
            Some("kdp".into()),
            Some("research".into()),
            "Created room Research in KDP".into(),
            None,
        )
        .unwrap();

        let all = read_events(&tmp, None, 50).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, e2.id);
        assert_eq!(all[1].id, e1.id);

        let since_e1 = read_events(&tmp, Some(&e1.timestamp), 50).unwrap();
        assert_eq!(since_e1.len(), 1);
        assert_eq!(since_e1[0].id, e2.id);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn mixed_rfc3339_z_and_offset_filtering() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-activity-rfc3339-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&tmp).unwrap();

        let make_evt = |id: &str, ts: &str| ActivityEvent {
            id: id.to_string(),
            timestamp: ts.to_string(),
            kind: "human.note".to_string(),
            actor: ActivityActor::human(),
            studio_id: Some("kdp".to_string()),
            room_id: None,
            summary: id.to_string(),
            detail: None,
        };

        let samples = vec![
            make_evt("before-z", "2026-12-15T09:59:59Z"),
            make_evt("equal-z", "2026-12-15T10:00:00Z"),
            make_evt("equal-offset", "2026-12-15T10:00:00+00:00"),
            make_evt("after-offset", "2026-12-15T10:00:01+00:00"),
            make_evt("after-tz-shift", "2026-12-15T09:30:00-01:00"), // 10:30:00Z
        ];

        let log_path = tmp.join("activity.log.jsonl");
        let body = samples
            .iter()
            .map(|e| serde_json::to_string(e).unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&log_path, format!("{body}\n")).unwrap();

        // Since with +00:00 must exclude equal-z (which lexically compares 'Z' > '+')
        let after_plus = read_events(&tmp, Some("2026-12-15T10:00:00+00:00"), 50).unwrap();
        let ids_plus: Vec<&str> = after_plus.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids_plus, vec!["after-tz-shift", "after-offset"]);

        // Since with Z must include after-offset (which lexically compares '+' < 'Z')
        let after_z = read_events(&tmp, Some("2026-12-15T10:00:00Z"), 50).unwrap();
        let ids_z: Vec<&str> = after_z.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids_z, vec!["after-tz-shift", "after-offset"]);

        // Malformed fallback works cleanly via lexical comparison without panicking
        assert!(is_after_since(
            "2026-12-15T10:00:02",
            "not-a-timestamp",
            DateTime::parse_from_rfc3339("not-a-timestamp").ok()
        ) == ("2026-12-15T10:00:02" > "not-a-timestamp"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn record_last_closed_and_unread_by_studio_counts() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-activity-unread-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let (cfg, initial_since) =
            crate::workspace::ensure_workspace_initialized(&tmp).expect("init workspace");
        assert!(initial_since.is_none());
        assert!(cfg.last_closed_at.is_none());

        append_event(
            &tmp,
            "studio.created",
            ActivityActor::human(),
            Some("kdp".into()),
            None,
            "Created KDP".into(),
            None,
        )
        .unwrap();
        append_event(
            &tmp,
            "room.created",
            ActivityActor::human(),
            Some("kdp".into()),
            Some("qa".into()),
            "Created QA".into(),
            None,
        )
        .unwrap();
        append_event(
            &tmp,
            "studio.created",
            ActivityActor::human(),
            Some("roblox".into()),
            None,
            "Created Roblox".into(),
            None,
        )
        .unwrap();
        append_event(
            &tmp,
            "human.note",
            ActivityActor::human(),
            None,
            None,
            "General workspace note".into(),
            None,
        )
        .unwrap();

        let all_events = read_events(&tmp, None, 50).unwrap();
        let counts = unread_by_studio(&all_events);
        assert_eq!(counts.get("kdp").copied(), Some(2));
        assert_eq!(counts.get("roblox").copied(), Some(1));
        assert_eq!(counts.len(), 2);

        std::thread::sleep(std::time::Duration::from_millis(2));
        let closed_ts = crate::workspace::record_last_closed(&tmp).expect("record_last_closed");
        let snap = crate::workspace::read_workspace_snapshot(&tmp).expect("snapshot");
        assert_eq!(snap.config.last_closed_at.as_deref(), Some(closed_ts.as_str()));

        // Re-opening workspace returns the recorded last_closed_at as `since`
        let (_, next_since) =
            crate::workspace::ensure_workspace_initialized(&tmp).expect("re-init workspace");
        assert_eq!(next_since.as_deref(), Some(closed_ts.as_str()));

        std::thread::sleep(std::time::Duration::from_millis(2));
        append_event(
            &tmp,
            "human.note",
            ActivityActor::human(),
            Some("roblox".into()),
            None,
            "New Roblox note after close".into(),
            None,
        )
        .unwrap();

        let unread_after_close = read_events(&tmp, next_since.as_deref(), 50).unwrap();
        assert_eq!(unread_after_close.len(), 1);
        let counts_after = unread_by_studio(&unread_after_close);
        assert_eq!(counts_after.get("kdp"), None);
        assert_eq!(counts_after.get("roblox").copied(), Some(1));

        let _ = fs::remove_dir_all(&tmp);
    }
}
