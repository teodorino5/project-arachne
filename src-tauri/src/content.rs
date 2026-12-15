use crate::models::{
    CanvasBoard, CanvasCard, CanvasEdge, ChecklistDoc, ChecklistItem, ImportedMedia, NoteDocument,
    NoteSummary, ShowcaseIndex, ShowcaseItem, Studio,
};
use crate::workspace::{
    now_iso, read_json, read_room, read_studio, slugify, validate_id, workspace_write_lock,
    write_json_atomic, write_text_atomic,
};
use chrono::{DateTime, Utc};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static ID_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_id(prefix: &str) -> String {
    let ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let seq = ID_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{ns}-{seq}")
}

pub fn validate_note_filename(filename: &str) -> Result<String, String> {
    let trimmed = filename.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed == "."
        || trimmed == ".."
        || trimmed.starts_with('.')
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains('\0')
    {
        return Err(format!("Invalid note filename: '{filename}'"));
    }
    if !trimmed.ends_with(".md") || trimmed.len() <= 3 {
        return Err(format!(
            "Note filename must end with .md and have a non-empty name: '{filename}'"
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_showcase_rel_path(rel: &str) -> Result<PathBuf, String> {
    let trimmed = rel.trim();
    if trimmed.is_empty() || trimmed.contains('\\') || trimmed.contains('\0') {
        return Err(format!("Invalid artifact path: '{rel}'"));
    }
    let p = Path::new(trimmed);
    let mut clean = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::Normal(seg) => {
                let s = seg.to_string_lossy();
                if s.starts_with('.') {
                    return Err(format!("Hidden path segment not allowed: '{rel}'"));
                }
                clean.push(seg);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Path traversal not allowed: '{rel}'"));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(format!("Invalid artifact path: '{rel}'"));
    }
    Ok(clean)
}

fn note_modified_iso(path: &Path) -> String {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .map(|t| DateTime::<Utc>::from(t).to_rfc3339())
        .unwrap_or_else(|_| now_iso())
}

fn collect_notes_in_dir(
    dir: &Path,
    scope: &str,
    studio_id: &str,
    room_id: Option<&str>,
    out: &mut Vec<NoteSummary>,
) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let entries = fs::read_dir(dir).map_err(|e| format!("Failed to list notes dir: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.ends_with(".md") && !name.starts_with('.') {
                    let bytes = fs::metadata(&path).map(|m| m.len() as usize).unwrap_or(0);
                    out.push(NoteSummary {
                        filename: name.to_string(),
                        scope: scope.to_string(),
                        studio_id: studio_id.to_string(),
                        room_id: room_id.map(|r| r.to_string()),
                        bytes,
                        updated_at: note_modified_iso(&path),
                    });
                }
            }
        }
    }
    Ok(())
}

pub fn list_notes(
    root: &Path,
    studio_id: &str,
    room_id: Option<&str>,
    scope: Option<&str>,
) -> Result<Vec<NoteSummary>, String> {
    let _ = read_studio(root, studio_id)?;
    if let Some(rid) = room_id {
        let _ = read_room(root, studio_id, rid)?;
    }

    let eff_scope = match scope {
        Some("brain") => "brain",
        Some("room") => {
            if room_id.is_none() {
                return Err("room_id is required when scope is 'room'".to_string());
            }
            "room"
        }
        Some("all") => "all",
        Some(other) => return Err(format!("Invalid notes scope: '{other}'")),
        None => {
            if room_id.is_some() {
                "room"
            } else {
                "brain"
            }
        }
    };

    let studio_dir = root.join("studios").join(studio_id);
    let mut notes = Vec::new();
    if eff_scope == "brain" || eff_scope == "all" {
        collect_notes_in_dir(&studio_dir.join("brain"), "brain", studio_id, None, &mut notes)?;
    }
    if eff_scope == "room" || eff_scope == "all" {
        if let Some(rid) = room_id {
            let room_notes_dir = studio_dir.join("rooms").join(rid).join("notes");
            collect_notes_in_dir(&room_notes_dir, "room", studio_id, Some(rid), &mut notes)?;
        } else if eff_scope == "all" {
            let rooms_dir = studio_dir.join("rooms");
            if rooms_dir.exists() {
                if let Ok(entries) = fs::read_dir(&rooms_dir) {
                    for entry in entries.flatten() {
                        let rpath = entry.path();
                        if rpath.is_dir() && rpath.join("room.json").exists() {
                            if let Some(rid) = rpath.file_name().and_then(|s| s.to_str()) {
                                collect_notes_in_dir(
                                    &rpath.join("notes"),
                                    "room",
                                    studio_id,
                                    Some(rid),
                                    &mut notes,
                                )?;
                            }
                        }
                    }
                }
            }
        }
    }

    notes.sort_by(|a, b| {
        a.scope
            .cmp(&b.scope)
            .then(a.room_id.cmp(&b.room_id))
            .then(a.filename.cmp(&b.filename))
    });
    Ok(notes)
}

fn resolve_note_location(
    root: &Path,
    studio_id: &str,
    room_id: Option<&str>,
    scope: Option<&str>,
    filename: &str,
) -> Result<(PathBuf, String, Option<String>, String), String> {
    let _ = read_studio(root, studio_id)?;
    let clean_name = validate_note_filename(filename)?;

    let resolved_scope = match scope {
        Some("brain") => "brain",
        Some("room") => {
            if room_id.is_none() {
                return Err("room_id is required when scope is 'room'".to_string());
            }
            "room"
        }
        Some(other) if other != "all" => return Err(format!("Invalid note scope: '{other}'")),
        _ => {
            if room_id.is_some() {
                "room"
            } else {
                "brain"
            }
        }
    };

    let studio_dir = root.join("studios").join(studio_id);
    if resolved_scope == "room" {
        let rid = room_id.ok_or_else(|| "room_id is required for room scope".to_string())?;
        let _ = read_room(root, studio_id, rid)?;
        let path = studio_dir
            .join("rooms")
            .join(rid)
            .join("notes")
            .join(&clean_name);
        Ok((path, "room".to_string(), Some(rid.to_string()), clean_name))
    } else {
        let path = studio_dir.join("brain").join(&clean_name);
        Ok((path, "brain".to_string(), None, clean_name))
    }
}

pub fn read_note(
    root: &Path,
    studio_id: &str,
    room_id: Option<&str>,
    scope: Option<&str>,
    filename: &str,
) -> Result<NoteDocument, String> {
    let (path, resolved_scope, resolved_room, clean_name) =
        resolve_note_location(root, studio_id, room_id, scope, filename)?;
    if !path.exists() {
        return Err(format!("Note '{clean_name}' not found in {resolved_scope}"));
    }
    let content = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read note '{clean_name}': {e}"))?;
    let bytes = content.len();
    Ok(NoteDocument {
        filename: clean_name,
        scope: resolved_scope,
        studio_id: studio_id.to_string(),
        room_id: resolved_room,
        content,
        bytes,
        updated_at: note_modified_iso(&path),
    })
}

pub fn write_note(
    root: &Path,
    studio_id: &str,
    room_id: Option<&str>,
    scope: Option<&str>,
    filename: &str,
    content: &str,
) -> Result<NoteDocument, String> {
    let (path, resolved_scope, resolved_room, clean_name) =
        resolve_note_location(root, studio_id, room_id, scope, filename)?;
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    write_text_atomic(&path, content)?;
    Ok(NoteDocument {
        filename: clean_name,
        scope: resolved_scope,
        studio_id: studio_id.to_string(),
        room_id: resolved_room,
        content: content.to_string(),
        bytes: content.len(),
        updated_at: note_modified_iso(&path),
    })
}

pub fn delete_note(
    root: &Path,
    studio_id: &str,
    room_id: Option<&str>,
    scope: Option<&str>,
    filename: &str,
) -> Result<(), String> {
    let (path, resolved_scope, _, clean_name) =
        resolve_note_location(root, studio_id, room_id, scope, filename)?;
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    if !path.exists() {
        return Err(format!("Note '{clean_name}' not found in {resolved_scope}"));
    }
    fs::remove_file(&path).map_err(|e| format!("Failed to delete note '{clean_name}': {e}"))
}

fn canvas_file_path(root: &Path, studio_id: &str, room_id: &str) -> Result<PathBuf, String> {
    let _ = read_room(root, studio_id, room_id)?;
    Ok(root
        .join("studios")
        .join(studio_id)
        .join("rooms")
        .join(room_id)
        .join("canvas.json"))
}

fn get_canvas_at(path: &Path) -> Result<CanvasBoard, String> {
    if !path.exists() {
        return Ok(CanvasBoard::default());
    }
    read_json(path)
}

pub fn get_canvas(root: &Path, studio_id: &str, room_id: &str) -> Result<CanvasBoard, String> {
    let path = canvas_file_path(root, studio_id, room_id)?;
    get_canvas_at(&path)
}

#[allow(clippy::too_many_arguments)]
pub fn pin_canvas_card(
    root: &Path,
    studio_id: &str,
    room_id: &str,
    card_type: &str,
    title: Option<String>,
    text: Option<String>,
    image: Option<String>,
    link: Option<String>,
    x: Option<f64>,
    y: Option<f64>,
    colour: Option<String>,
    author: String,
) -> Result<CanvasCard, String> {
    if !matches!(card_type, "text" | "image" | "link") {
        return Err(format!(
            "Invalid canvas card type '{card_type}' (expected text, image, or link)"
        ));
    }
    let path = canvas_file_path(root, studio_id, room_id)?;
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let mut board: CanvasBoard = if path.exists() {
        read_json(&path)?
    } else {
        CanvasBoard::default()
    };

    let n = board.cards.len();
    let calc_x = x.unwrap_or_else(|| 40.0 + ((n % 4) as f64) * 240.0);
    let calc_y = y.unwrap_or_else(|| 40.0 + ((n / 4) as f64) * 160.0);
    let ts = now_iso();
    let card = CanvasCard {
        id: next_id("crd"),
        card_type: card_type.to_string(),
        title: title.unwrap_or_default(),
        text,
        image,
        link,
        x: calc_x,
        y: calc_y,
        width: 220.0,
        height: 140.0,
        colour: colour
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| "#ffffff".to_string()),
        author,
        created_at: ts.clone(),
        updated_at: ts,
    };
    board.cards.push(card.clone());
    write_json_atomic(&path, &board)?;
    Ok(card)
}

fn upsert_canvas_card_at(path: &Path, mut card: CanvasCard) -> Result<CanvasCard, String> {
    if !matches!(card.card_type.as_str(), "text" | "image" | "link") {
        return Err(format!("Invalid canvas card type '{}'", card.card_type));
    }
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let mut board: CanvasBoard = if path.exists() {
        read_json(path)?
    } else {
        CanvasBoard::default()
    };

    let ts = now_iso();
    if card.id.trim().is_empty() {
        card.id = next_id("crd");
    }
    card.updated_at = ts.clone();
    if let Some(existing) = board.cards.iter_mut().find(|c| c.id == card.id) {
        if card.created_at.is_empty() {
            card.created_at = existing.created_at.clone();
        }
        *existing = card.clone();
    } else {
        if card.created_at.is_empty() {
            card.created_at = ts;
        }
        board.cards.push(card.clone());
    }
    write_json_atomic(path, &board)?;
    Ok(card)
}

pub fn upsert_canvas_card(
    root: &Path,
    studio_id: &str,
    room_id: &str,
    card: CanvasCard,
) -> Result<CanvasCard, String> {
    let path = canvas_file_path(root, studio_id, room_id)?;
    upsert_canvas_card_at(&path, card)
}

fn delete_canvas_card_at(path: &Path, card_id: &str) -> Result<(), String> {
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    if !path.exists() {
        return Err(format!("Canvas card '{card_id}' not found"));
    }
    let mut board: CanvasBoard = read_json(path)?;
    let before = board.cards.len();
    board.cards.retain(|c| c.id != card_id);
    if board.cards.len() == before {
        return Err(format!("Canvas card '{card_id}' not found"));
    }
    board
        .edges
        .retain(|e| e.from_card != card_id && e.to_card != card_id);
    write_json_atomic(path, &board)
}

pub fn delete_canvas_card(
    root: &Path,
    studio_id: &str,
    room_id: &str,
    card_id: &str,
) -> Result<(), String> {
    let path = canvas_file_path(root, studio_id, room_id)?;
    delete_canvas_card_at(&path, card_id)
}

fn upsert_canvas_edge_at(path: &Path, mut edge: CanvasEdge) -> Result<CanvasEdge, String> {
    let from_id = edge.from_card.trim().to_string();
    let to_id = edge.to_card.trim().to_string();
    if from_id.is_empty() || to_id.is_empty() {
        return Err("Canvas edge requires both fromCard and toCard".to_string());
    }
    if from_id == to_id {
        return Err("Canvas edge cannot connect a card to itself".to_string());
    }
    edge.from_card = from_id;
    edge.to_card = to_id;

    if edge.from_side.trim().is_empty() {
        edge.from_side = "auto".to_string();
    }
    if edge.to_side.trim().is_empty() {
        edge.to_side = "auto".to_string();
    }
    if !matches!(
        edge.from_side.as_str(),
        "auto" | "top" | "right" | "bottom" | "left"
    ) || !matches!(
        edge.to_side.as_str(),
        "auto" | "top" | "right" | "bottom" | "left"
    ) {
        return Err("Invalid edge anchor side (expected auto, top, right, bottom, or left)".to_string());
    }

    if edge.style.trim().is_empty() {
        edge.style = "solid".to_string();
    }
    if !matches!(edge.style.as_str(), "solid" | "dashed") {
        return Err(format!(
            "Invalid edge style '{}' (expected solid or dashed)",
            edge.style
        ));
    }

    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let mut board: CanvasBoard = if path.exists() {
        read_json(path)?
    } else {
        CanvasBoard::default()
    };

    if !board.cards.iter().any(|c| c.id == edge.from_card) {
        return Err(format!("Source card '{}' not found on canvas", edge.from_card));
    }
    if !board.cards.iter().any(|c| c.id == edge.to_card) {
        return Err(format!("Target card '{}' not found on canvas", edge.to_card));
    }

    if edge.id.trim().is_empty() {
        edge.id = next_id("edg");
    }
    if let Some(existing) = board.edges.iter_mut().find(|e| e.id == edge.id) {
        if edge.created_at.is_empty() {
            edge.created_at = existing.created_at.clone();
        }
        *existing = edge.clone();
    } else {
        if edge.created_at.is_empty() {
            edge.created_at = now_iso();
        }
        board.edges.push(edge.clone());
    }
    write_json_atomic(path, &board)?;
    Ok(edge)
}

pub fn upsert_canvas_edge(
    root: &Path,
    studio_id: &str,
    room_id: &str,
    edge: CanvasEdge,
) -> Result<CanvasEdge, String> {
    let path = canvas_file_path(root, studio_id, room_id)?;
    upsert_canvas_edge_at(&path, edge)
}

fn delete_canvas_edge_at(path: &Path, edge_id: &str) -> Result<(), String> {
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    if !path.exists() {
        return Err(format!("Canvas edge '{edge_id}' not found"));
    }
    let mut board: CanvasBoard = read_json(path)?;
    let before = board.edges.len();
    board.edges.retain(|e| e.id != edge_id);
    if board.edges.len() == before {
        return Err(format!("Canvas edge '{edge_id}' not found"));
    }
    write_json_atomic(path, &board)
}

pub fn delete_canvas_edge(
    root: &Path,
    studio_id: &str,
    room_id: &str,
    edge_id: &str,
) -> Result<(), String> {
    let path = canvas_file_path(root, studio_id, room_id)?;
    delete_canvas_edge_at(&path, edge_id)
}

pub fn get_central_board(root: &Path) -> Result<CanvasBoard, String> {
    get_canvas_at(&root.join("board.json"))
}

pub fn upsert_central_card(root: &Path, card: CanvasCard) -> Result<CanvasCard, String> {
    upsert_canvas_card_at(&root.join("board.json"), card)
}

pub fn delete_central_card(root: &Path, card_id: &str) -> Result<(), String> {
    delete_canvas_card_at(&root.join("board.json"), card_id)
}

pub fn upsert_central_edge(root: &Path, edge: CanvasEdge) -> Result<CanvasEdge, String> {
    upsert_canvas_edge_at(&root.join("board.json"), edge)
}

pub fn delete_central_edge(root: &Path, edge_id: &str) -> Result<(), String> {
    delete_canvas_edge_at(&root.join("board.json"), edge_id)
}

const MAX_MEDIA_BYTES: usize = 20 * 1024 * 1024;

pub fn media_mime_from_ext(ext: &str) -> Option<&'static str> {
    match ext.trim().to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn import_media_into_dir(
    source_path: &str,
    dest_dir: &Path,
    rel_prefix: &str,
) -> Result<ImportedMedia, String> {
    let src = Path::new(source_path.trim());
    if source_path.trim().is_empty() || !src.exists() || !src.is_file() {
        return Err(format!("Source media file not found: '{source_path}'"));
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .ok_or_else(|| "Media file must have a supported extension (.png, .jpg, .jpeg, .webp, .gif, .svg)".to_string())?;
    let mime = media_mime_from_ext(&ext).ok_or_else(|| {
        format!(
            "Unsupported media extension '.{ext}' (expected png, jpg, jpeg, webp, gif, or svg)"
        )
    })?;

    let meta = fs::metadata(src).map_err(|e| format!("Failed to read media metadata: {e}"))?;
    if meta.len() as usize > MAX_MEDIA_BYTES {
        return Err("Media file exceeds 20 MB limit".to_string());
    }
    let bytes = fs::read(src).map_err(|e| format!("Failed to read media file: {e}"))?;

    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .map(slugify)
        .unwrap_or_else(|| "media".to_string());
    let ts = Utc::now().timestamp_millis();
    let seq = ID_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = format!("{stem}-{ts}-{seq}.{ext}");

    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed to create media dir {}: {e}", dest_dir.display()))?;
    let dest_path = dest_dir.join(&file_name);
    fs::write(&dest_path, &bytes)
        .map_err(|e| format!("Failed to write media file {}: {e}", dest_path.display()))?;

    let data_url = format!("data:{mime};base64,{}", encode_base64(&bytes));
    Ok(ImportedMedia {
        relative_path: format!("{rel_prefix}/{file_name}"),
        data_url,
        file_name,
        mime: mime.to_string(),
    })
}

pub fn import_canvas_media(
    root: &Path,
    studio_id: &str,
    room_id: &str,
    source_path: &str,
) -> Result<ImportedMedia, String> {
    let _ = read_room(root, studio_id, room_id)?;
    let media_dir = root
        .join("studios")
        .join(studio_id)
        .join("rooms")
        .join(room_id)
        .join("media");
    import_media_into_dir(source_path, &media_dir, "media")
}

pub fn import_showcase_media(
    root: &Path,
    studio_id: &str,
    room_id: Option<&str>,
    source_path: &str,
) -> Result<ImportedMedia, String> {
    let showcase_dir = showcase_dir_path(root, studio_id, room_id)?;
    let media_dir = showcase_dir.join("media");
    import_media_into_dir(source_path, &media_dir, "showcase/media")
}

pub fn read_workspace_media(
    root: &Path,
    studio_id: &str,
    room_id: Option<&str>,
    relative_path: &str,
) -> Result<String, String> {
    let _ = read_studio(root, studio_id)?;
    let clean_rel = validate_showcase_rel_path(relative_path)?;
    let ext = clean_rel
        .extension()
        .and_then(|e| e.to_str())
        .ok_or_else(|| format!("Media path missing extension: '{relative_path}'"))?;
    let mime = media_mime_from_ext(ext).ok_or_else(|| {
        format!("Unsupported media type '.{ext}' for '{relative_path}'")
    })?;

    let base_dir = if let Some(rid) = room_id.filter(|s| !s.trim().is_empty()) {
        let _ = read_room(root, studio_id, rid)?;
        root.join("studios")
            .join(studio_id)
            .join("rooms")
            .join(rid)
    } else {
        root.join("studios").join(studio_id)
    };

    let candidate = base_dir.join(&clean_rel);
    let target = if candidate.exists() && candidate.is_file() {
        candidate
    } else {
        let showcase_candidate = base_dir.join("showcase").join(&clean_rel);
        if showcase_candidate.exists() && showcase_candidate.is_file() {
            showcase_candidate
        } else {
            return Err(format!("Media file not found: '{relative_path}'"));
        }
    };

    let meta = fs::metadata(&target).map_err(|e| format!("Failed to stat media: {e}"))?;
    if meta.len() as usize > MAX_MEDIA_BYTES {
        return Err("Media file exceeds 20 MB limit".to_string());
    }
    let bytes = fs::read(&target).map_err(|e| format!("Failed to read media file: {e}"))?;
    Ok(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

pub fn import_central_media(root: &Path, source_path: &str) -> Result<ImportedMedia, String> {
    let media_dir = root.join("media");
    import_media_into_dir(source_path, &media_dir, "media")
}

pub fn read_central_media(root: &Path, relative_path: &str) -> Result<String, String> {
    let clean_rel = validate_showcase_rel_path(relative_path)?;
    let ext = clean_rel
        .extension()
        .and_then(|e| e.to_str())
        .ok_or_else(|| format!("Media path missing extension: '{relative_path}'"))?;
    let mime = media_mime_from_ext(ext)
        .ok_or_else(|| format!("Unsupported media type '.{ext}' for '{relative_path}'"))?;

    let target = root.join(&clean_rel);
    if !target.exists() || !target.is_file() {
        return Err(format!("Central media file not found: '{relative_path}'"));
    }
    let meta = fs::metadata(&target).map_err(|e| format!("Failed to stat media: {e}"))?;
    if meta.len() as usize > MAX_MEDIA_BYTES {
        return Err("Media file exceeds 20 MB limit".to_string());
    }
    let bytes = fs::read(&target).map_err(|e| format!("Failed to read media file: {e}"))?;
    Ok(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

fn showcase_dir_path(
    root: &Path,
    studio_id: &str,
    room_id: Option<&str>,
) -> Result<PathBuf, String> {
    let _ = read_studio(root, studio_id)?;
    if let Some(rid) = room_id {
        let _ = read_room(root, studio_id, rid)?;
        Ok(root
            .join("studios")
            .join(studio_id)
            .join("rooms")
            .join(rid)
            .join("showcase"))
    } else {
        Ok(root.join("studios").join(studio_id).join("showcase"))
    }
}

pub fn get_showcase(
    root: &Path,
    studio_id: &str,
    room_id: Option<&str>,
) -> Result<ShowcaseIndex, String> {
    let dir = showcase_dir_path(root, studio_id, room_id)?;
    let index_path = dir.join("showcase.json");
    if !index_path.exists() {
        return Ok(ShowcaseIndex::default());
    }
    read_json(&index_path)
}

#[allow(clippy::too_many_arguments)]
pub fn pin_showcase_item(
    root: &Path,
    studio_id: &str,
    room_id: Option<&str>,
    title: String,
    kind: String,
    summary: String,
    path: Option<String>,
    url: Option<String>,
    artifact_content: Option<String>,
    author: String,
) -> Result<ShowcaseItem, String> {
    let clean_title = title.trim().to_string();
    if clean_title.is_empty() {
        return Err("Showcase title cannot be empty".to_string());
    }
    if !matches!(kind.as_str(), "markdown" | "image" | "link" | "artifact") {
        return Err(format!(
            "Invalid showcase kind '{kind}' (expected markdown, image, link, or artifact)"
        ));
    }

    let dir = showcase_dir_path(root, studio_id, room_id)?;
    let index_path = dir.join("showcase.json");

    let mut validated_rel: Option<PathBuf> = match path.as_deref() {
        Some(p) if !p.trim().is_empty() => Some(validate_showcase_rel_path(p)?),
        _ => None,
    };

    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;

    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create showcase dir: {e}"))?;

    if let Some(content) = artifact_content {
        let rel = match validated_rel {
            Some(r) => r,
            None => {
                let ext = if kind == "markdown" { "md" } else { "txt" };
                let slug = slugify(&clean_title);
                PathBuf::from(format!("{slug}-{}.{ext}", Utc::now().timestamp()))
            }
        };
        let target = dir.join(&rel);
        write_text_atomic(&target, &content)?;
        validated_rel = Some(rel);
    }

    let mut index: ShowcaseIndex = if index_path.exists() {
        read_json(&index_path)?
    } else {
        ShowcaseIndex::default()
    };

    let item = ShowcaseItem {
        id: next_id("shw"),
        title: clean_title,
        kind,
        summary,
        path: validated_rel.map(|p| p.to_string_lossy().to_string()),
        url: url.filter(|u| !u.trim().is_empty()),
        author,
        pinned_at: now_iso(),
        studio_id: studio_id.to_string(),
        room_id: room_id.map(|r| r.to_string()),
    };

    index.items.push(item.clone());
    write_json_atomic(&index_path, &index)?;
    Ok(item)
}

pub fn delete_showcase_item(
    root: &Path,
    studio_id: &str,
    room_id: Option<&str>,
    item_id: &str,
) -> Result<(), String> {
    let dir = showcase_dir_path(root, studio_id, room_id)?;
    let index_path = dir.join("showcase.json");
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    if !index_path.exists() {
        return Err(format!("Showcase item '{item_id}' not found"));
    }
    let mut index: ShowcaseIndex = read_json(&index_path)?;
    let before = index.items.len();
    index.items.retain(|i| i.id != item_id);
    if index.items.len() == before {
        return Err(format!("Showcase item '{item_id}' not found"));
    }
    write_json_atomic(&index_path, &index)
}

fn reconcile_checklist_doc(studio: &Studio, doc: &mut ChecklistDoc) -> bool {
    let mut changed = false;
    for q in &studio.checklist_questions {
        let trimmed = q.trim();
        if trimmed.is_empty() {
            continue;
        }
        let exists = doc
            .items
            .iter()
            .any(|item| item.question.trim().eq_ignore_ascii_case(trimmed));
        if !exists {
            doc.items.push(ChecklistItem {
                id: next_id("chk"),
                question: trimmed.to_string(),
                answer: String::new(),
                status: "open".to_string(),
                updated_by: "system".to_string(),
                updated_at: now_iso(),
            });
            changed = true;
        }
    }
    changed
}

pub fn get_checklist(root: &Path, studio_id: &str) -> Result<ChecklistDoc, String> {
    validate_id(studio_id)?;
    let studio = read_studio(root, studio_id)?;
    let checklist_path = root.join("studios").join(studio_id).join("checklist.json");
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let mut doc: ChecklistDoc = if checklist_path.exists() {
        read_json(&checklist_path)?
    } else {
        ChecklistDoc::default()
    };
    let changed = reconcile_checklist_doc(&studio, &mut doc);
    if changed || !checklist_path.exists() {
        write_json_atomic(&checklist_path, &doc)?;
    }
    Ok(doc)
}

pub fn answer_checklist_item(
    root: &Path,
    studio_id: &str,
    question_id: Option<&str>,
    question: Option<&str>,
    answer: &str,
    status: Option<&str>,
    updated_by: &str,
) -> Result<ChecklistItem, String> {
    validate_id(studio_id)?;
    let eff_status = status.unwrap_or("answered");
    if !matches!(eff_status, "open" | "answered" | "needs-review") {
        return Err(format!(
            "Invalid checklist status '{eff_status}' (expected open, answered, or needs-review)"
        ));
    }

    let studio = read_studio(root, studio_id)?;
    let checklist_path = root.join("studios").join(studio_id).join("checklist.json");
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;
    let mut doc: ChecklistDoc = if checklist_path.exists() {
        read_json(&checklist_path)?
    } else {
        ChecklistDoc::default()
    };
    reconcile_checklist_doc(&studio, &mut doc);

    let idx = if let Some(qid) = question_id.map(str::trim).filter(|s| !s.is_empty()) {
        doc.items.iter().position(|item| item.id == qid)
    } else if let Some(qtext) = question.map(str::trim).filter(|s| !s.is_empty()) {
        doc.items
            .iter()
            .position(|item| item.question.trim().eq_ignore_ascii_case(qtext))
    } else {
        return Err("Either question_id or question must be provided".to_string());
    };

    let item = match idx {
        Some(i) => &mut doc.items[i],
        None => return Err("Checklist item not found".to_string()),
    };

    item.answer = answer.to_string();
    item.status = eff_status.to_string();
    item.updated_by = updated_by.to_string();
    item.updated_at = now_iso();
    let updated = item.clone();

    write_json_atomic(&checklist_path, &doc)?;
    Ok(updated)
}

pub fn add_checklist_question(
    root: &Path,
    studio_id: &str,
    question: &str,
) -> Result<ChecklistDoc, String> {
    validate_id(studio_id)?;
    let clean_q = question.trim();
    if clean_q.is_empty() {
        return Err("Checklist question cannot be empty".to_string());
    }

    let studio_file = root.join("studios").join(studio_id).join("studio.json");
    let checklist_path = root.join("studios").join(studio_id).join("checklist.json");
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;

    if !studio_file.exists() {
        return Err(format!("Studio '{studio_id}' does not exist"));
    }
    let mut studio: Studio = read_json(&studio_file)?;
    if !studio
        .checklist_questions
        .iter()
        .any(|q| q.trim().eq_ignore_ascii_case(clean_q))
    {
        studio.checklist_questions.push(clean_q.to_string());
        studio.updated_at = now_iso();
        write_json_atomic(&studio_file, &studio)?;
    }

    let mut doc: ChecklistDoc = if checklist_path.exists() {
        read_json(&checklist_path)?
    } else {
        ChecklistDoc::default()
    };
    reconcile_checklist_doc(&studio, &mut doc);
    write_json_atomic(&checklist_path, &doc)?;
    Ok(doc)
}

pub fn delete_checklist_item(
    root: &Path,
    studio_id: &str,
    item_id: &str,
) -> Result<ChecklistDoc, String> {
    validate_id(studio_id)?;
    let studio_file = root.join("studios").join(studio_id).join("studio.json");
    let checklist_path = root.join("studios").join(studio_id).join("checklist.json");
    let _guard = workspace_write_lock()
        .lock()
        .map_err(|_| "Workspace write lock poisoned".to_string())?;

    if !studio_file.exists() {
        return Err(format!("Studio '{studio_id}' does not exist"));
    }
    let mut studio: Studio = read_json(&studio_file)?;
    let mut doc: ChecklistDoc = if checklist_path.exists() {
        read_json(&checklist_path)?
    } else {
        ChecklistDoc::default()
    };

    let removed_question = doc
        .items
        .iter()
        .find(|i| i.id == item_id)
        .map(|i| i.question.clone())
        .ok_or_else(|| format!("Checklist item '{item_id}' not found"))?;

    doc.items.retain(|i| i.id != item_id);
    studio
        .checklist_questions
        .retain(|q| !q.trim().eq_ignore_ascii_case(removed_question.trim()));
    studio.updated_at = now_iso();

    write_json_atomic(&studio_file, &studio)?;
    write_json_atomic(&checklist_path, &doc)?;
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{create_room, create_studio, ensure_workspace_initialized};

    #[test]
    fn notes_path_validation_and_crud() {
        assert!(validate_note_filename("plan.md").is_ok());
        assert!(validate_note_filename("../secret.md").is_err());
        assert!(validate_note_filename("sub/plan.md").is_err());
        assert!(validate_note_filename("sub\\plan.md").is_err());
        assert!(validate_note_filename(".hidden.md").is_err());
        assert!(validate_note_filename("plan.txt").is_err());
        assert!(validate_note_filename(".md").is_err());
        assert!(validate_showcase_rel_path("../escape.txt").is_err());
        assert!(validate_showcase_rel_path("/abs/path.png").is_err());
        assert!(validate_showcase_rel_path("sub/artifact.md").is_ok());

        let tmp = std::env::temp_dir().join(format!(
            "arachne-content-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        ensure_workspace_initialized(&tmp).unwrap();
        let st = create_studio(&tmp, "KDP".into(), "book".into(), "#247b50".into()).unwrap();
        let rm = create_room(&tmp, st.studio.id.clone(), "QA".into(), "QA room".into()).unwrap();

        let n1 = write_note(&tmp, &st.studio.id, None, Some("brain"), "strategy.md", "# Strategy")
            .unwrap();
        assert_eq!(n1.scope, "brain");
        let n2 = write_note(
            &tmp,
            &st.studio.id,
            Some(&rm.id),
            Some("room"),
            "notes.md",
            "## Room notes",
        )
        .unwrap();
        assert_eq!(n2.scope, "room");

        let all = list_notes(&tmp, &st.studio.id, Some(&rm.id), Some("all")).unwrap();
        assert_eq!(all.len(), 2);
        let loaded = read_note(&tmp, &st.studio.id, None, Some("brain"), "strategy.md").unwrap();
        assert_eq!(loaded.content, "# Strategy");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn canvas_stagger_showcase_and_checklist_reconcile() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-content-2-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        ensure_workspace_initialized(&tmp).unwrap();
        let st = create_studio(&tmp, "Roblox".into(), "gamepad".into(), "#2563eb".into()).unwrap();
        let rm = create_room(&tmp, st.studio.id.clone(), "Engineering".into(), "".into()).unwrap();

        // Canvas auto-staggering
        let c1 = pin_canvas_card(
            &tmp,
            &st.studio.id,
            &rm.id,
            "text",
            Some("Card 1".into()),
            Some("Body".into()),
            None,
            None,
            None,
            None,
            None,
            "agent:bot".into(),
        )
        .unwrap();
        let c2 = pin_canvas_card(
            &tmp,
            &st.studio.id,
            &rm.id,
            "link",
            Some("Card 2".into()),
            None,
            None,
            Some("https://example.com".into()),
            None,
            None,
            None,
            "agent:bot".into(),
        )
        .unwrap();
        assert_eq!((c1.x, c1.y), (40.0, 40.0));
        assert_eq!((c2.x, c2.y), (280.0, 40.0));

        // Canvas edges: upsert, edit, delete, and cascade cleanup on card delete
        let edge1 = upsert_canvas_edge(
            &tmp,
            &st.studio.id,
            &rm.id,
            CanvasEdge {
                id: String::new(),
                from_card: c1.id.clone(),
                from_side: "auto".into(),
                to_card: c2.id.clone(),
                to_side: "auto".into(),
                label: "depends on".into(),
                colour: "#2dd4bf".into(),
                style: "solid".into(),
                created_at: String::new(),
            },
        )
        .unwrap();
        assert!(!edge1.id.is_empty());
        assert_eq!(get_canvas(&tmp, &st.studio.id, &rm.id).unwrap().edges.len(), 1);

        // Update edge label & style
        let mut updated_edge = edge1.clone();
        updated_edge.label = "feeds into".into();
        updated_edge.style = "dashed".into();
        let saved_edge = upsert_canvas_edge(&tmp, &st.studio.id, &rm.id, updated_edge).unwrap();
        assert_eq!(saved_edge.label, "feeds into");
        assert_eq!(saved_edge.style, "dashed");

        // Self-loop rejected
        assert!(upsert_canvas_edge(
            &tmp,
            &st.studio.id,
            &rm.id,
            CanvasEdge {
                id: String::new(),
                from_card: c1.id.clone(),
                from_side: "auto".into(),
                to_card: c1.id.clone(),
                to_side: "auto".into(),
                label: String::new(),
                colour: String::new(),
                style: "solid".into(),
                created_at: String::new(),
            },
        )
        .is_err());

        // Delete edge directly
        delete_canvas_edge(&tmp, &st.studio.id, &rm.id, &edge1.id).unwrap();
        assert!(get_canvas(&tmp, &st.studio.id, &rm.id)
            .unwrap()
            .edges
            .is_empty());

        // Re-create edge, then delete source card -> edge must cascade-delete
        upsert_canvas_edge(
            &tmp,
            &st.studio.id,
            &rm.id,
            CanvasEdge {
                id: String::new(),
                from_card: c1.id.clone(),
                from_side: "right".into(),
                to_card: c2.id.clone(),
                to_side: "left".into(),
                label: "flow".into(),
                colour: String::new(),
                style: "solid".into(),
                created_at: String::new(),
            },
        )
        .unwrap();
        delete_canvas_card(&tmp, &st.studio.id, &rm.id, &c1.id).unwrap();
        let after_card_del = get_canvas(&tmp, &st.studio.id, &rm.id).unwrap();
        assert_eq!(after_card_del.cards.len(), 1);
        assert!(after_card_del.edges.is_empty());

        // Showcase artifact write
        let sh = pin_showcase_item(
            &tmp,
            &st.studio.id,
            Some(&rm.id),
            "Spec Artifact".into(),
            "markdown".into(),
            "Summary".into(),
            Some("spec.md".into()),
            None,
            Some("# Artifact Body".into()),
            "agent:bot".into(),
        )
        .unwrap();
        assert_eq!(sh.path.as_deref(), Some("spec.md"));
        assert!(tmp
            .join("studios/roblox/rooms/engineering/showcase/spec.md")
            .exists());

        // Checklist lazy reconciliation
        let studio_path = tmp.join("studios/roblox/studio.json");
        let mut studio_obj: Studio = read_json(&studio_path).unwrap();
        studio_obj.checklist_questions = vec!["Is D1 retention tested?".into()];
        write_json_atomic(&studio_path, &studio_obj).unwrap();

        let doc = get_checklist(&tmp, &st.studio.id).unwrap();
        assert_eq!(doc.items.len(), 1);
        assert_eq!(doc.items[0].status, "open");

        let answered = answer_checklist_item(
            &tmp,
            &st.studio.id,
            Some(&doc.items[0].id),
            None,
            "Yes, verified in studio playtest.",
            Some("answered"),
            "agent:bot",
        )
        .unwrap();
        assert_eq!(answered.status, "answered");

        // Add & delete checklist questions
        let after_add = add_checklist_question(&tmp, &st.studio.id, "Are icons packed?").unwrap();
        assert_eq!(after_add.items.len(), 2);
        let new_id = after_add
            .items
            .iter()
            .find(|i| i.question == "Are icons packed?")
            .unwrap()
            .id
            .clone();
        let after_del = delete_checklist_item(&tmp, &st.studio.id, &new_id).unwrap();
        assert_eq!(after_del.items.len(), 1);

        // Toolbelt CRUD
        let updated_studio = crate::workspace::update_studio_toolbelt(
            &tmp,
            &st.studio.id,
            vec![
                "Roblox Studio MCP".into(),
                "  roblox studio mcp  ".into(),
                "PIL Sprite Packer".into(),
                "".into(),
            ],
        )
        .unwrap();
        assert_eq!(
            updated_studio.toolbelt,
            vec!["Roblox Studio MCP", "PIL Sprite Packer"]
        );

        // Media import & read (canvas + showcase) + path traversal rejection
        let src_svg = tmp.join("sample-frame.svg");
        fs::write(&src_svg, "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>").unwrap();
        let imported = import_canvas_media(
            &tmp,
            &st.studio.id,
            &rm.id,
            src_svg.to_str().unwrap(),
        )
        .unwrap();
        assert!(imported.relative_path.starts_with("media/"));
        assert_eq!(imported.mime, "image/svg+xml");
        assert!(imported.data_url.starts_with("data:image/svg+xml;base64,"));

        let loaded_url =
            read_workspace_media(&tmp, &st.studio.id, Some(&rm.id), &imported.relative_path)
                .unwrap();
        assert_eq!(loaded_url, imported.data_url);

        let showcase_imp = import_showcase_media(
            &tmp,
            &st.studio.id,
            None,
            src_svg.to_str().unwrap(),
        )
        .unwrap();
        assert!(showcase_imp.relative_path.starts_with("showcase/media/"));
        let loaded_sh =
            read_workspace_media(&tmp, &st.studio.id, None, &showcase_imp.relative_path).unwrap();
        assert_eq!(loaded_sh, showcase_imp.data_url);

        // Path traversal rejected
        assert!(read_workspace_media(&tmp, &st.studio.id, Some(&rm.id), "../studio.json").is_err());
        assert!(read_workspace_media(&tmp, &st.studio.id, Some(&rm.id), "/etc/passwd").is_err());

        // Central workspace board CRUD + cascade delete + central media
        assert!(get_central_board(&tmp).unwrap().cards.is_empty());
        let cc1 = upsert_central_card(
            &tmp,
            CanvasCard {
                id: String::new(),
                card_type: "text".into(),
                title: "CEO Hub".into(),
                text: Some("Top focus".into()),
                image: None,
                link: None,
                x: 40.0,
                y: 40.0,
                width: 220.0,
                height: 140.0,
                colour: "#2dd4bf".into(),
                author: "human".into(),
                created_at: String::new(),
                updated_at: String::new(),
            },
        )
        .unwrap();
        let cc2 = upsert_central_card(
            &tmp,
            CanvasCard {
                id: String::new(),
                card_type: "text".into(),
                title: "KDP".into(),
                text: None,
                image: None,
                link: None,
                x: 340.0,
                y: 40.0,
                width: 220.0,
                height: 140.0,
                colour: "#247b50".into(),
                author: "human".into(),
                created_at: String::new(),
                updated_at: String::new(),
            },
        )
        .unwrap();
        let ce = upsert_central_edge(
            &tmp,
            CanvasEdge {
                id: String::new(),
                from_card: cc1.id.clone(),
                from_side: "right".into(),
                to_card: cc2.id.clone(),
                to_side: "left".into(),
                label: "priority".into(),
                colour: "#2dd4bf".into(),
                style: "solid".into(),
                created_at: String::new(),
            },
        )
        .unwrap();
        assert_eq!(get_central_board(&tmp).unwrap().edges.len(), 1);
        delete_central_edge(&tmp, &ce.id).unwrap();
        assert!(get_central_board(&tmp).unwrap().edges.is_empty());
        upsert_central_edge(
            &tmp,
            CanvasEdge {
                id: String::new(),
                from_card: cc1.id.clone(),
                from_side: "auto".into(),
                to_card: cc2.id.clone(),
                to_side: "auto".into(),
                label: "cascade".into(),
                colour: String::new(),
                style: "dashed".into(),
                created_at: String::new(),
            },
        )
        .unwrap();
        delete_central_card(&tmp, &cc1.id).unwrap();
        let central_after = get_central_board(&tmp).unwrap();
        assert_eq!(central_after.cards.len(), 1);
        assert!(central_after.edges.is_empty());

        let cm = import_central_media(&tmp, src_svg.to_str().unwrap()).unwrap();
        assert!(cm.relative_path.starts_with("media/"));
        assert_eq!(read_central_media(&tmp, &cm.relative_path).unwrap(), cm.data_url);
        assert!(read_central_media(&tmp, "../arachne.json").is_err());

        let _ = fs::remove_dir_all(&tmp);
    }
}
