use crate::models::{
    AppSettings, ApprovalsDoc, ArachneConfig, Room, Studio, StudioWithRooms, WorkspaceSnapshot,
};
use chrono::Utc;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Manager};

static WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn workspace_write_lock() -> &'static Mutex<()> {
    WRITE_LOCK.get_or_init(|| Mutex::new(()))
}

pub fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

pub fn validate_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(format!("Invalid identifier: {id}"));
    }
    Ok(())
}

pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = true;
    for c in input.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "untitled".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

fn unique_slug(parent: &Path, base_name: &str) -> String {
    let base = slugify(base_name);
    if !parent.join(&base).exists() {
        return base;
    }
    let mut i = 2;
    loop {
        let candidate = format!("{base}-{i}");
        if !parent.join(&candidate).exists() {
            return candidate;
        }
        i += 1;
    }
}

pub fn write_text_atomic(path: &Path, text: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid path (no parent): {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to create parent dir {}: {e}", parent.display()))?;

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let pid = std::process::id();
    let ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{file_name}.tmp.{pid}.{ns}.{seq}"));

    {
        let mut f = fs::File::create(&tmp_path)
            .map_err(|e| format!("Failed to create temp file {}: {e}", tmp_path.display()))?;
        f.write_all(text.as_bytes())
            .map_err(|e| format!("Failed to write temp file {}: {e}", tmp_path.display()))?;
        f.sync_all()
            .map_err(|e| format!("Failed to sync temp file {}: {e}", tmp_path.display()))?;
    }

    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to rename into {}: {e}", path.display()));
    }
    Ok(())
}

pub fn write_json_atomic<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let body = serde_json::to_string_pretty(value)
        .map_err(|e| format!("Failed to serialize {}: {e}", path.display()))?;
    write_text_atomic(path, &format!("{body}\n"))
}

pub fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let raw =
        fs::read_to_string(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    serde_json::from_str(&raw).map_err(|e| format!("Failed to parse {}: {e}", path.display()))
}

fn settings_file(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Failed to resolve app config dir: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create app config dir: {e}"))?;
    Ok(dir.join("settings.json"))
}

pub fn load_saved_workspace_path(app: &AppHandle) -> Result<PathBuf, String> {
    let file = settings_file(app)?;
    if file.exists() {
        if let Ok(settings) = read_json::<AppSettings>(&file) {
            if let Some(p) = settings.workspace_path {
                let pb = PathBuf::from(p);
                if !pb.as_os_str().is_empty() {
                    return Ok(pb);
                }
            }
        }
    }
    let home = app
        .path()
        .home_dir()
        .map_err(|e| format!("Failed to resolve home dir: {e}"))?;
    Ok(home.join("Arachne"))
}

pub fn save_workspace_path(app: &AppHandle, path: &Path) -> Result<(), String> {
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let file = settings_file(app)?;
    let settings = AppSettings {
        workspace_path: Some(path.to_string_lossy().to_string()),
    };
    write_json_atomic(&file, &settings)
}

pub fn ensure_workspace_initialized(root: &Path) -> Result<(ArachneConfig, Option<String>), String> {
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;

    fs::create_dir_all(root)
        .map_err(|e| format!("Failed to create workspace {}: {e}", root.display()))?;
    for sub in ["studios", "agents", "skills", "themes", "presets"] {
        fs::create_dir_all(root.join(sub))
            .map_err(|e| format!("Failed to create {sub}/: {e}"))?;
    }

    let activity_log = root.join("activity.log.jsonl");
    if !activity_log.exists() {
        fs::write(&activity_log, "")
            .map_err(|e| format!("Failed to create activity.log.jsonl: {e}"))?;
    }

    let approvals_path = root.join("approvals.json");
    if !approvals_path.exists() {
        write_json_atomic(&approvals_path, &ApprovalsDoc::default())?;
    }

    crate::presets::ensure_default_preset_unlocked(root)?;

    let config_path = root.join("arachne.json");
    if config_path.exists() {
        let mut cfg: ArachneConfig = read_json(&config_path)?;
        let since = cfg
            .last_closed_at
            .clone()
            .or_else(|| cfg.last_opened_at.clone());
        cfg.last_opened_at = Some(now_iso());
        if cfg.mcp_port == 0 {
            cfg.mcp_port = 43110;
        }
        write_json_atomic(&config_path, &cfg)?;
        Ok((cfg, since))
    } else {
        let workspace_name = root
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Arachne")
            .to_string();
        let cfg = ArachneConfig {
            version: 1,
            workspace_name,
            preset: "pixel-office".to_string(),
            layout: vec![
                "since-you-were-gone".to_string(),
                "studios-overview".to_string(),
            ],
            hidden_widgets: Vec::new(),
            mcp_port: 43110,
            mcp_enabled: true,
            density: "comfortable".to_string(),
            stale_days: 7,
            accent_override: None,
            last_opened_at: Some(now_iso()),
            last_closed_at: None,
        };
        write_json_atomic(&config_path, &cfg)?;
        Ok((cfg, None))
    }
}

pub fn read_config(root: &Path) -> Result<ArachneConfig, String> {
    let config_path = root.join("arachne.json");
    if config_path.exists() {
        read_json(&config_path)
    } else {
        Ok(ensure_workspace_initialized(root)?.0)
    }
}

pub fn record_last_closed(root: &Path) -> Result<String, String> {
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let config_path = root.join("arachne.json");
    if !config_path.exists() {
        return Ok(now_iso());
    }
    let mut cfg: ArachneConfig = read_json(&config_path)?;
    let ts = now_iso();
    cfg.last_closed_at = Some(ts.clone());
    write_json_atomic(&config_path, &cfg)?;
    Ok(ts)
}

pub fn read_studio(root: &Path, studio_id: &str) -> Result<Studio, String> {
    validate_id(studio_id)?;
    let path = root.join("studios").join(studio_id).join("studio.json");
    if !path.exists() {
        return Err(format!("Studio '{studio_id}' does not exist"));
    }
    read_json(&path)
}

pub fn read_room(root: &Path, studio_id: &str, room_id: &str) -> Result<Room, String> {
    validate_id(studio_id)?;
    validate_id(room_id)?;
    let path = root
        .join("studios")
        .join(studio_id)
        .join("rooms")
        .join(room_id)
        .join("room.json");
    if !path.exists() {
        return Err(format!(
            "Room '{room_id}' does not exist in studio '{studio_id}'"
        ));
    }
    read_json(&path)
}

fn read_rooms(studio_dir: &Path) -> Result<Vec<Room>, String> {
    let rooms_dir = studio_dir.join("rooms");
    if !rooms_dir.exists() {
        return Ok(Vec::new());
    }
    let mut rooms = Vec::new();
    let entries =
        fs::read_dir(&rooms_dir).map_err(|e| format!("Failed to list rooms dir: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let room_file = path.join("room.json");
            if room_file.exists() {
                if let Ok(room) = read_json::<Room>(&room_file) {
                    rooms.push(room);
                }
            }
        }
    }
    rooms.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.name.cmp(&b.name)));
    Ok(rooms)
}

pub fn read_workspace_snapshot(root: &Path) -> Result<WorkspaceSnapshot, String> {
    let config = read_config(root)?;

    let studios_dir = root.join("studios");
    let mut studios = Vec::new();
    if studios_dir.exists() {
        let entries =
            fs::read_dir(&studios_dir).map_err(|e| format!("Failed to list studios dir: {e}"))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let studio_file = path.join("studio.json");
                if studio_file.exists() {
                    if let Ok(studio) = read_json::<Studio>(&studio_file) {
                        let rooms = read_rooms(&path)?;
                        studios.push(StudioWithRooms { studio, rooms });
                    }
                }
            }
        }
    }
    studios.sort_by(|a, b| {
        a.studio
            .created_at
            .cmp(&b.studio.created_at)
            .then(a.studio.name.cmp(&b.studio.name))
    });

    Ok(WorkspaceSnapshot {
        workspace_path: root.to_string_lossy().to_string(),
        config,
        studios,
    })
}

pub fn create_studio(
    root: &Path,
    name: String,
    icon: String,
    colour: String,
) -> Result<StudioWithRooms, String> {
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let clean_name = name.trim().to_string();
    if clean_name.is_empty() {
        return Err("Studio name cannot be empty".to_string());
    }
    let studios_dir = root.join("studios");
    fs::create_dir_all(&studios_dir).map_err(|e| format!("Failed to create studios dir: {e}"))?;

    let id = unique_slug(&studios_dir, &clean_name);
    let studio_dir = studios_dir.join(&id);
    fs::create_dir_all(&studio_dir).map_err(|e| format!("Failed to create studio dir: {e}"))?;
    for sub in ["brain", "rooms", "showcase"] {
        fs::create_dir_all(studio_dir.join(sub))
            .map_err(|e| format!("Failed to create {sub}/: {e}"))?;
    }
    write_json_atomic(
        &studio_dir.join("showcase").join("showcase.json"),
        &serde_json::json!({ "items": [] }),
    )?;

    let ts = now_iso();
    let studio = Studio {
        id,
        name: clean_name,
        icon: if icon.trim().is_empty() {
            "layers".to_string()
        } else {
            icon.trim().to_string()
        },
        colour: if colour.trim().is_empty() {
            "#247b50".to_string()
        } else {
            colour.trim().to_string()
        },
        checklist_questions: Vec::new(),
        toolbelt: Vec::new(),
        created_at: ts.clone(),
        updated_at: ts,
    };
    write_json_atomic(&studio_dir.join("studio.json"), &studio)?;

    Ok(StudioWithRooms {
        studio,
        rooms: Vec::new(),
    })
}

pub fn update_studio(
    root: &Path,
    id: String,
    name: String,
    icon: String,
    colour: String,
) -> Result<Studio, String> {
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    validate_id(&id)?;
    let clean_name = name.trim().to_string();
    if clean_name.is_empty() {
        return Err("Studio name cannot be empty".to_string());
    }
    let studio_file = root.join("studios").join(&id).join("studio.json");
    let mut studio: Studio = read_json(&studio_file)?;
    studio.name = clean_name;
    if !icon.trim().is_empty() {
        studio.icon = icon.trim().to_string();
    }
    if !colour.trim().is_empty() {
        studio.colour = colour.trim().to_string();
    }
    studio.updated_at = now_iso();
    write_json_atomic(&studio_file, &studio)?;
    Ok(studio)
}

pub fn delete_studio(root: &Path, id: String) -> Result<(), String> {
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    validate_id(&id)?;
    let studio_dir = root.join("studios").join(&id);
    if !studio_dir.exists() {
        return Err(format!("Studio '{id}' does not exist"));
    }
    fs::remove_dir_all(&studio_dir).map_err(|e| format!("Failed to delete studio '{id}': {e}"))
}

pub fn update_studio_toolbelt(
    root: &Path,
    studio_id: &str,
    toolbelt: Vec<String>,
) -> Result<Studio, String> {
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    validate_id(studio_id)?;
    let studio_file = root.join("studios").join(studio_id).join("studio.json");
    if !studio_file.exists() {
        return Err(format!("Studio '{studio_id}' does not exist"));
    }
    let mut studio: Studio = read_json(&studio_file)?;
    let mut cleaned: Vec<String> = Vec::new();
    for item in toolbelt {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !cleaned.iter().any(|existing| existing.eq_ignore_ascii_case(trimmed)) {
            cleaned.push(trimmed.to_string());
        }
    }
    studio.toolbelt = cleaned;
    studio.updated_at = now_iso();
    write_json_atomic(&studio_file, &studio)?;
    Ok(studio)
}

pub fn update_workspace_layout(
    root: &Path,
    layout: Vec<String>,
    hidden_widgets: Vec<String>,
) -> Result<ArachneConfig, String> {
    let config_path = root.join("arachne.json");
    if !config_path.exists() {
        ensure_workspace_initialized(root)?;
    }
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let mut cfg: ArachneConfig = read_json(&config_path)?;
    let mut clean_layout = Vec::new();
    for w in layout {
        let trimmed = w.trim();
        if !trimmed.is_empty() && !clean_layout.iter().any(|x| x == trimmed) {
            clean_layout.push(trimmed.to_string());
        }
    }
    let mut clean_hidden = Vec::new();
    for w in hidden_widgets {
        let trimmed = w.trim();
        if !trimmed.is_empty() && !clean_hidden.iter().any(|x| x == trimmed) {
            clean_hidden.push(trimmed.to_string());
        }
    }
    cfg.layout = clean_layout;
    cfg.hidden_widgets = clean_hidden;
    write_json_atomic(&config_path, &cfg)?;
    Ok(cfg)
}

pub fn update_workspace_preferences(
    root: &Path,
    workspace_name: Option<String>,
    density: Option<String>,
    stale_days: Option<i64>,
    accent_override: Option<String>,
) -> Result<ArachneConfig, String> {
    let config_path = root.join("arachne.json");
    if !config_path.exists() {
        ensure_workspace_initialized(root)?;
    }
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let mut cfg: ArachneConfig = read_json(&config_path)?;

    if let Some(name) = workspace_name {
        let clean = name.trim();
        if clean.is_empty() {
            return Err("Workspace name cannot be empty".to_string());
        }
        cfg.workspace_name = clean.to_string();
    }

    if let Some(d) = density {
        let clean = d.trim().to_ascii_lowercase();
        if !matches!(clean.as_str(), "compact" | "comfortable" | "spacious") {
            return Err(format!(
                "Invalid density '{d}' (expected compact, comfortable, or spacious)"
            ));
        }
        cfg.density = clean;
    }

    if let Some(days) = stale_days {
        if !(1..=365).contains(&days) {
            return Err("stale_days must be between 1 and 365".to_string());
        }
        cfg.stale_days = days;
    }

    if let Some(acc) = accent_override {
        let clean = acc.trim();
        if clean.is_empty() {
            cfg.accent_override = None;
        } else {
            cfg.accent_override = Some(clean.to_string());
        }
    }

    write_json_atomic(&config_path, &cfg)?;
    Ok(cfg)
}

pub fn create_room(
    root: &Path,
    studio_id: String,
    name: String,
    description: String,
) -> Result<Room, String> {
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    validate_id(&studio_id)?;
    let clean_name = name.trim().to_string();
    if clean_name.is_empty() {
        return Err("Room name cannot be empty".to_string());
    }
    let studio_dir = root.join("studios").join(&studio_id);
    if !studio_dir.exists() {
        return Err(format!("Studio '{studio_id}' does not exist"));
    }
    let rooms_dir = studio_dir.join("rooms");
    fs::create_dir_all(&rooms_dir).map_err(|e| format!("Failed to create rooms dir: {e}"))?;

    let id = unique_slug(&rooms_dir, &clean_name);
    let room_dir = rooms_dir.join(&id);
    fs::create_dir_all(&room_dir).map_err(|e| format!("Failed to create room dir: {e}"))?;
    for sub in ["notes", "showcase"] {
        fs::create_dir_all(room_dir.join(sub))
            .map_err(|e| format!("Failed to create {sub}/: {e}"))?;
    }
    write_json_atomic(
        &room_dir.join("canvas.json"),
        &serde_json::json!({ "cards": [] }),
    )?;
    write_json_atomic(
        &room_dir.join("showcase").join("showcase.json"),
        &serde_json::json!({ "items": [] }),
    )?;

    let ts = now_iso();
    let room = Room {
        id,
        name: clean_name,
        description: description.trim().to_string(),
        style: "pixel-office".to_string(),
        created_at: ts.clone(),
        updated_at: ts,
    };
    write_json_atomic(&room_dir.join("room.json"), &room)?;
    Ok(room)
}

pub fn update_room(
    root: &Path,
    studio_id: String,
    room_id: String,
    name: String,
    description: String,
) -> Result<Room, String> {
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    validate_id(&studio_id)?;
    validate_id(&room_id)?;
    let clean_name = name.trim().to_string();
    if clean_name.is_empty() {
        return Err("Room name cannot be empty".to_string());
    }
    let room_file = root
        .join("studios")
        .join(&studio_id)
        .join("rooms")
        .join(&room_id)
        .join("room.json");
    let mut room: Room = read_json(&room_file)?;
    room.name = clean_name;
    room.description = description.trim().to_string();
    room.updated_at = now_iso();
    write_json_atomic(&room_file, &room)?;
    Ok(room)
}

pub fn delete_room(root: &Path, studio_id: String, room_id: String) -> Result<(), String> {
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    validate_id(&studio_id)?;
    validate_id(&room_id)?;
    let room_dir = root
        .join("studios")
        .join(&studio_id)
        .join("rooms")
        .join(&room_id);
    if !room_dir.exists() {
        return Err(format!("Room '{room_id}' does not exist"));
    }
    fs::remove_dir_all(&room_dir).map_err(|e| format!("Failed to delete room '{room_id}': {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_init_and_studios_rooms_crud() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let (cfg, _) = ensure_workspace_initialized(&tmp).expect("init workspace");
        assert_eq!(cfg.version, 1);
        assert_eq!(cfg.mcp_port, 43110);
        assert!(cfg.mcp_enabled);
        assert!(cfg.hidden_widgets.is_empty());
        assert!(tmp.join("arachne.json").exists());
        assert!(tmp.join("approvals.json").exists());
        assert!(tmp.join("activity.log.jsonl").exists());
        assert!(tmp.join("studios").is_dir());
        assert!(tmp.join("agents").is_dir());

        let studio = create_studio(&tmp, "KDP Publishing".into(), "book".into(), "#247b50".into())
            .expect("create studio");
        assert_eq!(studio.studio.id, "kdp-publishing");
        assert!(tmp.join("studios/kdp-publishing/studio.json").exists());
        assert!(tmp.join("studios/kdp-publishing/brain").is_dir());

        let updated_studio = update_studio(
            &tmp,
            studio.studio.id.clone(),
            "KDP".into(),
            "book".into(),
            "#2563eb".into(),
        )
        .expect("update studio");
        assert_eq!(updated_studio.name, "KDP");

        let room = create_room(
            &tmp,
            studio.studio.id.clone(),
            "Research".into(),
            "Niche & keyword research".into(),
        )
        .expect("create room");
        assert_eq!(room.id, "research");
        assert!(tmp
            .join("studios/kdp-publishing/rooms/research/room.json")
            .exists());
        assert!(tmp
            .join("studios/kdp-publishing/rooms/research/canvas.json")
            .exists());

        let updated_room = update_room(
            &tmp,
            studio.studio.id.clone(),
            room.id.clone(),
            "Market Research".into(),
            "Updated purpose".into(),
        )
        .expect("update room");
        assert_eq!(updated_room.name, "Market Research");

        let snap = read_workspace_snapshot(&tmp).expect("snapshot");
        assert_eq!(snap.studios.len(), 1);
        assert_eq!(snap.studios[0].rooms.len(), 1);

        delete_room(&tmp, studio.studio.id.clone(), room.id).expect("delete room");
        delete_studio(&tmp, studio.studio.id).expect("delete studio");
        let snap_after = read_workspace_snapshot(&tmp).expect("snapshot after delete");
        assert!(snap_after.studios.is_empty());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn legacy_m1_arachne_json_loads_with_defaults() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-legacy-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&tmp).unwrap();
        let legacy = serde_json::json!({
            "version": 1,
            "workspaceName": "Arachne",
            "preset": "pixel-office",
            "layout": ["since-you-were-gone", "studios-overview"],
            "lastOpenedAt": "2026-12-15T01:03:39Z",
            "lastClosedAt": null
        });
        fs::write(
            tmp.join("arachne.json"),
            serde_json::to_string_pretty(&legacy).unwrap(),
        )
        .unwrap();

        let (cfg, _) = ensure_workspace_initialized(&tmp).expect("init over legacy");
        assert_eq!(cfg.mcp_port, 43110);
        assert!(cfg.mcp_enabled);
        assert!(cfg.hidden_widgets.is_empty());
        assert!(tmp.join("approvals.json").exists());

        // Ensure no .tmp files left behind
        for entry in fs::read_dir(&tmp).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            assert!(!name.contains(".tmp."), "stray temp file: {name}");
        }

        let _ = fs::remove_dir_all(&tmp);
    }
}
