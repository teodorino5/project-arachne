mod models;
mod workspace;

use models::{Room, Studio, StudioWithRooms, WorkspaceSnapshot};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};

pub struct AppState {
    pub workspace_path: Mutex<PathBuf>,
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
    workspace::ensure_workspace_initialized(&pb)?;
    workspace::save_workspace_path(&app, &pb)?;
    let mut guard = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?;
    *guard = pb.clone();
    workspace::read_workspace_snapshot(&pb)
}

#[tauri::command]
fn create_studio(
    state: State<'_, AppState>,
    name: String,
    icon: String,
    colour: String,
) -> Result<StudioWithRooms, String> {
    let guard = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?;
    workspace::create_studio(&guard, name, icon, colour)
}

#[tauri::command]
fn update_studio(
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
    workspace::update_studio(&guard, id, name, icon, colour)
}

#[tauri::command]
fn delete_studio(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let guard = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?;
    workspace::delete_studio(&guard, id)
}

#[tauri::command]
fn create_room(
    state: State<'_, AppState>,
    studio_id: String,
    name: String,
    description: String,
) -> Result<Room, String> {
    let guard = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?;
    workspace::create_room(&guard, studio_id, name, description)
}

#[tauri::command]
fn update_room(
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
    workspace::update_room(&guard, studio_id, room_id, name, description)
}

#[tauri::command]
fn delete_room(
    state: State<'_, AppState>,
    studio_id: String,
    room_id: String,
) -> Result<(), String> {
    let guard = state
        .workspace_path
        .lock()
        .map_err(|_| "Workspace lock poisoned".to_string())?;
    workspace::delete_room(&guard, studio_id, room_id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let initial_path = workspace::load_saved_workspace_path(app.handle())?;
            workspace::ensure_workspace_initialized(&initial_path)?;
            app.manage(AppState {
                workspace_path: Mutex::new(initial_path),
            });
            Ok(())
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running Arachne");
}
