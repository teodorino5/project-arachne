import { invoke } from "@tauri-apps/api/core";
import { Room, Studio, WorkspaceSnapshot } from "./types";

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
};
