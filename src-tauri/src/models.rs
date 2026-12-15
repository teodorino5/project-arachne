use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn default_mcp_port() -> u16 {
    43110
}

fn default_true() -> bool {
    true
}

fn default_density() -> String {
    "comfortable".to_string()
}

fn default_stale_days() -> i64 {
    7
}

fn default_body() -> String {
    "hoodie".to_string()
}

fn default_primary_colour() -> String {
    "#247b50".to_string()
}

fn default_secondary_colour() -> String {
    "#e5e5e1".to_string()
}

fn default_skin_tone() -> String {
    "#f1c27d".to_string()
}

fn default_hair_style() -> String {
    "short".to_string()
}

fn default_hair_colour() -> String {
    "#2c221e".to_string()
}

fn default_accessory() -> String {
    "none".to_string()
}

fn default_prop() -> String {
    "laptop".to_string()
}

fn default_client_type() -> String {
    "claude-chat".to_string()
}

fn default_agent_state() -> String {
    "idle".to_string()
}

fn default_pending() -> String {
    "pending".to_string()
}

fn default_card_width() -> f64 {
    220.0
}

fn default_card_height() -> f64 {
    140.0
}

fn default_card_colour() -> String {
    "#ffffff".to_string()
}

fn default_edge_side() -> String {
    "auto".to_string()
}

fn default_edge_style() -> String {
    "solid".to_string()
}

fn default_checklist_status() -> String {
    "open".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArachneConfig {
    pub version: u32,
    pub workspace_name: String,
    pub preset: String,
    pub layout: Vec<String>,
    #[serde(default)]
    pub hidden_widgets: Vec<String>,
    #[serde(default = "default_mcp_port")]
    pub mcp_port: u16,
    #[serde(default = "default_true")]
    pub mcp_enabled: bool,
    #[serde(default = "default_density")]
    pub density: String,
    #[serde(default = "default_stale_days")]
    pub stale_days: i64,
    #[serde(default)]
    pub accent_override: Option<String>,
    pub last_opened_at: Option<String>,
    pub last_closed_at: Option<String>,
}

pub type WorkspaceConfig = ArachneConfig;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Studio {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub colour: String,
    #[serde(default)]
    pub checklist_questions: Vec<String>,
    #[serde(default)]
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

    pub fn agent(id: &str, name: &str) -> Self {
        Self {
            kind: "agent".to_string(),
            id: id.to_string(),
            name: name.to_string(),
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CharacterVisualSpec {
    #[serde(default = "default_body")]
    pub body: String,
    #[serde(default = "default_primary_colour")]
    pub primary_colour: String,
    #[serde(default = "default_secondary_colour")]
    pub secondary_colour: String,
    #[serde(default = "default_skin_tone")]
    pub skin_tone: String,
    #[serde(default = "default_hair_style")]
    pub hair_style: String,
    #[serde(default = "default_hair_colour")]
    pub hair_colour: String,
    #[serde(default = "default_accessory")]
    pub accessory: String,
    #[serde(default = "default_prop")]
    pub prop: String,
}

impl Default for CharacterVisualSpec {
    fn default() -> Self {
        Self {
            body: default_body(),
            primary_colour: default_primary_colour(),
            secondary_colour: default_secondary_colour(),
            skin_tone: default_skin_tone(),
            hair_style: default_hair_style(),
            hair_colour: default_hair_colour(),
            accessory: default_accessory(),
            prop: default_prop(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: String,
    pub name: String,
    #[serde(default = "default_client_type")]
    pub client_type: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub studio_id: Option<String>,
    #[serde(default)]
    pub room_id: Option<String>,
    #[serde(default = "default_agent_state")]
    pub state: String,
    #[serde(default)]
    pub status_line: String,
    #[serde(default = "default_pending")]
    pub approval_status: String,
    #[serde(default)]
    pub visual_spec: CharacterVisualSpec,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub last_heartbeat: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalItem {
    pub id: String,
    pub kind: String,
    pub agent_id: String,
    pub agent_name: String,
    #[serde(default)]
    pub studio_id: Option<String>,
    #[serde(default)]
    pub room_id: Option<String>,
    pub action_title: String,
    pub summary: String,
    #[serde(default)]
    pub payload: Option<serde_json::Value>,
    pub status: String,
    #[serde(default)]
    pub decision_note: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub decided_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalsDoc {
    #[serde(default)]
    pub items: Vec<ApprovalItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasCard {
    pub id: String,
    #[serde(rename = "type")]
    pub card_type: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default = "default_card_width")]
    pub width: f64,
    #[serde(default = "default_card_height")]
    pub height: f64,
    #[serde(default = "default_card_colour")]
    pub colour: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasEdge {
    #[serde(default)]
    pub id: String,
    pub from_card: String,
    #[serde(default = "default_edge_side")]
    pub from_side: String,
    pub to_card: String,
    #[serde(default = "default_edge_side")]
    pub to_side: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub colour: String,
    #[serde(default = "default_edge_style")]
    pub style: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CanvasBoard {
    #[serde(default)]
    pub cards: Vec<CanvasCard>,
    #[serde(default)]
    pub edges: Vec<CanvasEdge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShowcaseItem {
    pub id: String,
    pub title: String,
    pub kind: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub author: String,
    pub pinned_at: String,
    pub studio_id: String,
    #[serde(default)]
    pub room_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ShowcaseIndex {
    #[serde(default)]
    pub items: Vec<ShowcaseItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistItem {
    pub id: String,
    pub question: String,
    #[serde(default)]
    pub answer: String,
    #[serde(default = "default_checklist_status")]
    pub status: String,
    #[serde(default)]
    pub updated_by: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistDoc {
    #[serde(default)]
    pub items: Vec<ChecklistItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSummary {
    pub filename: String,
    pub scope: String,
    pub studio_id: String,
    pub room_id: Option<String>,
    pub bytes: usize,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteDocument {
    pub filename: String,
    pub scope: String,
    pub studio_id: String,
    pub room_id: Option<String>,
    pub content: String,
    pub bytes: usize,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpStatus {
    pub enabled: bool,
    pub running: bool,
    pub port: u16,
    pub url: String,
    pub mcp_url: String,
    pub sse_url: String,
    pub rest_url: String,
    pub started_at: Option<String>,
    pub active_sse_clients: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinSnippet {
    pub mcp_url: String,
    pub sse_url: String,
    pub rest_url: String,
    pub stdio_command: String,
    pub claude_desktop_config: String,
    pub claude_chat_prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PresetPalette {
    pub floor_light: String,
    pub floor_dark: String,
    pub wall: String,
    pub trim: String,
    pub desk: String,
    pub desk_top: String,
    pub accent: String,
}

fn default_agent_renderer() -> String {
    "pixel-character".to_string()
}

fn default_room_renderer() -> String {
    "pixel-office".to_string()
}

fn default_spiderweb_style() -> String {
    "classic".to_string()
}

fn default_source_dir() -> String {
    "presets".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PresetManifest {
    pub id: String,
    pub name: String,
    pub version: u32,
    pub description: String,
    pub author: String,
    pub frame_ms: u64,
    pub palette: PresetPalette,
    #[serde(default)]
    pub room_styles: Vec<String>,
    #[serde(default = "default_agent_renderer")]
    pub agent_renderer: String,
    #[serde(default = "default_room_renderer")]
    pub room_renderer: String,
    #[serde(default = "default_spiderweb_style")]
    pub spiderweb_style: String,
    #[serde(default)]
    pub ui_tokens: HashMap<String, String>,
    #[serde(default = "default_source_dir")]
    pub source_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityManifest {
    pub id: String,
    pub name: String,
    pub version: u32,
    pub description: String,
    pub author: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub palette: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CommunityManifests {
    #[serde(default)]
    pub presets: Vec<PresetManifest>,
    #[serde(default)]
    pub skills: Vec<CommunityManifest>,
    #[serde(default)]
    pub themes: Vec<CommunityManifest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CeoAlert {
    pub id: String,
    pub severity: String,
    pub kind: String,
    pub title: String,
    pub summary: String,
    pub studio_id: Option<String>,
    pub room_id: Option<String>,
    pub agent_id: Option<String>,
    pub days_stale: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleSuggestion {
    pub id: String,
    pub title: String,
    pub cadence: String,
    pub reason: String,
    pub studio_id: Option<String>,
    pub room_id: Option<String>,
    pub event_kind: String,
    pub occurrences: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioDigest {
    pub studio_id: String,
    pub studio_name: String,
    pub colour: String,
    pub recent_events: usize,
    pub active_agents: usize,
    pub blocked_agents: usize,
    pub open_checklist_items: usize,
    pub last_activity_at: Option<String>,
    pub days_since_activity: Option<i64>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MorningReport {
    pub generated_at: String,
    pub window_hours: i64,
    pub stale_threshold_days: i64,
    pub headline: String,
    pub total_events_window: usize,
    pub total_studios: usize,
    pub total_agents: usize,
    pub active_agents: usize,
    pub blocked_agents: usize,
    pub pending_approvals: usize,
    pub open_checklist_items: usize,
    pub stale_studios: usize,
    pub alerts: Vec<CeoAlert>,
    pub suggestions: Vec<ScheduleSuggestion>,
    pub studio_digests: Vec<StudioDigest>,
    pub markdown_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpiderwebNode {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub studio_id: Option<String>,
    pub room_id: Option<String>,
    pub colour: String,
    pub health: String,
    pub glow: f64,
    pub agent_count: usize,
    pub active_agent_count: usize,
    pub blocked_agent_count: usize,
    pub recent_events: usize,
    pub last_activity_at: Option<String>,
    pub days_stale: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpiderwebEdge {
    pub from: String,
    pub to: String,
    pub health: String,
    pub glow: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpiderwebGraph {
    pub generated_at: String,
    pub stale_threshold_days: i64,
    pub nodes: Vec<SpiderwebNode>,
    pub edges: Vec<SpiderwebEdge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedMedia {
    pub relative_path: String,
    pub data_url: String,
    pub file_name: String,
    pub mime: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeedResult {
    pub created_studios: Vec<String>,
    pub skipped_studios: Vec<String>,
    pub created_rooms: usize,
    pub created_agents: usize,
    pub skipped_agents: usize,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgencyMessage {
    #[serde(default)]
    pub seq: u64,
    pub id: String,
    pub timestamp: String,
    #[serde(default)]
    pub studio_id: Option<String>,
    #[serde(default)]
    pub room_id: Option<String>,
    pub from_agent_id: String,
    pub from_name: String,
    pub from_platform: String,
    #[serde(default)]
    pub to_agent_id: Option<String>,
    #[serde(default)]
    pub reply_to: Option<String>,
    #[serde(default)]
    pub mentions: Vec<String>,
    pub text: String,
}

#[derive(Debug, Clone)]
pub enum WorkspaceEvent {
    AgentsChanged,
    ApprovalsChanged,
    WorkspaceChanged,
    ActivityAdded(ActivityEvent),
    MessagesChanged(AgencyMessage),
}
