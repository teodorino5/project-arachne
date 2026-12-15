pub mod activity;
pub mod agents;
pub mod ceo;
pub mod content;
pub mod mcp_server;
pub mod mcp_tools;
pub mod messages;
pub mod models;
pub mod presets;
pub mod seed;
pub mod workspace;

use models::{
    ActivityActor, ActivityEvent, ActivityFeed, AgencyMessage, Agent, ApprovalItem, ArachneConfig,
    CanvasBoard, CanvasCard, CanvasEdge, CharacterVisualSpec, ChecklistDoc, ChecklistItem,
    CommunityManifests, ImportedMedia, JoinSnippet, McpStatus, MorningReport, NoteDocument,
    NoteSummary, PresetManifest, Room, SeedResult, ShowcaseIndex, ShowcaseItem, SpiderwebGraph,
    Studio, StudioWithRooms, WorkspaceEvent, WorkspaceSnapshot,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

pub struct AppState {
    pub workspace_path: Arc<Mutex<PathBuf>>,
    pub session_since: Mutex<Option<String>>,
    pub mcp_handle: mcp_server::McpServerHandle,
}

fn log_and_emit(
    app: &AppHandle,
    root: &std::path::Path,
    kind: &str,
    studio_id: Option<String>,
    room_id: Option<String>,
    summary: String,
    detail: Option<String>,
) {
    if let Ok(event) = activity::append_event(
        root,
        kind,
        ActivityActor::human(),
        studio_id,
        room_id,
        summary,
        detail,
    ) {
        let _ = app.emit("arachne:activity", &event);
    }
}

#[tauri::command]
fn get_workspace_snapshot(state: State<'_, AppState>) -> Result<WorkspaceSnapshot, String> {
    let guard = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?;
    workspace::read_workspace_snapshot(&guard)
}

#[tauri::command]
fn switch_workspace(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<WorkspaceSnapshot, String> {
    let pb = PathBuf::from(path.trim());
    if pb.as_os_str().is_empty() {
        return Err("Workspace path cannot be empty".to_string());
    }
    let (_, since) = workspace::ensure_workspace_initialized(&pb)?;
    workspace::save_workspace_path(&app, &pb)?;
    {
        let mut guard = state
            .workspace_path
            .lock()
            .map_err(|_| "Workspace lock poisoned".to_string())?;
        *guard = pb.clone();
    }
    {
        let mut since_guard = state
            .session_since
            .lock()
            .map_err(|_| "Session lock poisoned".to_string())?;
        *since_guard = since;
    }
    let _ = app.emit("arachne:workspace", true);
    let _ = app.emit("arachne:agents", true);
    let _ = app.emit("arachne:approvals", true);
    workspace::read_workspace_snapshot(&pb)
}

#[tauri::command]
fn create_studio(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    icon: String,
    colour: String,
) -> Result<StudioWithRooms, String> {
    let guard = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?;
    let created = workspace::create_studio(&guard, name, icon, colour)?;
    log_and_emit(
        &app,
        &guard,
        "studio.created",
        Some(created.studio.id.clone()),
        None,
        format!("Created studio {}", created.studio.name),
        None,
    );
    Ok(created)
}

#[tauri::command]
fn update_studio(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: String,
    icon: String,
    colour: String,
) -> Result<Studio, String> {
    let guard = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?;
    let updated = workspace::update_studio(&guard, id, name, icon, colour)?;
    log_and_emit(
        &app,
        &guard,
        "studio.updated",
        Some(updated.id.clone()),
        None,
        format!("Updated studio {}", updated.name),
        None,
    );
    Ok(updated)
}

#[tauri::command]
fn delete_studio(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let guard = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?;
    workspace::delete_studio(&guard, id.clone())?;
    log_and_emit(
        &app,
        &guard,
        "studio.deleted",
        Some(id.clone()),
        None,
        format!("Deleted studio {id}"),
        None,
    );
    Ok(())
}

#[tauri::command]
fn create_room(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    name: String,
    description: String,
) -> Result<Room, String> {
    let guard = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?;
    let room = workspace::create_room(&guard, studio_id.clone(), name, description)?;
    log_and_emit(
        &app,
        &guard,
        "room.created",
        Some(studio_id),
        Some(room.id.clone()),
        format!("Created room {}", room.name),
        if room.description.is_empty() {
            None
        } else {
            Some(room.description.clone())
        },
    );
    Ok(room)
}

#[tauri::command]
fn update_room(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    room_id: String,
    name: String,
    description: String,
) -> Result<Room, String> {
    let guard = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?;
    let room = workspace::update_room(&guard, studio_id.clone(), room_id, name, description)?;
    log_and_emit(
        &app,
        &guard,
        "room.updated",
        Some(studio_id),
        Some(room.id.clone()),
        format!("Updated room {}", room.name),
        None,
    );
    Ok(room)
}

#[tauri::command]
fn delete_room(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    room_id: String,
) -> Result<(), String> {
    let guard = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?;
    workspace::delete_room(&guard, studio_id.clone(), room_id.clone())?;
    log_and_emit(
        &app,
        &guard,
        "room.deleted",
        Some(studio_id),
        Some(room_id.clone()),
        format!("Deleted room {room_id}"),
        None,
    );
    Ok(())
}

#[tauri::command]
fn get_activity_feed(
    state: State<'_, AppState>,
    since_only: bool,
    limit: Option<usize>,
) -> Result<ActivityFeed, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let since_ts = state
        .session_since
        .lock()
        .map_err(|_| "Session lock poisoned".to_string())?
        .clone();

    let unread_events = activity::read_events(&root, since_ts.as_deref(), 500)?;
    let since_count = unread_events.len();
    let unread_by_studio = activity::unread_by_studio(&unread_events);

    let max_items = limit.unwrap_or(100);
    let events = if since_only {
        let mut list = unread_events;
        if max_items > 0 && list.len() > max_items {
            list.truncate(max_items);
        }
        list
    } else {
        activity::read_events(&root, None, max_items)?
    };

    Ok(ActivityFeed {
        since_timestamp: since_ts,
        since_count,
        unread_by_studio,
        events,
    })
}

#[tauri::command]
fn mark_caught_up(state: State<'_, AppState>) -> Result<String, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let ts = workspace::record_last_closed(&root)?;
    let mut since_guard = state
        .session_since
        .lock()
        .map_err(|_| "Session lock poisoned".to_string())?;
    *since_guard = Some(ts.clone());
    Ok(ts)
}

#[tauri::command]
fn log_human_note(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: Option<String>,
    room_id: Option<String>,
    summary: String,
) -> Result<ActivityEvent, String> {
    let clean = summary.trim().to_string();
    if clean.is_empty() {
        return Err("Log entry cannot be empty".to_string());
    }
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let event = activity::append_event(
        &root,
        "human.note",
        ActivityActor::human(),
        studio_id,
        room_id,
        clean,
        None,
    )?;
    let _ = app.emit("arachne:activity", &event);
    Ok(event)
}

#[tauri::command]
fn get_mcp_status(state: State<'_, AppState>) -> Result<McpStatus, String> {
    Ok(state.mcp_handle.status())
}

#[tauri::command]
fn get_join_snippet(
    state: State<'_, AppState>,
    studio_id: Option<String>,
    room_id: Option<String>,
) -> Result<JoinSnippet, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let status = state.mcp_handle.status();
    agents::build_join_snippet(&root, &status, studio_id.as_deref(), room_id.as_deref())
}

#[tauri::command]
fn list_agents(state: State<'_, AppState>) -> Result<Vec<Agent>, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    agents::list_agents(&root)
}

#[tauri::command]
fn list_room_agents(
    state: State<'_, AppState>,
    studio_id: String,
    room_id: Option<String>,
) -> Result<Vec<Agent>, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    agents::list_room_agents(&root, &studio_id, room_id.as_deref())
}

#[tauri::command]
fn update_agent_character(
    app: AppHandle,
    state: State<'_, AppState>,
    agent_id: String,
    visual_spec: CharacterVisualSpec,
) -> Result<Agent, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let updated = agents::update_agent_character_human(&root, &agent_id, visual_spec)?;
    let _ = app.emit("arachne:agents", true);
    if let Ok(events) = activity::read_events(&root, None, 1) {
        if let Some(latest) = events.first() {
            let _ = app.emit("arachne:activity", latest);
        }
    }
    Ok(updated)
}

#[tauri::command]
fn list_approvals(state: State<'_, AppState>) -> Result<Vec<ApprovalItem>, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let mut items = agents::list_approvals(&root)?.items;
    items.reverse();
    Ok(items)
}

#[tauri::command]
fn decide_approval(
    app: AppHandle,
    state: State<'_, AppState>,
    approval_id: String,
    decision: String,
    note: Option<String>,
) -> Result<ApprovalItem, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let (item, updated_agent) = agents::decide_approval(&root, &approval_id, &decision, note)?;
    let _ = app.emit("arachne:approvals", true);
    if updated_agent.is_some() {
        let _ = app.emit("arachne:agents", true);
    }
    if let Ok(events) = activity::read_events(&root, None, 1) {
        if let Some(latest) = events.first() {
            let _ = app.emit("arachne:activity", latest);
        }
    }
    Ok(item)
}

#[tauri::command]
fn update_agent_assignment(
    app: AppHandle,
    app_state: State<'_, AppState>,
    agent_id: String,
    studio_id: Option<String>,
    room_id: Option<String>,
    state: Option<String>,
    status_line: Option<String>,
) -> Result<Agent, String> {
    let root = app_state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let updated =
        agents::update_agent_assignment(&root, &agent_id, studio_id, room_id, state, status_line)?;
    let _ = app.emit("arachne:agents", true);
    Ok(updated)
}

#[tauri::command]
fn remove_agent(
    app: AppHandle,
    state: State<'_, AppState>,
    agent_id: String,
) -> Result<(), String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    agents::remove_agent(&root, &agent_id)?;
    let _ = app.emit("arachne:agents", true);
    let _ = app.emit("arachne:approvals", true);
    Ok(())
}

#[tauri::command]
fn list_presets(state: State<'_, AppState>) -> Result<Vec<PresetManifest>, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    presets::list_presets(&root)
}

#[tauri::command]
fn set_active_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    preset_id: String,
) -> Result<ArachneConfig, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let cfg = presets::set_active_preset(&root, &preset_id)?;
    let _ = app.emit("arachne:workspace", true);
    if let Ok(events) = activity::read_events(&root, None, 1) {
        if let Some(latest) = events.first() {
            let _ = app.emit("arachne:activity", latest);
        }
    }
    Ok(cfg)
}

#[tauri::command]
fn save_custom_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    manifest: PresetManifest,
) -> Result<PresetManifest, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let saved = presets::save_custom_preset(&root, manifest)?;
    let _ = app.emit("arachne:workspace", true);
    if let Ok(events) = activity::read_events(&root, None, 1) {
        if let Some(latest) = events.first() {
            let _ = app.emit("arachne:activity", latest);
        }
    }
    Ok(saved)
}

#[tauri::command]
fn delete_custom_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    preset_id: String,
) -> Result<(), String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    presets::delete_custom_preset(&root, &preset_id)?;
    let _ = app.emit("arachne:workspace", true);
    if let Ok(events) = activity::read_events(&root, None, 1) {
        if let Some(latest) = events.first() {
            let _ = app.emit("arachne:activity", latest);
        }
    }
    Ok(())
}

#[tauri::command]
fn list_community_manifests(state: State<'_, AppState>) -> Result<CommunityManifests, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    presets::list_community_manifests(&root)
}

#[tauri::command]
fn set_room_style(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    room_id: String,
    style: String,
) -> Result<Room, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let room = presets::set_room_style(&root, &studio_id, &room_id, &style)?;
    let _ = app.emit("arachne:workspace", true);
    if let Ok(events) = activity::read_events(&root, None, 1) {
        if let Some(latest) = events.first() {
            let _ = app.emit("arachne:activity", latest);
        }
    }
    Ok(room)
}

#[tauri::command]
fn list_notes(
    state: State<'_, AppState>,
    studio_id: String,
    room_id: Option<String>,
    scope: Option<String>,
) -> Result<Vec<NoteSummary>, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::list_notes(&root, &studio_id, room_id.as_deref(), scope.as_deref())
}

#[tauri::command]
fn read_note(
    state: State<'_, AppState>,
    studio_id: String,
    room_id: Option<String>,
    scope: Option<String>,
    filename: String,
) -> Result<NoteDocument, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::read_note(
        &root,
        &studio_id,
        room_id.as_deref(),
        scope.as_deref(),
        &filename,
    )
}

#[tauri::command]
fn write_note(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    room_id: Option<String>,
    scope: Option<String>,
    filename: String,
    content: String,
) -> Result<NoteDocument, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let doc = crate::content::write_note(
        &root,
        &studio_id,
        room_id.as_deref(),
        scope.as_deref(),
        &filename,
        &content,
    )?;
    log_and_emit(
        &app,
        &root,
        "note.written",
        Some(studio_id),
        doc.room_id.clone(),
        format!("Saved {} note {}", doc.scope, doc.filename),
        None,
    );
    Ok(doc)
}

#[tauri::command]
fn delete_note(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    room_id: Option<String>,
    scope: Option<String>,
    filename: String,
) -> Result<(), String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::delete_note(
        &root,
        &studio_id,
        room_id.as_deref(),
        scope.as_deref(),
        &filename,
    )?;
    log_and_emit(
        &app,
        &root,
        "note.deleted",
        Some(studio_id),
        room_id,
        format!("Deleted note {filename}"),
        None,
    );
    Ok(())
}

#[tauri::command]
fn get_canvas(
    state: State<'_, AppState>,
    studio_id: String,
    room_id: String,
) -> Result<CanvasBoard, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::get_canvas(&root, &studio_id, &room_id)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
fn pin_canvas_card(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    room_id: String,
    card_type: String,
    title: Option<String>,
    text: Option<String>,
    image: Option<String>,
    link: Option<String>,
    x: Option<f64>,
    y: Option<f64>,
    colour: Option<String>,
) -> Result<CanvasCard, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let card = content::pin_canvas_card(
        &root,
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
        "human".to_string(),
    )?;
    log_and_emit(
        &app,
        &root,
        "canvas.pinned",
        Some(studio_id),
        Some(room_id),
        format!(
            "Pinned canvas card {}",
            if card.title.is_empty() {
                card.card_type.as_str()
            } else {
                card.title.as_str()
            }
        ),
        None,
    );
    Ok(card)
}

#[tauri::command]
fn upsert_canvas_card(
    state: State<'_, AppState>,
    studio_id: String,
    room_id: String,
    card: CanvasCard,
) -> Result<CanvasCard, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::upsert_canvas_card(&root, &studio_id, &room_id, card)
}

#[tauri::command]
fn delete_canvas_card(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    room_id: String,
    card_id: String,
) -> Result<(), String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::delete_canvas_card(&root, &studio_id, &room_id, &card_id)?;
    log_and_emit(
        &app,
        &root,
        "canvas.deleted",
        Some(studio_id),
        Some(room_id),
        format!("Removed canvas card {card_id}"),
        None,
    );
    Ok(())
}

#[tauri::command]
fn upsert_canvas_edge(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    room_id: String,
    edge: CanvasEdge,
) -> Result<CanvasEdge, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let saved = content::upsert_canvas_edge(&root, &studio_id, &room_id, edge)?;
    log_and_emit(
        &app,
        &root,
        "canvas.edge_upserted",
        Some(studio_id),
        Some(room_id),
        if saved.label.trim().is_empty() {
            format!("Connected canvas cards {} -> {}", saved.from_card, saved.to_card)
        } else {
            format!("Connected canvas cards ({})", saved.label.trim())
        },
        None,
    );
    Ok(saved)
}

#[tauri::command]
fn delete_canvas_edge(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    room_id: String,
    edge_id: String,
) -> Result<(), String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::delete_canvas_edge(&root, &studio_id, &room_id, &edge_id)?;
    log_and_emit(
        &app,
        &root,
        "canvas.edge_deleted",
        Some(studio_id),
        Some(room_id),
        format!("Removed canvas connection {edge_id}"),
        None,
    );
    Ok(())
}

#[tauri::command]
fn import_canvas_media(
    state: State<'_, AppState>,
    studio_id: String,
    room_id: String,
    source_path: String,
) -> Result<ImportedMedia, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::import_canvas_media(&root, &studio_id, &room_id, &source_path)
}

#[tauri::command]
fn import_showcase_media(
    state: State<'_, AppState>,
    studio_id: String,
    room_id: Option<String>,
    source_path: String,
) -> Result<ImportedMedia, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::import_showcase_media(&root, &studio_id, room_id.as_deref(), &source_path)
}

#[tauri::command]
fn read_workspace_media(
    state: State<'_, AppState>,
    studio_id: String,
    room_id: Option<String>,
    relative_path: String,
) -> Result<String, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::read_workspace_media(&root, &studio_id, room_id.as_deref(), &relative_path)
}

#[tauri::command]
fn get_central_board(state: State<'_, AppState>) -> Result<CanvasBoard, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::get_central_board(&root)
}

#[tauri::command]
fn upsert_central_card(
    state: State<'_, AppState>,
    card: CanvasCard,
) -> Result<CanvasCard, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::upsert_central_card(&root, card)
}

#[tauri::command]
fn delete_central_card(
    app: AppHandle,
    state: State<'_, AppState>,
    card_id: String,
) -> Result<(), String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::delete_central_card(&root, &card_id)?;
    log_and_emit(
        &app,
        &root,
        "board.card_deleted",
        None,
        None,
        format!("Removed central board card {card_id}"),
        None,
    );
    Ok(())
}

#[tauri::command]
fn upsert_central_edge(
    app: AppHandle,
    state: State<'_, AppState>,
    edge: CanvasEdge,
) -> Result<CanvasEdge, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let saved = content::upsert_central_edge(&root, edge)?;
    log_and_emit(
        &app,
        &root,
        "board.edge_upserted",
        None,
        None,
        if saved.label.trim().is_empty() {
            format!("Connected central board cards {} -> {}", saved.from_card, saved.to_card)
        } else {
            format!("Connected central board cards ({})", saved.label.trim())
        },
        None,
    );
    Ok(saved)
}

#[tauri::command]
fn delete_central_edge(
    app: AppHandle,
    state: State<'_, AppState>,
    edge_id: String,
) -> Result<(), String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::delete_central_edge(&root, &edge_id)?;
    log_and_emit(
        &app,
        &root,
        "board.edge_deleted",
        None,
        None,
        format!("Removed central board connection {edge_id}"),
        None,
    );
    Ok(())
}

#[tauri::command]
fn import_central_media(
    state: State<'_, AppState>,
    source_path: String,
) -> Result<ImportedMedia, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::import_central_media(&root, &source_path)
}

#[tauri::command]
fn read_central_media(
    state: State<'_, AppState>,
    relative_path: String,
) -> Result<String, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::read_central_media(&root, &relative_path)
}

#[tauri::command]
fn get_showcase(
    state: State<'_, AppState>,
    studio_id: String,
    room_id: Option<String>,
) -> Result<ShowcaseIndex, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::get_showcase(&root, &studio_id, room_id.as_deref())
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
fn pin_showcase_item(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    room_id: Option<String>,
    title: String,
    kind: String,
    summary: String,
    path: Option<String>,
    url: Option<String>,
    artifact_content: Option<String>,
) -> Result<ShowcaseItem, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let item = content::pin_showcase_item(
        &root,
        &studio_id,
        room_id.as_deref(),
        title,
        kind,
        summary,
        path,
        url,
        artifact_content,
        "human".to_string(),
    )?;
    log_and_emit(
        &app,
        &root,
        "showcase.pinned",
        Some(studio_id),
        room_id,
        format!("Pinned showcase item {}", item.title),
        None,
    );
    Ok(item)
}

#[tauri::command]
fn delete_showcase_item(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    room_id: Option<String>,
    item_id: String,
) -> Result<(), String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::delete_showcase_item(&root, &studio_id, room_id.as_deref(), &item_id)?;
    log_and_emit(
        &app,
        &root,
        "showcase.deleted",
        Some(studio_id),
        room_id,
        format!("Removed showcase item {item_id}"),
        None,
    );
    Ok(())
}

#[tauri::command]
fn get_checklist(state: State<'_, AppState>, studio_id: String) -> Result<ChecklistDoc, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    content::get_checklist(&root, &studio_id)
}

#[tauri::command]
fn answer_checklist_item(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    question_id: Option<String>,
    question: Option<String>,
    answer: String,
    status: Option<String>,
) -> Result<ChecklistItem, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let item = content::answer_checklist_item(
        &root,
        &studio_id,
        question_id.as_deref(),
        question.as_deref(),
        &answer,
        status.as_deref(),
        "human",
    )?;
    log_and_emit(
        &app,
        &root,
        "checklist.updated",
        Some(studio_id),
        None,
        format!("Updated checklist: {}", item.question),
        None,
    );
    Ok(item)
}

#[tauri::command]
fn add_checklist_question(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    question: String,
) -> Result<ChecklistDoc, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let doc = content::add_checklist_question(&root, &studio_id, &question)?;
    let _ = app.emit("arachne:workspace", true);
    log_and_emit(
        &app,
        &root,
        "checklist.question_added",
        Some(studio_id),
        None,
        format!("Added checklist question: {}", question.trim()),
        None,
    );
    Ok(doc)
}

#[tauri::command]
fn delete_checklist_item(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    item_id: String,
) -> Result<ChecklistDoc, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let doc = content::delete_checklist_item(&root, &studio_id, &item_id)?;
    let _ = app.emit("arachne:workspace", true);
    log_and_emit(
        &app,
        &root,
        "checklist.deleted",
        Some(studio_id),
        None,
        format!("Removed checklist item {item_id}"),
        None,
    );
    Ok(doc)
}

#[tauri::command]
fn update_studio_toolbelt(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: String,
    toolbelt: Vec<String>,
) -> Result<Studio, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let studio = workspace::update_studio_toolbelt(&root, &studio_id, toolbelt)?;
    let _ = app.emit("arachne:workspace", true);
    log_and_emit(
        &app,
        &root,
        "studio.toolbelt_updated",
        Some(studio_id),
        None,
        format!("Updated toolbelt for {}", studio.name),
        None,
    );
    Ok(studio)
}

#[tauri::command]
fn get_ceo_report(
    state: State<'_, AppState>,
    stale_days: Option<i64>,
    window_hours: Option<i64>,
) -> Result<MorningReport, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    ceo::generate_morning_report(&root, stale_days, window_hours)
}

#[tauri::command]
fn get_spiderweb_graph(
    state: State<'_, AppState>,
    stale_days: Option<i64>,
) -> Result<SpiderwebGraph, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    ceo::build_spiderweb_graph(&root, stale_days)
}

#[tauri::command]
fn update_workspace_layout(
    app: AppHandle,
    state: State<'_, AppState>,
    layout: Vec<String>,
    hidden_widgets: Vec<String>,
) -> Result<ArachneConfig, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let cfg = workspace::update_workspace_layout(&root, layout, hidden_widgets)?;
    let _ = app.emit("arachne:workspace", true);
    Ok(cfg)
}

#[tauri::command]
fn update_workspace_preferences(
    app: AppHandle,
    state: State<'_, AppState>,
    workspace_name: Option<String>,
    density: Option<String>,
    stale_days: Option<i64>,
    accent_override: Option<String>,
) -> Result<ArachneConfig, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let cfg = workspace::update_workspace_preferences(
        &root,
        workspace_name,
        density,
        stale_days,
        accent_override,
    )?;
    let _ = app.emit("arachne:workspace", true);
    Ok(cfg)
}

#[tauri::command]
fn seed_default_studios(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SeedResult, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let result = seed::seed_default_studios(&root)?;
    if !result.created_studios.is_empty() {
        let _ = app.emit("arachne:workspace", true);
        let _ = app.emit("arachne:agents", true);
        if let Ok(events) = activity::read_events(&root, None, 1) {
            if let Some(latest) = events.first() {
                let _ = app.emit("arachne:activity", latest);
            }
        }
    }
    Ok(result)
}

#[tauri::command]
fn list_room_messages(
    state: State<'_, AppState>,
    studio_id: Option<String>,
    room_id: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<AgencyMessage>, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    messages::list_messages(
        &root,
        studio_id.as_deref(),
        room_id.as_deref(),
        None,
        limit.unwrap_or(100),
    )
}

#[tauri::command]
fn post_human_message(
    app: AppHandle,
    state: State<'_, AppState>,
    studio_id: Option<String>,
    room_id: Option<String>,
    text: String,
    to_agent_id: Option<String>,
) -> Result<AgencyMessage, String> {
    let root = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?
        .clone();
    let msg = messages::post_message(
        &root,
        studio_id.as_deref(),
        room_id.as_deref(),
        "human".to_string(),
        "You".to_string(),
        "human".to_string(),
        to_agent_id,
        None,
        text,
    )?;
    let _ = app.emit("arachne:messages", &msg);
    log_and_emit(
        &app,
        &root,
        "agency.message",
        msg.studio_id.clone(),
        msg.room_id.clone(),
        format!("You: {}", msg.text.chars().take(100).collect::<String>()),
        None,
    );
    Ok(msg)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let initial_path = workspace::load_saved_workspace_path(app.handle())?;
            let (cfg, since) = workspace::ensure_workspace_initialized(&initial_path)?;
            let shared_path = Arc::new(Mutex::new(initial_path));

            let app_handle = app.handle().clone();
            let event_hook: mcp_server::EventHook = Arc::new(move |evt| match evt {
                WorkspaceEvent::AgentsChanged => {
                    let _ = app_handle.emit("arachne:agents", true);
                }
                WorkspaceEvent::ApprovalsChanged => {
                    let _ = app_handle.emit("arachne:approvals", true);
                }
                WorkspaceEvent::WorkspaceChanged => {
                    let _ = app_handle.emit("arachne:workspace", true);
                }
                WorkspaceEvent::ActivityAdded(event) => {
                    let _ = app_handle.emit("arachne:activity", &event);
                }
                WorkspaceEvent::MessagesChanged(msg) => {
                    let _ = app_handle.emit("arachne:messages", &msg);
                }
            });

            let mcp_handle = mcp_server::start_mcp_server(
                shared_path.clone(),
                cfg.mcp_port,
                cfg.mcp_enabled,
                event_hook,
            )
            .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;

            app.manage(AppState {
                workspace_path: shared_path,
                session_since: Mutex::new(since),
                mcp_handle,
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed) {
                if let Some(state) = window.app_handle().try_state::<AppState>() {
                    if let Ok(guard) = state.workspace_path.lock() {
                        let _ = workspace::record_last_closed(&guard);
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_workspace_snapshot,
            switch_workspace,
            create_studio,
            update_studio,
            delete_studio,
            create_room,
            update_room,
            delete_room,
            get_activity_feed,
            mark_caught_up,
            log_human_note,
            get_mcp_status,
            get_join_snippet,
            list_agents,
            list_room_agents,
            update_agent_character,
            list_approvals,
            decide_approval,
            update_agent_assignment,
            remove_agent,
            list_presets,
            set_active_preset,
            save_custom_preset,
            delete_custom_preset,
            list_community_manifests,
            set_room_style,
            list_notes,
            read_note,
            write_note,
            delete_note,
            get_canvas,
            pin_canvas_card,
            upsert_canvas_card,
            delete_canvas_card,
            upsert_canvas_edge,
            delete_canvas_edge,
            import_canvas_media,
            import_showcase_media,
            read_workspace_media,
            get_central_board,
            upsert_central_card,
            delete_central_card,
            upsert_central_edge,
            delete_central_edge,
            import_central_media,
            read_central_media,
            get_showcase,
            pin_showcase_item,
            delete_showcase_item,
            get_checklist,
            answer_checklist_item,
            add_checklist_question,
            delete_checklist_item,
            update_studio_toolbelt,
            get_ceo_report,
            get_spiderweb_graph,
            update_workspace_layout,
            update_workspace_preferences,
            seed_default_studios,
            list_room_messages,
            post_human_message,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Arachne");
}
