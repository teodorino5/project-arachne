use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArachneConfig {
    pub version: u32,
    pub workspace_name: String,
    pub preset: String,
    pub layout: Vec<String>,
    pub last_opened_at: Option<String>,
    pub last_closed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Studio {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub colour: String,
    pub checklist_questions: Vec<String>,
    pub toolbelt: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub id: String,
    pub name: String,
    pub description: String,
    pub style: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioWithRooms {
    #[serde(flatten)]
    pub studio: Studio,
    pub rooms: Vec<Room>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSnapshot {
    pub workspace_path: String,
    pub config: ArachneConfig,
    pub studios: Vec<StudioWithRooms>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub workspace_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityActor {
    pub kind: String,
    pub id: String,
    pub name: String,
}

impl ActivityActor {
    pub fn human() -> Self {
        Self {
            kind: "human".to_string(),
            id: "human".to_string(),
            name: "You".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEvent {
    pub id: String,
    pub timestamp: String,
    pub kind: String,
    pub actor: ActivityActor,
    pub studio_id: Option<String>,
    pub room_id: Option<String>,
    pub summary: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityFeed {
    pub since_timestamp: Option<String>,
    pub since_count: usize,
    pub unread_by_studio: std::collections::HashMap<String, usize>,
    pub events: Vec<ActivityEvent>,
}
