export interface ArachneConfig {
  version: number;
  workspaceName: string;
  preset: string;
  layout: string[];
  hiddenWidgets?: string[];
  mcpPort?: number;
  mcpEnabled?: boolean;
  density?: "compact" | "comfortable" | "spacious" | string;
  staleDays?: number;
  accentOverride?: string | null;
  lastOpenedAt: string | null;
  lastClosedAt: string | null;
}

export interface Room {
  id: string;
  name: string;
  description: string;
  style: string;
  createdAt: string;
  updatedAt: string;
}

export interface Studio {
  id: string;
  name: string;
  icon: string;
  colour: string;
  checklistQuestions: string[];
  toolbelt: string[];
  createdAt: string;
  updatedAt: string;
  rooms: Room[];
}

export interface WorkspaceSnapshot {
  workspacePath: string;
  config: ArachneConfig;
  studios: Studio[];
}

export interface ActivityActor {
  kind: "human" | "agent" | "ceo" | string;
  id: string;
  name: string;
}

export interface ActivityEvent {
  id: string;
  timestamp: string;
  kind: string;
  actor: ActivityActor;
  studioId: string | null;
  roomId: string | null;
  summary: string;
  detail: string | null;
}

export interface ActivityFeed {
  sinceTimestamp: string | null;
  sinceCount: number;
  unreadByStudio: Record<string, number>;
  events: ActivityEvent[];
}

export type AgentState = "working" | "researching" | "idle" | "blocked" | "done";
export type ApprovalStatus = "pending" | "approved" | "rejected";

export interface CharacterVisualSpec {
  body: string;
  primaryColour: string;
  secondaryColour: string;
  skinTone: string;
  hairStyle: string;
  hairColour: string;
  accessory: string;
  prop: string;
}

export interface Agent {
  id: string;
  name: string;
  clientType: string;
  role: string;
  skills: string[];
  studioId: string | null;
  roomId: string | null;
  state: AgentState | string;
  statusLine: string;
  approvalStatus: ApprovalStatus | string;
  visualSpec: CharacterVisualSpec;
  token: string;
  lastHeartbeat: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface ApprovalItem {
  id: string;
  kind: "agent_join" | "action_request" | string;
  agentId: string;
  agentName: string;
  studioId: string | null;
  roomId: string | null;
  actionTitle: string;
  summary: string;
  payload: unknown | null;
  status: ApprovalStatus | string;
  decisionNote: string | null;
  createdAt: string;
  decidedAt: string | null;
}

export interface McpStatus {
  enabled: boolean;
  running: boolean;
  port: number;
  url: string;
  mcpUrl: string;
  sseUrl: string;
  restUrl: string;
  startedAt: string | null;
  activeSseClients: number;
}

export interface JoinSnippet {
  mcpUrl: string;
  sseUrl: string;
  restUrl: string;
  stdioCommand: string;
  claudeDesktopConfig: string;
  claudeChatPrompt: string;
}

export interface PresetPalette {
  floorLight: string;
  floorDark: string;
  wall: string;
  trim: string;
  desk: string;
  deskTop: string;
  accent: string;
}

export interface PresetManifest {
  id: string;
  name: string;
  version: number;
  description: string;
  author: string;
  frameMs: number;
  palette: PresetPalette;
  roomStyles: string[];
  agentRenderer?: string;
  roomRenderer?: string;
  spiderwebStyle?: string;
  uiTokens?: Record<string, string>;
  sourceDir?: string;
}

export interface CommunityManifest {
  id: string;
  name: string;
  version: number;
  description: string;
  author: string;
  tags: string[];
  palette: Record<string, unknown> | null;
}

export interface CommunityManifests {
  presets: PresetManifest[];
  skills: CommunityManifest[];
  themes: CommunityManifest[];
}

export interface NoteSummary {
  filename: string;
  scope: string;
  studioId: string;
  roomId: string | null;
  bytes: number;
  updatedAt: string;
}

export interface NoteDocument {
  filename: string;
  scope: string;
  studioId: string;
  roomId: string | null;
  content: string;
  bytes: number;
  updatedAt: string;
}

export interface CanvasCard {
  id: string;
  type: string;
  title: string;
  text: string | null;
  image: string | null;
  link: string | null;
  x: number;
  y: number;
  width: number;
  height: number;
  colour: string;
  author: string;
  createdAt: string;
  updatedAt: string;
}

export interface CanvasEdge {
  id: string;
  fromCard: string;
  fromSide: string;
  toCard: string;
  toSide: string;
  label: string;
  colour: string;
  style: string;
  createdAt: string;
}

export interface CanvasBoard {
  cards: CanvasCard[];
  edges: CanvasEdge[];
}

export interface ShowcaseItem {
  id: string;
  title: string;
  kind: string;
  summary: string;
  path: string | null;
  url: string | null;
  author: string;
  pinnedAt: string;
  studioId: string;
  roomId: string | null;
}

export interface ShowcaseIndex {
  items: ShowcaseItem[];
}

export interface ChecklistItem {
  id: string;
  question: string;
  answer: string;
  status: string;
  updatedBy: string;
  updatedAt: string;
}

export interface ChecklistDoc {
  items: ChecklistItem[];
}

export interface CeoAlert {
  id: string;
  severity: "critical" | "warning" | "info" | string;
  kind: string;
  title: string;
  summary: string;
  studioId: string | null;
  roomId: string | null;
  agentId: string | null;
  daysStale: number | null;
}

export interface ScheduleSuggestion {
  id: string;
  title: string;
  cadence: "daily" | "every-3-days" | "weekly" | string;
  reason: string;
  studioId: string | null;
  roomId: string | null;
  eventKind: string;
  occurrences: number;
}

export interface StudioDigest {
  studioId: string;
  studioName: string;
  colour: string;
  recentEvents: number;
  activeAgents: number;
  blockedAgents: number;
  openChecklistItems: number;
  lastActivityAt: string | null;
  daysSinceActivity: number | null;
  status: "active" | "idle" | "stale" | "blocked" | string;
}

export interface MorningReport {
  generatedAt: string;
  windowHours: number;
  staleThresholdDays: number;
  headline: string;
  totalEventsWindow: number;
  totalStudios: number;
  totalAgents: number;
  activeAgents: number;
  blockedAgents: number;
  pendingApprovals: number;
  openChecklistItems: number;
  staleStudios: number;
  alerts: CeoAlert[];
  suggestions: ScheduleSuggestion[];
  studioDigests: StudioDigest[];
  markdownSummary: string;
}

export interface SpiderwebNode {
  id: string;
  kind: "ceo" | "studio" | "room" | string;
  label: string;
  studioId: string | null;
  roomId: string | null;
  colour: string;
  health: "active" | "idle" | "stale" | "blocked" | string;
  glow: number;
  agentCount: number;
  activeAgentCount: number;
  blockedAgentCount: number;
  recentEvents: number;
  lastActivityAt: string | null;
  daysStale: number | null;
}

export interface SpiderwebEdge {
  from: string;
  to: string;
  health: string;
  glow: number;
}

export interface SpiderwebGraph {
  generatedAt: string;
  staleThresholdDays: number;
  nodes: SpiderwebNode[];
  edges: SpiderwebEdge[];
}

export interface SeedResult {
  createdStudios: string[];
  skippedStudios: string[];
  createdRooms: number;
  createdAgents: number;
  skippedAgents: number;
  summary: string;
}

export interface ImportedMedia {
  relativePath: string;
  dataUrl: string;
  fileName: string;
  mime: string;
}

export interface AgencyMessage {
  id: string;
  seq?: number;
  timestamp: string;
  studioId: string | null;
  roomId: string | null;
  fromAgentId: string;
  fromName: string;
  fromPlatform: string;
  toAgentId: string | null;
  replyTo: string | null;
  mentions: string[];
  text: string;
}

export const AGENT_STATES: AgentState[] = [
  "working",
  "researching",
  "idle",
  "blocked",
  "done",
];

export const ROOM_STYLE_LABELS: Record<string, string> = {
  "pixel-office": "Pixel Office",
  "desk-loft": "Desk Loft",
  "research-lab": "Research Lab",
  "war-room": "War Room",
  atelier: "Atelier",
  "screening-room": "Screening Room",
};

export const STUDIO_COLOURS = [
  { label: "Forest", value: "#247b50" },
  { label: "Cobalt", value: "#2563eb" },
  { label: "Amber", value: "#b45309" },
  { label: "Crimson", value: "#be123c" },
  { label: "Teal", value: "#0f766e" },
  { label: "Slate", value: "#475569" },
] as const;

export const STUDIO_ICONS = [
  "layers",
  "book",
  "gamepad",
  "film",
  "code",
  "sparkles",
] as const;
