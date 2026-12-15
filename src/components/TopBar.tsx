import { Studio } from "../types";

interface TopBarProps {
  studios: Studio[];
  activeStudioId: string | null;
  activeCentralBoard: boolean;
  activePresetName: string;
  theme: "dark" | "light";
  unreadByStudio: Record<string, number>;
  pendingApprovalsCount: number;
  mcpRunning: boolean;
  workspacePath: string;
  onSelectHome: () => void;
  onSelectCentralBoard: () => void;
  onSelectStudio: (id: string) => void;
  onNewStudio: () => void;
  onOpenPresets: () => void;
  onToggleTheme: () => void;
  onOpenConnect: () => void;
  onOpenInbox: () => void;
  onSwitchWorkspace: () => void;
}

function compactPath(fullPath: string): string {
  const parts = fullPath.split("/").filter(Boolean);
  if (parts.length <= 2) return fullPath;
  return `…/${parts.slice(-2).join("/")}`;
}

export function TopBar({
  studios,
  activeStudioId,
  activeCentralBoard,
  activePresetName,
  theme,
  unreadByStudio,
  pendingApprovalsCount,
  mcpRunning,
  workspacePath,
  onSelectHome,
  onSelectCentralBoard,
  onSelectStudio,
  onNewStudio,
  onOpenPresets,
  onToggleTheme,
  onOpenConnect,
  onOpenInbox,
  onSwitchWorkspace,
}: TopBarProps) {
  return (
    <header className="topbar">
      <div className="topbar-left">
        <button
          type="button"
          className="brand"
          onClick={onSelectHome}
          title="Arachne Home"
        >
          <svg
            width="16"
            height="16"
            viewBox="0 0 16 16"
            fill="none"
            aria-hidden="true"
          >
            <circle cx="8" cy="8" r="2.2" fill="#247b50" />
            <path
              d="M8 1.5V5M8 11V14.5M1.5 8H5M11 8H14.5M3.4 3.4L5.9 5.9M10.1 10.1L12.6 12.6M12.6 3.4L10.1 5.9M5.9 10.1L3.4 12.6"
              stroke="currentColor"
              strokeWidth="1.35"
              strokeLinecap="round"
            />
          </svg>
          <span>Arachne</span>
        </button>

        <div className="divider-v" />

        <button
          type="button"
          className={`studio-tab ${
            activeStudioId === null && !activeCentralBoard ? "active" : ""
          }`}
          onClick={onSelectHome}
        >
          Home
        </button>

        <button
          type="button"
          className={`studio-tab ${activeCentralBoard ? "active" : ""}`}
          onClick={onSelectCentralBoard}
          title="Central workspace board (board.json)"
        >
          Board
        </button>
      </div>

      <nav className="studios-strip" aria-label="Studios">
        {studios.map((s) => {
          const unread = unreadByStudio[s.id] ?? 0;
          return (
            <button
              key={s.id}
              type="button"
              className={`studio-tab ${activeStudioId === s.id ? "active" : ""}`}
              onClick={() => onSelectStudio(s.id)}
              title={
                unread > 0
                  ? `${s.name} — ${unread} new event${unread === 1 ? "" : "s"}`
                  : s.name
              }
            >
              <span
                className={`studio-dot ${unread > 0 ? "active-glow" : ""}`}
                style={{
                  backgroundColor: s.colour,
                  boxShadow:
                    unread > 0
                      ? `0 0 0 3px color-mix(in srgb, ${s.colour} 24%, transparent)`
                      : undefined,
                }}
                aria-hidden="true"
              />
              <span>{s.name}</span>
              <span className="studio-count num">{s.rooms.length}</span>
            </button>
          );
        })}

        <button
          type="button"
          className="btn btn-sm btn-ghost"
          onClick={onNewStudio}
        >
          + Studio
        </button>
      </nav>

      <div className="topbar-right">
        <button
          type="button"
          className="btn btn-sm"
          onClick={onToggleTheme}
          title={theme === "dark" ? "Switch to light mode" : "Switch to dark mode"}
          aria-label={theme === "dark" ? "Switch to light mode" : "Switch to dark mode"}
        >
          {theme === "dark" ? (
            <svg width="13" height="13" viewBox="0 0 16 16" fill="none" aria-hidden="true">
              <circle cx="8" cy="8" r="3.2" stroke="currentColor" strokeWidth="1.4" />
              <path d="M8 1.5V3M8 13V14.5M1.5 8H3M13 8H14.5M3.4 3.4L4.5 4.5M11.5 11.5L12.6 12.6M12.6 3.4L11.5 4.5M4.5 11.5L3.4 12.6" stroke="currentColor" strokeWidth="1.35" strokeLinecap="round" />
            </svg>
          ) : (
            <svg width="13" height="13" viewBox="0 0 16 16" fill="none" aria-hidden="true">
              <path d="M13.2 9.6A5.5 5.5 0 0 1 6.4 2.8a5.5 5.5 0 1 0 6.8 6.8Z" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round" />
            </svg>
          )}
          <span>{theme === "dark" ? "Light" : "Dark"}</span>
        </button>

        <button
          type="button"
          className="btn btn-sm"
          onClick={onOpenPresets}
          title={`Visual preset: ${activePresetName}`}
        >
          <span>{activePresetName}</span>
        </button>

        <button
          type="button"
          className="btn btn-sm"
          onClick={onOpenConnect}
          title="Connect Claude or MCP agent"
        >
          <span
            className={`status-dot ${mcpRunning ? "online" : "offline"}`}
            aria-hidden="true"
          />
          <span>Connect Agent</span>
        </button>

        <button
          type="button"
          className={`btn btn-sm ${pendingApprovalsCount > 0 ? "btn-inbox-alert" : ""}`}
          onClick={onOpenInbox}
          title="Approval Inbox"
        >
          <span>Inbox</span>
          {pendingApprovalsCount > 0 && (
            <span className="inbox-badge num">{pendingApprovalsCount}</span>
          )}
        </button>

        <button
          type="button"
          className="btn btn-sm workspace-pill"
          onClick={onSwitchWorkspace}
          title={`Workspace: ${workspacePath}\nClick to switch folder`}
        >
          {compactPath(workspacePath)}
        </button>
      </div>
    </header>
  );
}
