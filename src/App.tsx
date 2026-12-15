import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { api } from "./api";
import { ActivityFeed, Room, Studio, WorkspaceSnapshot } from "./types";
import { TopBar } from "./components/TopBar";
import { StudioModal } from "./components/StudioModal";
import { RoomModal } from "./components/RoomModal";
import { ActivityFeedPanel } from "./components/ActivityFeedPanel";

export function App() {
  const [snapshot, setSnapshot] = useState<WorkspaceSnapshot | null>(null);
  const [feed, setFeed] = useState<ActivityFeed | null>(null);
  const [sinceOnly, setSinceOnly] = useState(false);
  const [activeStudioId, setActiveStudioId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [studioModal, setStudioModal] = useState<
    { mode: "create" } | { mode: "edit"; studio: Studio } | null
  >(null);
  const [roomModal, setRoomModal] = useState<
    { mode: "create"; studioId: string } | { mode: "edit"; studioId: string; room: Room } | null
  >(null);
  const [confirmDeleteStudio, setConfirmDeleteStudio] = useState<string | null>(
    null
  );

  const refreshFeed = useCallback(async (onlySince: boolean) => {
    try {
      const data = await api.getActivityFeed(onlySince, 100);
      setFeed(data);
    } catch (err) {
      setError(String(err));
    }
  }, []);

  const refresh = useCallback(async () => {
    try {
      setError(null);
      const [data, feedData] = await Promise.all([
        api.getWorkspaceSnapshot(),
        api.getActivityFeed(sinceOnly, 100),
      ]);
      setSnapshot(data);
      setFeed(feedData);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, [sinceOnly]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void listen("arachne:activity", () => {
      void refreshFeed(sinceOnly);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [refreshFeed, sinceOnly]);

  async function handleSwitchWorkspace() {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: "Select or create Arachne workspace folder",
    });
    if (typeof selected === "string" && selected.length > 0) {
      try {
        const next = await api.switchWorkspace(selected);
        setSnapshot(next);
        setActiveStudioId(null);
        await refreshFeed(sinceOnly);
      } catch (err) {
        setError(String(err));
      }
    }
  }

  async function handleDeleteStudio(id: string) {
    try {
      await api.deleteStudio(id);
      setConfirmDeleteStudio(null);
      if (activeStudioId === id) {
        setActiveStudioId(null);
      }
      await refresh();
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleDeleteRoom(studioId: string, roomId: string) {
    try {
      await api.deleteRoom(studioId, roomId);
      await refresh();
    } catch (err) {
      setError(String(err));
    }
  }

  const studios = snapshot?.studios ?? [];
  const activeStudio =
    studios.find((s) => s.id === activeStudioId) ?? null;
  const totalRooms = studios.reduce((acc, s) => acc + s.rooms.length, 0);

  if (loading) {
    return (
      <div className="app-shell">
        <main className="canvas">
          <p className="page-sub">Loading workspace…</p>
        </main>
      </div>
    );
  }

  return (
    <div className="app-shell">
      <TopBar
        studios={studios}
        activeStudioId={activeStudio?.id ?? null}
        unreadByStudio={feed?.unreadByStudio ?? {}}
        workspacePath={snapshot?.workspacePath ?? ""}
        onSelectHome={() => {
          setActiveStudioId(null);
          setConfirmDeleteStudio(null);
        }}
        onSelectStudio={(id) => {
          setActiveStudioId(id);
          setConfirmDeleteStudio(null);
        }}
        onNewStudio={() => setStudioModal({ mode: "create" })}
        onSwitchWorkspace={() => void handleSwitchWorkspace()}
      />

      <main className="canvas">
        {error && <div className="error-banner">{error}</div>}

        {!activeStudio ? (
          <>
            <div className="page-header">
              <div>
                <h1 className="page-title">Home</h1>
                <p className="page-sub">
                  <span className="num">{studios.length}</span>{" "}
                  {studios.length === 1 ? "studio" : "studios"} ·{" "}
                  <span className="num">{totalRooms}</span>{" "}
                  {totalRooms === 1 ? "room" : "rooms"} ·{" "}
                  <span className="mono-path">{snapshot?.workspacePath}</span>
                </p>
              </div>
              <div className="header-actions">
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() => setStudioModal({ mode: "create" })}
                >
                  New studio
                </button>
              </div>
            </div>

            <ActivityFeedPanel
              feed={feed}
              studios={studios}
              sinceOnly={sinceOnly}
              onToggleSinceOnly={(next) => {
                setSinceOnly(next);
                void refreshFeed(next);
              }}
              onMarkCaughtUp={async () => {
                await api.markCaughtUp();
                await refreshFeed(sinceOnly);
              }}
              onLogNote={async (summary, studioId) => {
                await api.logHumanNote(summary, studioId);
                await refreshFeed(sinceOnly);
              }}
              onSelectStudio={(id) => setActiveStudioId(id)}
            />

            <section>
              <div className="section-header">
                <h2 className="section-title">Studios</h2>
                <span className="section-meta num">{studios.length}</span>
              </div>

              {studios.length === 0 ? (
                <div className="empty-slot">
                  <p>No studios yet. Create your first studio to organise rooms and agents.</p>
                  <button
                    type="button"
                    className="btn btn-primary"
                    onClick={() => setStudioModal({ mode: "create" })}
                  >
                    Create first studio
                  </button>
                </div>
              ) : (
                <div className="grid-2">
                  {studios.map((s) => (
                    <div key={s.id} className="studio-card">
                      <button
                        type="button"
                        className="studio-card-btn"
                        onClick={() => setActiveStudioId(s.id)}
                      >
                        <div className="card-title-row">
                          <span
                            className="studio-dot"
                            style={{ backgroundColor: s.colour }}
                          />
                          <span>{s.name}</span>
                        </div>
                        <p className="card-desc">
                          <span className="num">{s.rooms.length}</span>{" "}
                          {s.rooms.length === 1 ? "room" : "rooms"}
                        </p>
                      </button>

                      <div className="card-foot">
                        <span className="mono-path">studios/{s.id}</span>
                        <div className="row-actions">
                          <button
                            type="button"
                            className="btn btn-sm btn-ghost"
                            onClick={() =>
                              setStudioModal({ mode: "edit", studio: s })
                            }
                          >
                            Edit
                          </button>
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </section>
          </>
        ) : (
          <>
            <div className="page-header">
              <div>
                <div className="page-title-row">
                  <span
                    className="studio-dot"
                    style={{
                      backgroundColor: activeStudio.colour,
                      width: 10,
                      height: 10,
                    }}
                  />
                  <h1 className="page-title">{activeStudio.name}</h1>
                </div>
                <p className="page-sub">
                  <span className="mono-path">
                    studios/{activeStudio.id}
                  </span>{" "}
                  · <span className="num">{activeStudio.rooms.length}</span>{" "}
                  {activeStudio.rooms.length === 1 ? "room" : "rooms"}
                </p>
              </div>

              <div className="header-actions">
                <button
                  type="button"
                  className="btn"
                  onClick={() =>
                    setStudioModal({ mode: "edit", studio: activeStudio })
                  }
                >
                  Edit studio
                </button>
                {confirmDeleteStudio === activeStudio.id ? (
                  <>
                    <button
                      type="button"
                      className="btn btn-danger"
                      onClick={() => void handleDeleteStudio(activeStudio.id)}
                    >
                      Confirm delete
                    </button>
                    <button
                      type="button"
                      className="btn btn-ghost"
                      onClick={() => setConfirmDeleteStudio(null)}
                    >
                      Cancel
                    </button>
                  </>
                ) : (
                  <button
                    type="button"
                    className="btn btn-ghost"
                    onClick={() => setConfirmDeleteStudio(activeStudio.id)}
                  >
                    Delete
                  </button>
                )}
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() =>
                    setRoomModal({
                      mode: "create",
                      studioId: activeStudio.id,
                    })
                  }
                >
                  New room
                </button>
              </div>
            </div>

            <section>
              <div className="section-header">
                <h2 className="section-title">Rooms</h2>
                <span className="section-meta num">
                  {activeStudio.rooms.length}
                </span>
              </div>

              {activeStudio.rooms.length === 0 ? (
                <div className="empty-slot">
                  <p>No rooms in {activeStudio.name} yet.</p>
                  <button
                    type="button"
                    className="btn btn-primary"
                    onClick={() =>
                      setRoomModal({
                        mode: "create",
                        studioId: activeStudio.id,
                      })
                    }
                  >
                    Create first room
                  </button>
                </div>
              ) : (
                <div className="grid-2">
                  {activeStudio.rooms.map((r) => (
                    <div key={r.id} className="room-card">
                      <div>
                        <div className="card-title-row">{r.name}</div>
                        <p className="card-desc">
                          {r.description || "No description"}
                        </p>
                      </div>

                      <div className="card-foot">
                        <span className="mono-path">rooms/{r.id}</span>
                        <div className="row-actions">
                          <button
                            type="button"
                            className="btn btn-sm btn-ghost"
                            onClick={() =>
                              setRoomModal({
                                mode: "edit",
                                studioId: activeStudio.id,
                                room: r,
                              })
                            }
                          >
                            Edit
                          </button>
                          <button
                            type="button"
                            className="btn btn-sm btn-ghost"
                            onClick={() =>
                              void handleDeleteRoom(activeStudio.id, r.id)
                            }
                          >
                            Delete
                          </button>
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </section>
          </>
        )}
      </main>

      {studioModal && (
        <StudioModal
          initial={studioModal.mode === "edit" ? studioModal.studio : undefined}
          onClose={() => setStudioModal(null)}
          onSave={async (name, icon, colour) => {
            if (studioModal.mode === "create") {
              const created = await api.createStudio(name, icon, colour);
              await refresh();
              setActiveStudioId(created.id);
            } else {
              await api.updateStudio(studioModal.studio.id, name, icon, colour);
              await refresh();
            }
          }}
        />
      )}

      {roomModal && (
        <RoomModal
          initial={roomModal.mode === "edit" ? roomModal.room : undefined}
          onClose={() => setRoomModal(null)}
          onSave={async (name, description) => {
            if (roomModal.mode === "create") {
              await api.createRoom(roomModal.studioId, name, description);
            } else {
              await api.updateRoom(
                roomModal.studioId,
                roomModal.room.id,
                name,
                description
              );
            }
            await refresh();
          }}
        />
      )}
    </div>
  );
}

export default App;
