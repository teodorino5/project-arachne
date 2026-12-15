use crate::activity;
use crate::models::{
    ActivityActor, ArachneConfig, CommunityManifest, CommunityManifests, PresetManifest,
    PresetPalette, Room,
};
use crate::workspace::{
    ensure_workspace_initialized, now_iso, read_json, validate_id, workspace_write_lock,
    write_json_atomic,
};
use serde::de::DeserializeOwned;
use std::fs;
use std::path::Path;

pub fn default_pixel_office_manifest() -> PresetManifest {
    PresetManifest {
        id: "pixel-office".to_string(),
        name: "Pixel Office v1".to_string(),
        version: 1,
        description: "Cozy 2D pixel studios with desks, props, and live agent animations."
            .to_string(),
        author: "Project Arachne".to_string(),
        frame_ms: 84,
        palette: PresetPalette {
            floor_light: "#ebe6da".to_string(),
            floor_dark: "#dfd8c8".to_string(),
            wall: "#f5f2eb".to_string(),
            trim: "#c9c1b0".to_string(),
            desk: "#9c7048".to_string(),
            desk_top: "#b8895d".to_string(),
            accent: "#247b50".to_string(),
        },
        room_styles: vec![
            "pixel-office".to_string(),
            "desk-loft".to_string(),
            "research-lab".to_string(),
            "war-room".to_string(),
            "atelier".to_string(),
            "screening-room".to_string(),
        ],
    }
}

pub fn ensure_default_preset_unlocked(workspace: &Path) -> Result<(), String> {
    let manifest_path = workspace
        .join("presets")
        .join("pixel-office")
        .join("manifest.json");
    if manifest_path.exists() {
        return Ok(());
    }
    let manifest = default_pixel_office_manifest();
    write_json_atomic(&manifest_path, &manifest)
}

pub fn ensure_default_preset(workspace: &Path) -> Result<(), String> {
    let manifest_path = workspace
        .join("presets")
        .join("pixel-office")
        .join("manifest.json");
    if manifest_path.exists() {
        return Ok(());
    }
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    ensure_default_preset_unlocked(workspace)
}

fn read_manifest_dir<T: DeserializeOwned>(dir: &Path, kind: &str) -> Result<Vec<T>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let entries =
        fs::read_dir(dir).map_err(|e| format!("Failed to list {kind} dir {}: {e}", dir.display()))?;
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if name.starts_with('.') {
                continue;
            }
        }
        let manifest_path = path.join("manifest.json");
        if !manifest_path.exists() {
            continue;
        }
        match read_json::<T>(&manifest_path) {
            Ok(parsed) => items.push(parsed),
            Err(err) => {
                eprintln!(
                    "Warning: skipping malformed {kind} manifest {}: {err}",
                    manifest_path.display()
                );
            }
        }
    }
    Ok(items)
}

pub fn list_presets(workspace: &Path) -> Result<Vec<PresetManifest>, String> {
    ensure_default_preset(workspace)?;
    let mut presets: Vec<PresetManifest> =
        read_manifest_dir(&workspace.join("presets"), "preset")?;
    presets.sort_by(|a, b| {
        let a_default = a.id == "pixel-office";
        let b_default = b.id == "pixel-office";
        b_default
            .cmp(&a_default)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(presets)
}

pub fn set_active_preset(workspace: &Path, preset_id: &str) -> Result<ArachneConfig, String> {
    let clean_id = preset_id.trim();
    validate_id(clean_id)?;

    let presets = list_presets(workspace)?;
    if !presets.iter().any(|p| p.id == clean_id) {
        return Err(format!("Preset '{clean_id}' does not exist"));
    }

    let config_path = workspace.join("arachne.json");
    if !config_path.exists() {
        ensure_workspace_initialized(workspace)?;
    }

    let updated = {
        let _guard = workspace_write_lock()
            .lock()
            .map_err(|_| "Workspace write lock poisoned".to_string())?;
        let mut cfg: ArachneConfig = read_json(&config_path)?;
        cfg.preset = clean_id.to_string();
        write_json_atomic(&config_path, &cfg)?;
        cfg
    };

    let _ = activity::append_event(
        workspace,
        "workspace.preset_changed",
        ActivityActor::human(),
        None,
        None,
        format!("Switched workspace preset to {clean_id}"),
        None,
    );

    Ok(updated)
}

pub fn list_community_manifests(workspace: &Path) -> Result<CommunityManifests, String> {
    let presets = list_presets(workspace)?;
    let mut skills: Vec<CommunityManifest> =
        read_manifest_dir(&workspace.join("skills"), "skill")?;
    let mut themes: Vec<CommunityManifest> =
        read_manifest_dir(&workspace.join("themes"), "theme")?;

    skills.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    themes.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));

    Ok(CommunityManifests {
        presets,
        skills,
        themes,
    })
}

pub fn set_room_style(
    workspace: &Path,
    studio_id: &str,
    room_id: &str,
    style: &str,
) -> Result<Room, String> {
    validate_id(studio_id)?;
    validate_id(room_id)?;
    let clean_style = style.trim();
    if clean_style.is_empty() {
        return Err("Room style cannot be empty".to_string());
    }
    validate_id(clean_style)?;

    let room_file = workspace
        .join("studios")
        .join(studio_id)
        .join("rooms")
        .join(room_id)
        .join("room.json");

    let room = {
        let _guard = workspace_write_lock()
            .lock()
            .map_err(|_| "Workspace write lock poisoned".to_string())?;
        if !room_file.exists() {
            return Err(format!(
                "Room '{room_id}' does not exist in studio '{studio_id}'"
            ));
        }
        let mut room: Room = read_json(&room_file)?;
        room.style = clean_style.to_string();
        room.updated_at = now_iso();
        write_json_atomic(&room_file, &room)?;
        room
    };

    let _ = activity::append_event(
        workspace,
        "room.style_changed",
        ActivityActor::human(),
        Some(studio_id.to_string()),
        Some(room_id.to_string()),
        format!("Changed room {} style to {}", room.name, room.style),
        None,
    );

    Ok(room)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{create_room, create_studio, read_config, read_room};
    use chrono::Utc;

    fn temp_workspace(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "arachne-presets-{tag}-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ))
    }

    #[test]
    fn default_preset_initialized_and_idempotent() {
        let tmp = temp_workspace("init");
        let (cfg, _) = ensure_workspace_initialized(&tmp).expect("init workspace");
        assert_eq!(cfg.preset, "pixel-office");

        let manifest_path = tmp.join("presets/pixel-office/manifest.json");
        assert!(manifest_path.exists());

        let parsed: PresetManifest = read_json(&manifest_path).expect("read pixel-office manifest");
        assert_eq!(parsed, default_pixel_office_manifest());
        assert_eq!(parsed.frame_ms, 84);
        assert_eq!(parsed.palette.accent, "#247b50");
        assert_eq!(
            parsed.room_styles,
            vec![
                "pixel-office",
                "desk-loft",
                "research-lab",
                "war-room",
                "atelier",
                "screening-room",
            ]
        );

        // Customizing existing manifest on disk must not be overwritten by subsequent init
        let mut custom = parsed.clone();
        custom.description = "User tweaked description".to_string();
        write_json_atomic(&manifest_path, &custom).unwrap();
        ensure_default_preset(&tmp).expect("idempotent preset check");
        let after: PresetManifest = read_json(&manifest_path).unwrap();
        assert_eq!(after.description, "User tweaked description");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn list_presets_and_set_active_preset() {
        let tmp = temp_workspace("active");
        ensure_workspace_initialized(&tmp).expect("init workspace");

        let mut alt = default_pixel_office_manifest();
        alt.id = "mission-control".to_string();
        alt.name = "Mission Control".to_string();
        write_json_atomic(&tmp.join("presets/mission-control/manifest.json"), &alt).unwrap();

        // Malformed preset manifest should be skipped without failing
        let broken_dir = tmp.join("presets/broken-preset");
        fs::create_dir_all(&broken_dir).unwrap();
        fs::write(broken_dir.join("manifest.json"), "{ invalid json").unwrap();

        let presets = list_presets(&tmp).expect("list presets");
        assert_eq!(presets.len(), 2);
        assert_eq!(presets[0].id, "pixel-office");
        assert_eq!(presets[1].id, "mission-control");

        let err = set_active_preset(&tmp, "nonexistent").unwrap_err();
        assert!(err.contains("does not exist"));

        let updated_cfg = set_active_preset(&tmp, "mission-control").expect("set active preset");
        assert_eq!(updated_cfg.preset, "mission-control");

        let persisted_cfg = read_config(&tmp).expect("read config");
        assert_eq!(persisted_cfg.preset, "mission-control");

        let events = activity::read_events(&tmp, None, 10).expect("read events");
        assert!(events
            .iter()
            .any(|e| e.kind == "workspace.preset_changed"
                && e.summary.contains("mission-control")));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn community_manifests_skips_malformed_gracefully() {
        let tmp = temp_workspace("community");
        ensure_workspace_initialized(&tmp).expect("init workspace");

        // Valid skill manifest
        let skill = serde_json::json!({
            "id": "niche-research",
            "name": "Niche Research",
            "version": 1,
            "description": "Amazon autocomplete & comparable title audit workflow.",
            "author": "Project Arachne",
            "tags": ["kdp", "research"],
            "palette": null
        });
        write_json_atomic(&tmp.join("skills/niche-research/manifest.json"), &skill).unwrap();

        // Malformed skill manifest (invalid JSON)
        fs::create_dir_all(tmp.join("skills/corrupt-skill")).unwrap();
        fs::write(tmp.join("skills/corrupt-skill/manifest.json"), "not json").unwrap();

        // Malformed skill manifest (missing required fields)
        fs::create_dir_all(tmp.join("skills/incomplete-skill")).unwrap();
        fs::write(
            tmp.join("skills/incomplete-skill/manifest.json"),
            r#"{"id":"incomplete"}"#,
        )
        .unwrap();

        // Valid theme manifest
        let theme = serde_json::json!({
            "id": "warm-paper",
            "name": "Warm Paper",
            "version": 1,
            "description": "Soft alabaster surfaces.",
            "author": "Community",
            "palette": { "bg": "#f7f6f2" }
        });
        write_json_atomic(&tmp.join("themes/warm-paper/manifest.json"), &theme).unwrap();

        // Malformed theme manifest
        fs::create_dir_all(tmp.join("themes/bad-theme")).unwrap();
        fs::write(tmp.join("themes/bad-theme/manifest.json"), "{bad").unwrap();

        // Malformed preset manifest
        fs::create_dir_all(tmp.join("presets/bad-preset")).unwrap();
        fs::write(tmp.join("presets/bad-preset/manifest.json"), "[]").unwrap();

        let manifests = list_community_manifests(&tmp).expect("list community manifests");
        assert_eq!(manifests.presets.len(), 1);
        assert_eq!(manifests.presets[0].id, "pixel-office");
        assert_eq!(manifests.skills.len(), 1);
        assert_eq!(manifests.skills[0].id, "niche-research");
        assert_eq!(manifests.skills[0].tags, vec!["kdp", "research"]);
        assert_eq!(manifests.themes.len(), 1);
        assert_eq!(manifests.themes[0].id, "warm-paper");
        assert!(manifests.themes[0].palette.is_some());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn set_room_style_persists_and_logs_event() {
        let tmp = temp_workspace("room-style");
        ensure_workspace_initialized(&tmp).expect("init workspace");
        let studio = create_studio(&tmp, "KDP".into(), "book".into(), "#247b50".into())
            .expect("create studio");
        let room = create_room(
            &tmp,
            studio.studio.id.clone(),
            "Manuscript QA".into(),
            "Continuity checks".into(),
        )
        .expect("create room");
        assert_eq!(room.style, "pixel-office");

        let empty_err =
            set_room_style(&tmp, &studio.studio.id, &room.id, "   ").expect_err("empty style");
        assert!(empty_err.contains("cannot be empty"));

        let missing_err =
            set_room_style(&tmp, &studio.studio.id, "missing-room", "war-room")
                .expect_err("missing room");
        assert!(missing_err.contains("does not exist"));

        std::thread::sleep(std::time::Duration::from_millis(2));
        let updated = set_room_style(&tmp, &studio.studio.id, &room.id, "research-lab")
            .expect("set room style");
        assert_eq!(updated.style, "research-lab");
        assert_ne!(updated.updated_at, room.updated_at);

        let on_disk = read_room(&tmp, &studio.studio.id, &room.id).expect("read room");
        assert_eq!(on_disk.style, "research-lab");

        let events = activity::read_events(&tmp, None, 10).expect("read events");
        assert!(events.iter().any(|e| {
            e.kind == "room.style_changed"
                && e.studio_id.as_deref() == Some(studio.studio.id.as_str())
                && e.room_id.as_deref() == Some(room.id.as_str())
                && e.summary.contains("research-lab")
        }));

        let _ = fs::remove_dir_all(&tmp);
    }
}
