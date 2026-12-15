import { useEffect, useState } from "react";
import { Agent, ApprovalItem, Studio } from "../types";

interface ApprovalInboxDrawerProps {
  approvals: ApprovalItem[];
  agents: Agent[];
  studios: Studio[];
  onDecide: (
    approvalId: string,
    decision: "approved" | "rejected",
    note: string | null
  ) => Promise<void>;
  onClose: () => void;
}

function relativeTime(iso: string): string {
  const diffMs = Date.now() - Date.parse(iso);
  if (Number.isNaN(diffMs) || diffMs < 0) return "just now";
  const sec = Math.floor(diffMs / 1000);
  if (sec < 45) return "just now";
  const min = Math.floor(sec / 60);
  if (min < 60) return `${min}m ago`;
  const hr = Math.floor(min / 60);
  if (hr < 24) return `${hr}h ago`;
  const days = Math.floor(hr / 24);
  return `${days}d ago`;
}

function formatPayload(payload: unknown): string {
  if (payload === null || payload === undefined) return "";
  if (typeof payload === "string") return payload;
  try {
    return JSON.stringify(payload, null, 2);
  } catch {
    return String(payload);
  }
}

function AgentVisualBadge({ agent, fallbackName }: { agent?: Agent; fallbackName: string }) {
  const spec = agent?.visualSpec;
  const initials = fallbackName
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((p) => p[0]?.toUpperCase() ?? "")
    .join("") || "?";

  return (
    <div
      className="agent-visual-badge"
      style={{
        backgroundColor: spec?.primaryColour ?? "#475569",
        borderColor: spec?.secondaryColour ?? "#e5e5e1",
      }}
      title={
        spec
          ? `${spec.body} · hair: ${spec.hairStyle} · accessory: ${spec.accessory} · prop: ${spec.prop}`
          : fallbackName
      }
    >
      <span>{initials}</span>
    </div>
  );
}

export function ApprovalInboxDrawer({
  approvals,
  agents,
  studios,
  onDecide,
  onClose,
}: ApprovalInboxDrawerProps) {
  const [tab, setTab] = useState<"pending" | "history">("pending");
  const [notes, setNotes] = useState<Record<string, string>>({});
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const agentMap = new Map(agents.map((a) => [a.id, a]));
  const studioMap = new Map(studios.map((s) => [s.id, s]));

  const pendingItems = approvals.filter((a) => a.status === "pending");
  const decidedItems = approvals.filter((a) => a.status !== "pending");
  const visibleItems = tab === "pending" ? pendingItems : decidedItems;

  async function handleDecision(
    item: ApprovalItem,
    decision: "approved" | "rejected"
  ) {
    setBusyId(item.id);
    setError(null);
    try {
      const note = notes[item.id]?.trim() || null;
      await onDecide(item.id, decision, note);
      setNotes((prev) => {
        const next = { ...prev };
        delete next[item.id];
        return next;
      });
    } catch (err) {
      setError(String(err));
    } finally {
      setBusyId(null);
    }
  }

  function resolveLocation(studioId: string | null, roomId: string | null): string | null {
    if (!studioId) return null;
    const studio = studioMap.get(studioId);
    const studioLabel = studio?.name ?? studioId;
    if (!roomId) return studioLabel;
    const room = studio?.rooms.find((r) => r.id === roomId);
    return `${studioLabel} / ${room?.name ?? roomId}`;
  }

  return (
    <div
      className="drawer-backdrop"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-label="Approval Inbox"
    >
      <aside className="drawer" onClick={(e) => e.stopPropagation()}>
        <div className="drawer-header">
          <div>
            <div className="drawer-title-row">
              <h2>Approval Inbox</h2>
              {pendingItems.length > 0 && (
                <span className="inbox-count-pill num">
                  {pendingItems.length} pending
                </span>
              )}
            </div>
            <p className="drawer-sub">
              Agents wait here before writing notes, pinning items, or entering rooms.
            </p>
          </div>
          <button
            type="button"
            className="btn btn-sm btn-ghost"
            onClick={onClose}
            aria-label="Close inbox"
          >
            Close
          </button>
        </div>

        <div className="drawer-toolbar">
          <div className="segmented" role="tablist" aria-label="Inbox filter">
            <button
              type="button"
              role="tab"
              aria-selected={tab === "pending"}
              className={`seg-btn ${tab === "pending" ? "active" : ""}`}
              onClick={() => setTab("pending")}
            >
              Pending ({pendingItems.length})
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "history"}
              className={`seg-btn ${tab === "history" ? "active" : ""}`}
              onClick={() => setTab("history")}
            >
              History ({decidedItems.length})
            </button>
          </div>
        </div>

        {error && (
          <div className="error-banner" style={{ margin: "0 20px 12px" }}>
            {error}
          </div>
        )}

        <div className="drawer-body">
          {visibleItems.length === 0 ? (
            <div className="feed-empty">
              {tab === "pending"
                ? "Inbox clear — no agents or actions waiting for approval."
                : "No approval decisions recorded yet."}
            </div>
          ) : (
            <ul className="approval-list">
              {visibleItems.map((item) => {
                const agent = agentMap.get(item.agentId);
                const location = resolveLocation(item.studioId, item.roomId);
                const studio = item.studioId ? studioMap.get(item.studioId) : undefined;
                const payloadText = formatPayload(item.payload);
                const isBusy = busyId === item.id;

                return (
                  <li key={item.id} className="approval-card">
                    <div className="approval-card-top">
                      <div className="approval-agent-info">
                        <AgentVisualBadge
                          agent={agent}
                          fallbackName={item.agentName}
                        />
                        <div className="approval-agent-text">
                          <div className="approval-agent-name-row">
                            <span className="approval-agent-name">
                              {item.agentName}
                            </span>
                            <span className="mono-pill">{item.agentId}</span>
                            {agent?.clientType && (
                              <span className="actor-tag">{agent.clientType}</span>
                            )}
                          </div>
                          {agent && (
                            <div className="approval-agent-meta">
                              {agent.role && <span>{agent.role}</span>}
                              {agent.visualSpec && (
                                <span className="approval-spec-summary">
                                  {agent.visualSpec.body} · {agent.visualSpec.prop}
                                  {agent.visualSpec.accessory !== "none"
                                    ? ` · ${agent.visualSpec.accessory}`
                                    : ""}
                                </span>
                              )}
                            </div>
                          )}
                        </div>
                      </div>

                      <div className="approval-badges">
                        <span
                          className={`kind-badge ${
                            item.kind === "agent_join" ? "kind-join" : "kind-action"
                          }`}
                        >
                          {item.kind === "agent_join" ? "Agent join" : "Action"}
                        </span>
                        {item.status !== "pending" && (
                          <span
                            className={`status-pill ${
                              item.status === "approved"
                                ? "status-approved"
                                : "status-rejected"
                            }`}
                          >
                            {item.status}
                          </span>
                        )}
                      </div>
                    </div>

                    <div className="approval-content">
                      <div className="approval-title-row">
                        <span className="approval-title">{item.actionTitle}</span>
                        {location && (
                          <span className="approval-location">
                            {studio && (
                              <span
                                className="studio-dot"
                                style={{ backgroundColor: studio.colour }}
                              />
                            )}
                            <span>{location}</span>
                          </span>
                        )}
                      </div>
                      <p className="approval-summary">{item.summary}</p>
                      {payloadText && (
                        <pre className="approval-payload">{payloadText}</pre>
                      )}
                    </div>

                    {item.status === "pending" ? (
                      <div className="approval-actions">
                        <input
                          type="text"
                          className="approval-note-input"
                          value={notes[item.id] ?? ""}
                          onChange={(e) =>
                            setNotes((prev) => ({
                              ...prev,
                              [item.id]: e.target.value,
                            }))
                          }
                          placeholder="Optional note…"
                          disabled={isBusy}
                        />
                        <div className="approval-buttons">
                          <button
                            type="button"
                            className="btn btn-sm btn-danger"
                            disabled={isBusy}
                            onClick={() => void handleDecision(item, "rejected")}
                          >
                            Reject
                          </button>
                          <button
                            type="button"
                            className="btn btn-sm btn-approve"
                            disabled={isBusy}
                            onClick={() => void handleDecision(item, "approved")}
                          >
                            {isBusy ? "Saving…" : "Approve"}
                          </button>
                        </div>
                      </div>
                    ) : (
                      <div className="approval-history-foot">
                        {item.decisionNote && (
                          <span className="approval-decision-note">
                            Note: {item.decisionNote}
                          </span>
                        )}
                        <span
                          className="feed-time num"
                          title={new Date(
                            item.decidedAt ?? item.createdAt
                          ).toLocaleString()}
                        >
                          Decided {relativeTime(item.decidedAt ?? item.createdAt)}
                        </span>
                      </div>
                    )}

                    <div className="approval-timestamp">
                      <span
                        className="feed-time num"
                        title={new Date(item.createdAt).toLocaleString()}
                      >
                        Requested {relativeTime(item.createdAt)}
                      </span>
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
        </div>
      </aside>
    </div>
  );
}
