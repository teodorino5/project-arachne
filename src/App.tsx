import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { api } from "./api";
import {
  ActivityFeed,
  Agent,
  ApprovalItem,
  McpStatus,
  MorningReport,
  PresetManifest,
  Room,
  SpiderwebGraph,
  Studio,
  WorkspaceSnapshot,
} from "./types";
import { TopBar } from "./components/TopBar";
import { StudioModal } from "./components/StudioModal";
import { RoomModal } from "./components/RoomModal";
import { ActivityFeedPanel } from "./components/ActivityFeedPanel";
import { ApprovalInboxDrawer } from "./components/ApprovalInboxDrawer";
import { JoinSnippetModal } from "./components/JoinSnippetModal";
import { PixelOfficeCanvas } from "./components/PixelOfficeCanvas";
import { PixelAvatar } from "./components/PixelAvatar";
import { PresetSwitcherModal } from "./components/PresetSwitcherModal";
import { NotesPanel } from "./components/NotesPanel";
import { CanvasBoardPanel } from "./components/CanvasBoardPanel";
import { ShowcaseWallPanel } from "./components/ShowcaseWallPanel";
import { ChecklistBoardPanel } from "./components/ChecklistBoardPanel";
import { ToolbeltPanel } from "./components/ToolbeltPanel";
import { SpiderwebCanvas } from "./components/SpiderwebCanvas";
import { CeoMorningReportPanel } from "./components/CeoMorningReportPanel";
import { MissionControlRoomView } from "./components/MissionControlRoomView";
import { FlatEditorialRoomView } from "./components/FlatEditorialRoomView";
import { AgentAvatarChip } from "./components/AgentAvatarChip";
import { AgentVisualModal } from "./components/AgentVisualModal";
import { RoomCanvasPreview } from "./components/RoomCanvasPreview";
import {
  AgencyChatPanel,
  RoomAgencyPreview,
} from "./components/AgencyChatPanel";

const DEFAULT_HOME_WIDGETS = [
  "spiderweb",
  "ceo",
  "activity",
  "studios",
] as const;

const HOME_WIDGET_LABELS: Record<string, string> = {
  spiderweb: "Spiderweb Topology",
  ceo: "CEO Morning Report",
  activity: "Since You Were Gone",
  studios: "Studios Grid",
};

function normalizeHomeLayout(raw?: string[]): string[] {
  const allowed = new Set<string>(DEFAULT_HOME_WIDGETS);
  const out: string[] = [];
  for (const id of raw ?? []) {
    if (allowed.has(id) && !out.includes(id)) {
      out.push(id);
    }
  }
  for (const id of DEFAULT_HOME_WIDGETS) {
    if (!out.includes(id)) {
      out.push(id);
    }
  }
  return out;
}

type StudioTab =
  | "overview"
  | "chat"
  | "notes"
  | "canvas"
  | "showcase"
  | "checklist"
  | "toolbelt";

export function App() {
  const [snapshot, setSnapshot] = useState<WorkspaceSnapshot | null>(null);
  const [feed, setFeed] = useState<ActivityFeed | null>(null);
  const [agents, setAgents] = useState<Agent[]>([]);
  const [approvals, setApprovals] = useState<ApprovalItem[]>([]);
  const [mcpStatus, setMcpStatus] = useState<McpStatus | null>(null);
  const [presets, setPresets] = useState<PresetManifest[]>([]);
  const [ceoReport, setCeoReport] = useState<MorningReport | null>(null);
  const [spiderweb, setSpiderweb] = useState<SpiderwebGraph | null>(null);
  const [customizingHome, setCustomizingHome] = useState(false);
  const [seedingStudios, setSeedingStudios] = useState(false);
  const [seedNotice, setSeedNotice] = useState<string | null>(null);
  const [sinceOnly, setSinceOnly] = useState(false);
  const [theme, setTheme] = useState<"dark" | "light">(() => {
    try {
      return localStorage.getItem("arachne:theme") === "light" ? "light" : "dark";
    } catch {
      return "dark";
    }
  });

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    try {
      localStorage.setItem("arachne:theme", theme);
    } catch {
      // ignore storage errors
    }
  }, [theme]);
  const [activeStudioId, setActiveStudioId] = useState<string | null>(null);
  const [activeCentralBoard, setActiveCentralBoard] = useState(false);
  const [centralBoardTab, setCentralBoardTab] = useState<"messages" | "canvas">(
    "messages"
  );
  const [activeRoomId, setActiveRoomId] = useState<string | null>(null);
  const [studioTab, setStudioTab] = useState<StudioTab>("overview");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [inboxOpen, setInboxOpen] = useState(false);
  const [connectOpen, setConnectOpen] = useState(false);
  const [presetsOpen, setPresetsOpen] = useState(false);
  const [customizingAgent, setCustomizingAgent] = useState<Agent | null>(null);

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

  const refreshAgents = useCallback(async () => {
    try {
      const data = await api.listAgents();
      setAgents(data);
    } catch (err) {
      setError(String(err));
    }
  }, []);

  const refreshApprovals = useCallback(async () => {
    try {
      const data = await api.listApprovals();
      setApprovals(data);
    } catch (err) {
      setError(String(err));
    }
  }, []);

  const refresh = useCallback(async () => {
    try {
      setError(null);
      const data = await api.getWorkspaceSnapshot();
      const staleDays = data.config.staleDays ?? 7;
      const [
        feedData,
        agentList,
        approvalList,
        status,
        presetList,
        reportData,
        graphData,
      ] = await Promise.all([
        api.getActivityFeed(sinceOnly, 100),
        api.listAgents(),
        api.listApprovals(),
        api.getMcpStatus(),
        api.listPresets(),
        api.getCeoReport(staleDays, 24),
        api.getSpiderwebGraph(staleDays),
      ]);
      setSnapshot(data);
      setFeed(feedData);
      setAgents(agentList);
      setApprovals(approvalList);
      setMcpStatus(status);
      setPresets(presetList);
      setCeoReport(reportData);
      setSpiderweb(graphData);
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
    let active = true;
    const unlisteners: Array<() => void> = [];

    const register = async () => {
      const u1 = await listen("arachne:activity", () => {
        void refreshFeed(sinceOnly);
      });
      const u2 = await listen("arachne:agents", () => {
        void refreshAgents();
      });
      const u3 = await listen("arachne:approvals", () => {
        void refreshApprovals();
      });
      const u4 = await listen("arachne:workspace", () => {
        void refresh();
      });
      if (!active) {
        u1();
        u2();
        u3();
        u4();
        return;
      }
      unlisteners.push(u1, u2, u3, u4);
    };

    void register();

    function onFocus() {
      void refresh();
    }
    window.addEventListener("focus", onFocus);

    return () => {
      active = false;
      window.removeEventListener("focus", onFocus);
      for (const fn of unlisteners) fn();
    };
  }, [refresh, refreshAgents, refreshApprovals, refreshFeed, sinceOnly]);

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
        await Promise.all([
          refreshFeed(sinceOnly),
          refreshAgents(),
          refreshApprovals(),
          api.getMcpStatus().then(setMcpStatus),
        ]);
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

  async function handleDecideApproval(
    approvalId: string,
    decision: "approved" | "rejected",
    note: string | null
  ) {
    await api.decideApproval(approvalId, decision, note);
    await Promise.all([
      refreshApprovals(),
      refreshAgents(),
      refreshFeed(sinceOnly),
    ]);
  }

  const studios = snapshot?.studios ?? [];
  const activeStudio =
    studios.find((s) => s.id === activeStudioId) ?? null;
  const activeRoom =
    activeStudio?.rooms.find((r) => r.id === activeRoomId) ??
    activeStudio?.rooms[0] ??
    null;
  const activePreset =
    presets.find((p) => p.id === snapshot?.config.preset) ??
    presets[0] ??
    null;

  // Apply active preset dataset, workspace density, accent override & uiTokens
  useEffect(() => {
    const presetId = activePreset?.id ?? "pixel-office";
    document.documentElement.dataset.preset = presetId;
    document.documentElement.dataset.density =
      snapshot?.config.density ?? "comfortable";
    const appliedKeys: string[] = [];
    const tokens = activePreset?.uiTokens;
    if (tokens) {
      for (const [key, val] of Object.entries(tokens)) {
        const prop = key.startsWith("--") ? key : `--mc-${key}`;
        document.documentElement.style.setProperty(prop, val);
        appliedKeys.push(prop);
      }
    }
    const accentOverride = snapshot?.config.accentOverride?.trim();
    if (accentOverride) {
      document.documentElement.style.setProperty("--primary", accentOverride);
      document.documentElement.style.setProperty("--accent", accentOverride);
      appliedKeys.push("--primary", "--accent");
    }
    return () => {
      for (const prop of appliedKeys) {
        document.documentElement.style.removeProperty(prop);
      }
    };
  }, [activePreset, snapshot?.config.density, snapshot?.config.accentOverride]);

  const isMissionControlRoom =
    activePreset?.roomRenderer === "mission-control" ||
    activePreset?.id === "mission-control";
  const isFlatEditorialRoom =
    activePreset?.roomRenderer === "flat-editorial" ||
    activePreset?.id === "flat-editorial";
  const isAvatarChipMode =
    activePreset?.agentRenderer === "avatar-chip" ||
    activePreset?.id === "mission-control";
  const isMinimalBadgeMode =
    activePreset?.agentRenderer === "minimal-badge" ||
    activePreset?.id === "flat-editorial";
  const spiderwebStyle =
    activePreset?.spiderwebStyle ??
    (activePreset?.id === "mission-control"
      ? "orbital-core"
      : activePreset?.id === "flat-editorial"
        ? "minimal-graph"
        : "classic");
  const totalRooms = studios.reduce((acc, s) => acc + s.rooms.length, 0);
  const approvedAgents = agents.filter((a) => a.approvalStatus === "approved");
  const pendingApprovals = approvals.filter((a) => a.status === "pending");
  const activeStudioAgents = activeStudio
    ? approvedAgents.filter((a) => a.studioId === activeStudio.id)
    : [];
  const activeRoomAgents = activeRoom
    ? activeStudioAgents.filter(
        (a) =>
          a.roomId === activeRoom.id ||
          (!a.roomId && activeStudio?.rooms[0]?.id === activeRoom.id)
      )
    : [];
  const activeStudioPending = activeStudio
    ? pendingApprovals.filter((a) => a.studioId === activeStudio.id)
    : [];

  const homeLayout = normalizeHomeLayout(snapshot?.config.layout);
  const hiddenWidgets = snapshot?.config.hiddenWidgets ?? [];

  async function handleSaveHomeLayout(
    nextLayout: string[],
    nextHidden: string[]
  ) {
    try {
      const updatedCfg = await api.updateWorkspaceLayout(
        nextLayout,
        nextHidden
      );
      setSnapshot((prev) => (prev ? { ...prev, config: updatedCfg } : prev));
    } catch (err) {
      setError(String(err));
    }
  }

  function handleMoveWidget(widgetId: string, delta: -1 | 1) {
    const idx = homeLayout.indexOf(widgetId);
    if (idx < 0) return;
    const target = idx + delta;
    if (target < 0 || target >= homeLayout.length) return;
    const next = [...homeLayout];
    [next[idx], next[target]] = [next[target], next[idx]];
    void handleSaveHomeLayout(next, hiddenWidgets);
  }

  function handleToggleWidget(widgetId: string) {
    const isHidden = hiddenWidgets.includes(widgetId);
    const nextHidden = isHidden
      ? hiddenWidgets.filter((id) => id !== widgetId)
      : [...hiddenWidgets, widgetId];
    void handleSaveHomeLayout(homeLayout, nextHidden);
  }

  async function handleSeedStudios() {
    setSeedingStudios(true);
    setError(null);
    setSeedNotice(null);
    try {
      const result = await api.seedDefaultStudios();
      setSeedNotice(result.summary);
      await refresh();
    } catch (err) {
      setError(String(err));
    } finally {
      setSeedingStudios(false);
    }
  }

  function openStudioAndRoom(studioId: string, roomId?: string | null) {
    setActiveCentralBoard(false);
    setActiveStudioId(studioId);
    const st = studios.find((s) => s.id === studioId);
    setActiveRoomId(roomId ?? st?.rooms[0]?.id ?? null);
    setStudioTab("overview");
    setConfirmDeleteStudio(null);
  }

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
        activeCentralBoard={activeCentralBoard}
        activePresetName={activePreset?.name ?? "Pixel Office v1"}
        theme={theme}
        unreadByStudio={feed?.unreadByStudio ?? {}}
        pendingApprovalsCount={pendingApprovals.length}
        mcpRunning={mcpStatus?.running ?? false}
        workspacePath={snapshot?.workspacePath ?? ""}
        onSelectHome={() => {
          setActiveCentralBoard(false);
          setActiveStudioId(null);
          setActiveRoomId(null);
          setConfirmDeleteStudio(null);
        }}
        onSelectCentralBoard={() => {
          setActiveCentralBoard(true);
          setActiveStudioId(null);
          setActiveRoomId(null);
          setConfirmDeleteStudio(null);
        }}
        onSelectStudio={(id) => {
          setActiveCentralBoard(false);
          setActiveStudioId(id);
          const nextStudio = studios.find((s) => s.id === id);
          setActiveRoomId(nextStudio?.rooms[0]?.id ?? null);
          setStudioTab("overview");
          setConfirmDeleteStudio(null);
        }}
        onNewStudio={() => setStudioModal({ mode: "create" })}
        onOpenPresets={() => setPresetsOpen(true)}
        onToggleTheme={() => setTheme((t) => (t === "dark" ? "light" : "dark"))}
        onOpenConnect={() => setConnectOpen(true)}
        onOpenInbox={() => setInboxOpen(true)}
        onSwitchWorkspace={() => void handleSwitchWorkspace()}
      />

      <main className="canvas">
        {error && <div className="error-banner">{error}</div>}
        {seedNotice && (
          <div className="notice-banner">
            <span>{seedNotice}</span>
            <button
              type="button"
              className="btn btn-sm btn-ghost"
              onClick={() => setSeedNotice(null)}
            >
              Dismiss
            </button>
          </div>
        )}

        {activeCentralBoard ? (
          <>
            <div className="page-header">
              <div>
                <h1 className="page-title">Board</h1>
                <p className="page-sub">
                  Multi-agent Central Message Board &amp; Spatial Operations Canvas
                </p>
              </div>
              <div className="segmented" role="tablist" aria-label="Board view">
                <button
                  type="button"
                  role="tab"
                  aria-selected={centralBoardTab === "messages"}
                  className={`seg-btn ${
                    centralBoardTab === "messages" ? "active" : ""
                  }`}
                  onClick={() => setCentralBoardTab("messages")}
                >
                  Message Board
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={centralBoardTab === "canvas"}
                  className={`seg-btn ${
                    centralBoardTab === "canvas" ? "active" : ""
                  }`}
                  onClick={() => setCentralBoardTab("canvas")}
                >
                  Spatial Canvas
                </button>
              </div>
            </div>

            {centralBoardTab === "messages" ? (
              <AgencyChatPanel
                studio={null}
                activeRoom={null}
                agents={approvedAgents}
              />
            ) : (
              <CanvasBoardPanel mode="central" />
            )}
          </>
        ) : !activeStudio ? (
          <>
            <div className="page-header">
              <div>
                <h1 className="page-title">Home</h1>
                <p className="page-sub">
                  <span className="num">{studios.length}</span>{" "}
                  {studios.length === 1 ? "studio" : "studios"} ·{" "}
                  <span className="num">{totalRooms}</span>{" "}
                  {totalRooms === 1 ? "room" : "rooms"} ·{" "}
                  <span className="num">{approvedAgents.length}</span>{" "}
                  {approvedAgents.length === 1 ? "agent" : "agents"} ·{" "}
                  <span className="mono-path">{snapshot?.workspacePath}</span>
                </p>
              </div>
              <div className="header-actions">
                {pendingApprovals.length > 0 && (
                  <button
                    type="button"
                    className="btn btn-inbox-alert"
                    onClick={() => setInboxOpen(true)}
                  >
                    <span className="num">{pendingApprovals.length}</span>{" "}
                    pending in Inbox
                  </button>
                )}
                <button
                  type="button"
                  className="btn"
                  disabled={seedingStudios}
                  onClick={() => void handleSeedStudios()}
                  title="Populate KDP, Roblox Games, and Anime Short Form Studio without overwriting existing studios"
                >
                  {seedingStudios ? "Seeding…" : "Seed Studios"}
                </button>
                <button
                  type="button"
                  className={`btn ${customizingHome ? "btn-primary" : ""}`}
                  onClick={() => setCustomizingHome((c) => !c)}
                >
                  {customizingHome ? "Done layout" : "Customize Home"}
                </button>
                <button
                  type="button"
                  className="btn"
                  onClick={() => setConnectOpen(true)}
                >
                  Connect agent
                </button>
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() => setStudioModal({ mode: "create" })}
                >
                  New studio
                </button>
              </div>
            </div>

            {customizingHome && (
              <div className="card layout-editor-bar">
                <div className="section-header" style={{ marginBottom: 8 }}>
                  <h2 className="section-title">Home Widgets Layout</h2>
                  <span className="feed-sub">
                    Reorder or hide widgets — saved to{" "}
                    <span className="mono-path">arachne.json</span>
                  </span>
                </div>
                <div className="layout-widget-list">
                  {homeLayout.map((wid, idx) => {
                    const hidden = hiddenWidgets.includes(wid);
                    return (
                      <div key={wid} className="layout-widget-row">
                        <span className={hidden ? "muted-strike" : ""}>
                          {HOME_WIDGET_LABELS[wid] ?? wid}
                        </span>
                        <div className="row-actions">
                          <button
                            type="button"
                            className="btn btn-sm btn-ghost"
                            disabled={idx === 0}
                            onClick={() => handleMoveWidget(wid, -1)}
                          >
                            ↑
                          </button>
                          <button
                            type="button"
                            className="btn btn-sm btn-ghost"
                            disabled={idx === homeLayout.length - 1}
                            onClick={() => handleMoveWidget(wid, 1)}
                          >
                            ↓
                          </button>
                          <button
                            type="button"
                            className="btn btn-sm"
                            onClick={() => handleToggleWidget(wid)}
                          >
                            {hidden ? "Show" : "Hide"}
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}

            {homeLayout
              .filter((wid) => !hiddenWidgets.includes(wid))
              .map((wid) => {
                if (wid === "spiderweb") {
                  return (
                    <SpiderwebCanvas
                      key="spiderweb"
                      graph={spiderweb}
                      theme={theme}
                      spiderwebStyle={spiderwebStyle}
                      report={ceoReport}
                      onSelectStudio={openStudioAndRoom}
                      onOpenInbox={() => setInboxOpen(true)}
                    />
                  );
                }
                if (wid === "ceo") {
                  return (
                    <CeoMorningReportPanel
                      key="ceo"
                      report={ceoReport}
                      onSelectStudio={openStudioAndRoom}
                      onOpenInbox={() => setInboxOpen(true)}
                    />
                  );
                }
                if (wid === "activity") {
                  return (
                    <ActivityFeedPanel
                      key="activity"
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
                      onSelectStudio={(id) => openStudioAndRoom(id)}
                    />
                  );
                }
                if (wid === "studios") {
                  return (
                    <section key="studios">
                      <div className="section-header">
                        <h2 className="section-title">Studios</h2>
                        <span className="section-meta num">{studios.length}</span>
                      </div>

                      {studios.length === 0 ? (
                        <div className="empty-slot">
                          <p>
                            No studios yet. Seed your KDP, Roblox Games, and Anime Short Form Studio workspace in one click, or create a custom studio.
                          </p>
                          <div className="row-actions" style={{ justifyContent: "center" }}>
                            <button
                              type="button"
                              className="btn btn-primary"
                              disabled={seedingStudios}
                              onClick={() => void handleSeedStudios()}
                            >
                              {seedingStudios ? "Seeding…" : "Seed Studios (KDP, Roblox, Anime)"}
                            </button>
                            <button
                              type="button"
                              className="btn"
                              onClick={() => setStudioModal({ mode: "create" })}
                            >
                              Create custom studio
                            </button>
                          </div>
                        </div>
                      ) : (
                        <div className="grid-2">
                          {studios.map((s) => {
                            const studioAgentCount = approvedAgents.filter(
                              (a) => a.studioId === s.id
                            ).length;
                            return (
                              <div key={s.id} className="studio-card">
                                <button
                                  type="button"
                                  className="studio-card-btn"
                                  onClick={() => openStudioAndRoom(s.id)}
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
                                    {studioAgentCount > 0 && (
                                      <>
                                        {" "}
                                        ·{" "}
                                        <span className="num">
                                          {studioAgentCount}
                                        </span>{" "}
                                        {studioAgentCount === 1
                                          ? "agent"
                                          : "agents"}
                                      </>
                                    )}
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
                            );
                          })}
                        </div>
                      )}
                    </section>
                  );
                }
                return null;
              })}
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
                  {activeStudio.rooms.length === 1 ? "room" : "rooms"} ·{" "}
                  <span className="num">{activeStudioAgents.length}</span>{" "}
                  {activeStudioAgents.length === 1 ? "agent" : "agents"}
                  {activeStudioPending.length > 0 && (
                    <>
                      {" "}
                      ·{" "}
                      <button
                        type="button"
                        className="inline-link-pill"
                        onClick={() => setInboxOpen(true)}
                      >
                        <span className="num">{activeStudioPending.length}</span>{" "}
                        pending approval
                      </button>
                    </>
                  )}
                </p>
              </div>

              <div className="header-actions">
                <button
                  type="button"
                  className="btn"
                  onClick={() => setConnectOpen(true)}
                >
                  Connect agent
                </button>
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

            <div className="studio-subnav" role="tablist" aria-label="Studio views">
              {(
                [
                  ["overview", "Pixel Office & Rooms"],
                  ["chat", "Agency Chat"],
                  ["notes", "Notes"],
                  ["canvas", "Canvas"],
                  ["showcase", "Showcase"],
                  ["checklist", "Checklist"],
                  ["toolbelt", "Toolbelt"],
                ] as const
              ).map(([tabId, label]) => (
                <button
                  key={tabId}
                  type="button"
                  role="tab"
                  aria-selected={studioTab === tabId}
                  className={`studio-subnav-tab ${
                    studioTab === tabId ? "active" : ""
                  }`}
                  onClick={() => setStudioTab(tabId)}
                >
                  {label}
                </button>
              ))}
            </div>

            {studioTab === "chat" && (
              <AgencyChatPanel
                studio={activeStudio}
                activeRoom={activeRoom}
                agents={activeStudioAgents}
              />
            )}

            {studioTab === "notes" && (
              <NotesPanel studio={activeStudio} activeRoom={activeRoom} />
            )}

            {studioTab === "canvas" && (
              <CanvasBoardPanel studioId={activeStudio.id} room={activeRoom} />
            )}

            {studioTab === "showcase" && (
              <ShowcaseWallPanel studio={activeStudio} activeRoom={activeRoom} />
            )}

            {studioTab === "checklist" && (
              <ChecklistBoardPanel studio={activeStudio} />
            )}

            {studioTab === "toolbelt" && (
              <ToolbeltPanel studio={activeStudio} onUpdated={refresh} />
            )}

            {studioTab === "overview" && activeRoom && (
              <section className="card">
                <div className="section-header">
                  <div className="room-selector-row">
                    <h2 className="section-title">{activeRoom.name}</h2>
                    {activeStudio.rooms.length > 1 && (
                      <div className="room-tabs-inline">
                        {activeStudio.rooms.map((r) => (
                          <button
                            key={r.id}
                            type="button"
                            className={`filter-chip ${
                              activeRoom.id === r.id ? "active" : ""
                            }`}
                            onClick={() => setActiveRoomId(r.id)}
                          >
                            {r.name}
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                  <span className="mono-path">rooms/{activeRoom.id}</span>
                </div>

                {isMissionControlRoom ? (
                  <MissionControlRoomView
                    room={activeRoom}
                    agents={activeRoomAgents}
                    allRooms={activeStudio.rooms}
                    onUpdateAgent={async (agentId, updates) => {
                      await api.updateAgentAssignment(agentId, updates);
                      await refreshAgents();
                    }}
                    onCustomizeAgent={(agent) => setCustomizingAgent(agent)}
                    onOpenConnect={() => setConnectOpen(true)}
                  />
                ) : isFlatEditorialRoom ? (
                  <FlatEditorialRoomView
                    room={activeRoom}
                    agents={activeRoomAgents}
                    allRooms={activeStudio.rooms}
                    onUpdateAgent={async (agentId, updates) => {
                      await api.updateAgentAssignment(agentId, updates);
                      await refreshAgents();
                    }}
                    onCustomizeAgent={(agent) => setCustomizingAgent(agent)}
                    onOpenConnect={() => setConnectOpen(true)}
                  />
                ) : (
                  <PixelOfficeCanvas
                    room={activeRoom}
                    studioColour={activeStudio.colour}
                    agents={activeRoomAgents}
                    allRooms={activeStudio.rooms}
                    preset={activePreset}
                    theme={theme}
                    onChangeRoomStyle={async (style) => {
                      await api.setRoomStyle(
                        activeStudio.id,
                        activeRoom.id,
                        style
                      );
                      await refresh();
                    }}
                    onUpdateAgent={async (agentId, updates) => {
                      await api.updateAgentAssignment(agentId, updates);
                      await refreshAgents();
                    }}
                    onCustomizeAgent={(agent) => setCustomizingAgent(agent)}
                    onOpenConnect={() => setConnectOpen(true)}
                  />
                )}

                <RoomCanvasPreview
                  studioId={activeStudio.id}
                  room={activeRoom}
                  onOpenCanvasBoard={() => setStudioTab("canvas")}
                />

                <RoomAgencyPreview
                  studioId={activeStudio.id}
                  room={activeRoom}
                  onOpenAgencyChat={() => setStudioTab("chat")}
                />
              </section>
            )}

            {studioTab === "overview" && (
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
                  {activeStudio.rooms.map((r) => {
                    const roomAgents = activeStudioAgents.filter(
                      (a) => a.roomId === r.id
                    );
                    return (
                      <div
                        key={r.id}
                        className={`room-card ${
                          activeRoom?.id === r.id ? "room-card-active" : ""
                        }`}
                      >
                        <button
                          type="button"
                          className="studio-card-btn"
                          onClick={() => setActiveRoomId(r.id)}
                        >
                          <div className="card-title-row">
                            <span>{r.name}</span>
                            {roomAgents.length > 0 && (
                              <span className="room-agent-pill num">
                                {roomAgents.length}{" "}
                                {roomAgents.length === 1 ? "agent" : "agents"}
                              </span>
                            )}
                          </div>
                          <p className="card-desc">
                            {r.description || "No description"}
                          </p>
                          {roomAgents.length > 0 && (
                            <div className="room-agent-list">
                              {roomAgents.map((a) => (
                                <span
                                  key={a.id}
                                  className="agent-chip"
                                  title={a.statusLine || a.role}
                                >
                                  <span
                                    className="studio-dot"
                                    style={{
                                      backgroundColor: a.visualSpec.primaryColour,
                                    }}
                                  />
                                  <span>{a.name}</span>
                                  <span className="agent-state-tag">{a.state}</span>
                                </span>
                              ))}
                            </div>
                          )}
                        </button>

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
                    );
                  })}
                </div>
              )}
              </section>
            )}

            {studioTab === "overview" && activeStudioAgents.length > 0 && (
              <section>
                <div className="section-header">
                  <h2 className="section-title">Assigned agents</h2>
                  <span className="section-meta num">
                    {activeStudioAgents.length}
                  </span>
                </div>
                <div className="agent-summary-strip">
                  {activeStudioAgents.map((a) =>
                    isAvatarChipMode ? (
                      <AgentAvatarChip
                        key={a.id}
                        agent={a}
                        compact
                        onClick={() => setCustomizingAgent(a)}
                      />
                    ) : isMinimalBadgeMode ? (
                      <button
                        key={a.id}
                        type="button"
                        className="editorial-agent-pill"
                        onClick={() => setCustomizingAgent(a)}
                      >
                        <span
                          className="editorial-monogram sm"
                          style={{
                            backgroundColor:
                              a.visualSpec.primaryColour || "#1d4ed8",
                          }}
                        >
                          {a.name.slice(0, 2).toUpperCase()}
                        </span>
                        <span className="agent-summary-name">{a.name}</span>
                        <span className={`agent-state-tag state-${a.state}`}>
                          {a.state}
                        </span>
                      </button>
                    ) : (
                      <div key={a.id} className="agent-summary-card">
                        <PixelAvatar
                          spec={a.visualSpec}
                          state={a.state}
                          size={42}
                        />
                        <div className="agent-summary-body">
                          <div className="agent-summary-head">
                            <span className="agent-summary-name">{a.name}</span>
                            <span className={`agent-state-tag state-${a.state}`}>
                              {a.state}
                            </span>
                            <span className="actor-tag">{a.clientType}</span>
                          </div>
                          <div className="agent-summary-sub">
                            {a.statusLine || a.role}
                            {a.roomId ? ` · rooms/${a.roomId}` : ""}
                          </div>
                        </div>
                        <button
                          type="button"
                          className="btn btn-sm btn-ghost"
                          onClick={() => setCustomizingAgent(a)}
                          title="Customize agent visual"
                        >
                          Edit look
                        </button>
                      </div>
                    )
                  )}
                </div>
              </section>
            )}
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

      {inboxOpen && (
        <ApprovalInboxDrawer
          approvals={approvals}
          agents={agents}
          studios={studios}
          onDecide={handleDecideApproval}
          onClose={() => setInboxOpen(false)}
        />
      )}

      {connectOpen && (
        <JoinSnippetModal
          studios={studios}
          initialStudioId={activeStudio?.id ?? null}
          initialRoomId={activeRoom?.id ?? null}
          mcpStatus={mcpStatus}
          onClose={() => setConnectOpen(false)}
        />
      )}

      {presetsOpen && (
        <PresetSwitcherModal
          activePresetId={snapshot?.config.preset ?? "pixel-office"}
          config={snapshot?.config ?? null}
          onSelectPreset={async (presetId) => {
            await api.setActivePreset(presetId);
            await refresh();
          }}
          onWorkspaceChanged={refresh}
          onClose={() => setPresetsOpen(false)}
        />
      )}

      {customizingAgent && (
        <AgentVisualModal
          agent={customizingAgent}
          onSave={async (agentId, visualSpec) => {
            await api.updateAgentCharacter(agentId, visualSpec);
            await refreshAgents();
          }}
          onClose={() => setCustomizingAgent(null)}
        />
      )}
    </div>
  );
}

export default App;
