export interface ArachneConfig {
  version: number;
  workspaceName: string;
  preset: string;
  layout: string[];
  hiddenWidgets?: string[];
  mcpPort?: number;
  mcpEnabled?: boolean;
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
