import { invoke } from "@tauri-apps/api/core";
import {
  ActivityEvent,
  ActivityFeed,
  Agent,
  ApprovalItem,
  ArachneConfig,
  CommunityManifests,
  JoinSnippet,
  McpStatus,
  PresetManifest,
  Room,
  Studio,
  WorkspaceSnapshot,
} from "./types";

export const api = {
  getWorkspaceSnapshot: () => invoke<WorkspaceSnapshot>("get_workspace_snapshot"),

  switchWorkspace: (path: string) =>
    invoke<WorkspaceSnapshot>("switch_workspace", { path }),

  createStudio: (name: string, icon: string, colour: string) =>
    invoke<Studio>("create_studio", { name, icon, colour }),

  updateStudio: (id: string, name: string, icon: string, colour: string) =>
    invoke<Studio>("update_studio", { id, name, icon, colour }),

  deleteStudio: (id: string) => invoke<void>("delete_studio", { id }),

  createRoom: (studioId: string, name: string, description: string) =>
    invoke<Room>("create_room", { studioId, name, description }),

  updateRoom: (
    studioId: string,
    roomId: string,
    name: string,
    description: string
  ) => invoke<Room>("update_room", { studioId, roomId, name, description }),

  deleteRoom: (studioId: string, roomId: string) =>
    invoke<void>("delete_room", { studioId, roomId }),

  getActivityFeed: (sinceOnly: boolean, limit = 100) =>
    invoke<ActivityFeed>("get_activity_feed", { sinceOnly, limit }),

  markCaughtUp: () => invoke<string>("mark_caught_up"),

  logHumanNote: (
    summary: string,
    studioId: string | null = null,
    roomId: string | null = null
  ) => invoke<ActivityEvent>("log_human_note", { studioId, roomId, summary }),

  getMcpStatus: () => invoke<McpStatus>("get_mcp_status"),

  getJoinSnippet: (studioId: string | null = null, roomId: string | null = null) =>
    invoke<JoinSnippet>("get_join_snippet", { studioId, roomId }),

  listAgents: () => invoke<Agent[]>("list_agents"),

  listApprovals: () => invoke<ApprovalItem[]>("list_approvals"),

  decideApproval: (
    approvalId: string,
    decision: "approved" | "rejected",
    note: string | null = null
  ) => invoke<ApprovalItem>("decide_approval", { approvalId, decision, note }),

  updateAgentAssignment: (
    agentId: string,
    options: {
      studioId?: string | null;
      roomId?: string | null;
      state?: string | null;
      statusLine?: string | null;
    }
  ) =>
    invoke<Agent>("update_agent_assignment", {
      agentId,
      studioId: options.studioId ?? null,
      roomId: options.roomId ?? null,
      state: options.state ?? null,
      statusLine: options.statusLine ?? null,
    }),

  removeAgent: (agentId: string) => invoke<void>("remove_agent", { agentId }),

  listPresets: () => invoke<PresetManifest[]>("list_presets"),

  setActivePreset: (presetId: string) =>
    invoke<ArachneConfig>("set_active_preset", { presetId }),

  listCommunityManifests: () =>
    invoke<CommunityManifests>("list_community_manifests"),

  setRoomStyle: (studioId: string, roomId: string, style: string) =>
    invoke<Room>("set_room_style", { studioId, roomId, style }),

  listRoomAgents: (studioId: string, roomId: string | null = null) =>
    invoke<Agent[]>("list_room_agents", { studioId, roomId }),

  updateAgentCharacter: (agentId: string, visualSpec: import("./types").CharacterVisualSpec) =>
    invoke<Agent>("update_agent_character", { agentId, visualSpec }),
};
