export interface ArachneConfig {
  version: number;
  workspaceName: string;
  preset: string;
  layout: string[];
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
