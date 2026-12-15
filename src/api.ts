import { invoke } from "@tauri-apps/api/core";
import {
  ActivityEvent,
  ActivityFeed,
  AgencyMessage,
  Agent,
  ApprovalItem,
  ArachneConfig,
  CanvasBoard,
  CanvasCard,
  CanvasEdge,
  CharacterVisualSpec,
  ChecklistDoc,
  ChecklistItem,
  CommunityManifests,
  ImportedMedia,
  JoinSnippet,
  McpStatus,
  MorningReport,
  NoteDocument,
  NoteSummary,
  PresetManifest,
  Room,
  SeedResult,
  ShowcaseIndex,
  ShowcaseItem,
  SpiderwebGraph,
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

  saveCustomPreset: (manifest: PresetManifest) =>
    invoke<PresetManifest>("save_custom_preset", { manifest }),

  deleteCustomPreset: (presetId: string) =>
    invoke<void>("delete_custom_preset", { presetId }),

  updateWorkspacePreferences: (prefs: {
    workspaceName?: string | null;
    density?: string | null;
    staleDays?: number | null;
    accentOverride?: string | null;
  }) =>
    invoke<ArachneConfig>("update_workspace_preferences", {
      workspaceName: prefs.workspaceName ?? null,
      density: prefs.density ?? null,
      staleDays: prefs.staleDays ?? null,
      accentOverride: prefs.accentOverride ?? null,
    }),

  listCommunityManifests: () =>
    invoke<CommunityManifests>("list_community_manifests"),

  setRoomStyle: (studioId: string, roomId: string, style: string) =>
    invoke<Room>("set_room_style", { studioId, roomId, style }),

  listRoomAgents: (studioId: string, roomId: string | null = null) =>
    invoke<Agent[]>("list_room_agents", { studioId, roomId }),

  updateAgentCharacter: (agentId: string, visualSpec: CharacterVisualSpec) =>
    invoke<Agent>("update_agent_character", { agentId, visualSpec }),

  listNotes: (
    studioId: string,
    roomId: string | null = null,
    scope: "brain" | "room" | "all" = "all"
  ) => invoke<NoteSummary[]>("list_notes", { studioId, roomId, scope }),

  readNote: (
    studioId: string,
    filename: string,
    roomId: string | null = null,
    scope: "brain" | "room" | null = null
  ) => invoke<NoteDocument>("read_note", { studioId, roomId, scope, filename }),

  writeNote: (
    studioId: string,
    filename: string,
    content: string,
    roomId: string | null = null,
    scope: "brain" | "room" | null = null
  ) =>
    invoke<NoteDocument>("write_note", {
      studioId,
      roomId,
      scope,
      filename,
      content,
    }),

  deleteNote: (
    studioId: string,
    filename: string,
    roomId: string | null = null,
    scope: "brain" | "room" | null = null
  ) => invoke<void>("delete_note", { studioId, roomId, scope, filename }),

  getCanvas: (studioId: string, roomId: string) =>
    invoke<CanvasBoard>("get_canvas", { studioId, roomId }),

  pinCanvasCard: (params: {
    studioId: string;
    roomId: string;
    cardType: string;
    title?: string | null;
    text?: string | null;
    image?: string | null;
    link?: string | null;
    x?: number | null;
    y?: number | null;
    colour?: string | null;
  }) =>
    invoke<CanvasCard>("pin_canvas_card", {
      studioId: params.studioId,
      roomId: params.roomId,
      cardType: params.cardType,
      title: params.title ?? null,
      text: params.text ?? null,
      image: params.image ?? null,
      link: params.link ?? null,
      x: params.x ?? null,
      y: params.y ?? null,
      colour: params.colour ?? null,
    }),

  upsertCanvasCard: (studioId: string, roomId: string, card: CanvasCard) =>
    invoke<CanvasCard>("upsert_canvas_card", { studioId, roomId, card }),

  deleteCanvasCard: (studioId: string, roomId: string, cardId: string) =>
    invoke<void>("delete_canvas_card", { studioId, roomId, cardId }),

  upsertCanvasEdge: (studioId: string, roomId: string, edge: CanvasEdge) =>
    invoke<CanvasEdge>("upsert_canvas_edge", { studioId, roomId, edge }),

  deleteCanvasEdge: (studioId: string, roomId: string, edgeId: string) =>
    invoke<void>("delete_canvas_edge", { studioId, roomId, edgeId }),

  getShowcase: (studioId: string, roomId: string | null = null) =>
    invoke<ShowcaseIndex>("get_showcase", { studioId, roomId }),

  pinShowcaseItem: (params: {
    studioId: string;
    roomId?: string | null;
    title: string;
    kind: string;
    summary: string;
    path?: string | null;
    url?: string | null;
    artifactContent?: string | null;
  }) =>
    invoke<ShowcaseItem>("pin_showcase_item", {
      studioId: params.studioId,
      roomId: params.roomId ?? null,
      title: params.title,
      kind: params.kind,
      summary: params.summary,
      path: params.path ?? null,
      url: params.url ?? null,
      artifactContent: params.artifactContent ?? null,
    }),

  deleteShowcaseItem: (
    studioId: string,
    itemId: string,
    roomId: string | null = null
  ) => invoke<void>("delete_showcase_item", { studioId, roomId, itemId }),

  getChecklist: (studioId: string) =>
    invoke<ChecklistDoc>("get_checklist", { studioId }),

  answerChecklistItem: (params: {
    studioId: string;
    questionId?: string | null;
    question?: string | null;
    answer: string;
    status?: string | null;
  }) =>
    invoke<ChecklistItem>("answer_checklist_item", {
      studioId: params.studioId,
      questionId: params.questionId ?? null,
      question: params.question ?? null,
      answer: params.answer,
      status: params.status ?? null,
    }),

  addChecklistQuestion: (studioId: string, question: string) =>
    invoke<ChecklistDoc>("add_checklist_question", { studioId, question }),

  deleteChecklistItem: (studioId: string, itemId: string) =>
    invoke<ChecklistDoc>("delete_checklist_item", { studioId, itemId }),

  updateStudioToolbelt: (studioId: string, toolbelt: string[]) =>
    invoke<Studio>("update_studio_toolbelt", { studioId, toolbelt }),

  getCeoReport: (staleDays = 3, windowHours = 24) =>
    invoke<MorningReport>("get_ceo_report", { staleDays, windowHours }),

  getSpiderwebGraph: (staleDays = 3) =>
    invoke<SpiderwebGraph>("get_spiderweb_graph", { staleDays }),

  updateWorkspaceLayout: (layout: string[], hiddenWidgets: string[]) =>
    invoke<ArachneConfig>("update_workspace_layout", { layout, hiddenWidgets }),

  seedDefaultStudios: () => invoke<SeedResult>("seed_default_studios"),

  importCanvasMedia: (studioId: string, roomId: string, sourcePath: string) =>
    invoke<ImportedMedia>("import_canvas_media", {
      studioId,
      roomId,
      sourcePath,
    }),

  importShowcaseMedia: (
    studioId: string,
    sourcePath: string,
    roomId: string | null = null
  ) =>
    invoke<ImportedMedia>("import_showcase_media", {
      studioId,
      roomId,
      sourcePath,
    }),

  readWorkspaceMedia: (
    studioId: string,
    relativePath: string,
    roomId: string | null = null
  ) =>
    invoke<string>("read_workspace_media", {
      studioId,
      roomId,
      relativePath,
    }),

  getCentralBoard: () => invoke<CanvasBoard>("get_central_board"),

  upsertCentralCard: (card: CanvasCard) =>
    invoke<CanvasCard>("upsert_central_card", { card }),

  deleteCentralCard: (cardId: string) =>
    invoke<void>("delete_central_card", { cardId }),

  upsertCentralEdge: (edge: CanvasEdge) =>
    invoke<CanvasEdge>("upsert_central_edge", { edge }),

  deleteCentralEdge: (edgeId: string) =>
    invoke<void>("delete_central_edge", { edgeId }),

  importCentralMedia: (sourcePath: string) =>
    invoke<ImportedMedia>("import_central_media", { sourcePath }),

  readCentralMedia: (relativePath: string) =>
    invoke<string>("read_central_media", { relativePath }),

  listRoomMessages: (
    studioId: string | null = null,
    roomId: string | null = null,
    limit = 100
  ) =>
    invoke<AgencyMessage[]>("list_room_messages", {
      studioId,
      roomId,
      limit,
    }),

  postHumanMessage: (
    studioId: string | null,
    text: string,
    roomId: string | null = null,
    toAgentId: string | null = null
  ) =>
    invoke<AgencyMessage>("post_human_message", {
      studioId,
      roomId,
      text,
      toAgentId,
    }),
};
