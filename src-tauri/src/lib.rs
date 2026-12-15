pub mod activity;
pub mod agents;
pub mod content;
pub mod mcp_server;
pub mod mcp_tools;
pub mod models;
pub mod workspace;

use models::{
    ActivityActor, ActivityEvent, ActivityFeed, Agent, ApprovalItem, JoinSnippet, McpStatus, Room,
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
            list_approvals,
            decide_approval,
            update_agent_assignment,
            remove_agent,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Arachne");
}
