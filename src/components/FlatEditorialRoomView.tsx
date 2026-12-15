import { useEffect, useState } from "react";
import { AGENT_STATES, Agent, ROOM_STYLE_LABELS, Room } from "../types";
import { formatPlatformLabel } from "./AgencyChatPanel";

interface FlatEditorialRoomViewProps {
  room: Room;
  agents: Agent[];
  allRooms: Room[];
  onUpdateAgent: (
    agentId: string,
    updates: {
      roomId?: string | null;
      state?: string | null;
      statusLine?: string | null;
    }
  ) => Promise<void>;
  onCustomizeAgent?: (agent: Agent) => void;
  onOpenConnect: () => void;
}

function initials(name: string): string {
  return name
    .split(/[\s-_]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((p) => p[0]?.toUpperCase() ?? "")
    .join("");
}

/**
 * Flat Editorial room view (`roomRenderer === "flat-editorial"` / `agentRenderer === "minimal-badge"`).
 * Pure typographic roster with hairline borders and 0% idle CPU.
 */
export function FlatEditorialRoomView({
  room,
  agents,
  allRooms,
  onUpdateAgent,
  onCustomizeAgent,
  onOpenConnect,
}: FlatEditorialRoomViewProps) {
  const [selectedAgentId, setSelectedAgentId] = useState<string | null>(null);
  const [statusDraft, setStatusDraft] = useState("");
  const [savingAgent, setSavingAgent] = useState(false);

  const selectedAgent = agents.find((a) => a.id === selectedAgentId) ?? null;

  useEffect(() => {
    if (selectedAgent) {
      setStatusDraft(selectedAgent.statusLine || "");
    }
  }, [selectedAgent?.id, selectedAgent?.statusLine]);

  async function handleQuickState(nextState: string) {
    if (!selectedAgent) return;
    setSavingAgent(true);
    try {
      await onUpdateAgent(selectedAgent.id, { state: nextState });
    } finally {
      setSavingAgent(false);
    }
  }

  async function handleStatusSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!selectedAgent) return;
    setSavingAgent(true);
    try {
      await onUpdateAgent(selectedAgent.id, { statusLine: statusDraft.trim() });
    } finally {
      setSavingAgent(false);
    }
  }

  async function handleMoveRoom(nextRoomId: string) {
    if (!selectedAgent) return;
    setSavingAgent(true);
    try {
      await onUpdateAgent(selectedAgent.id, { roomId: nextRoomId });
      if (nextRoomId !== room.id) setSelectedAgentId(null);
    } finally {
      setSavingAgent(false);
    }
  }

  return (
    <div className="editorial-room-shell">
      <div className="pixel-room-toolbar">
        <div className="pixel-room-meta">
          <span className="pixel-room-preset-pill">Flat Editorial</span>
          <span className="section-meta">
            {ROOM_STYLE_LABELS[room.style] ?? room.style}
          </span>
          <span className="section-meta num">
            {agents.length} {agents.length === 1 ? "agent" : "agents"}
          </span>
        </div>

        <button type="button" className="btn btn-sm" onClick={onOpenConnect}>
          + Connect agent
        </button>
      </div>

      {agents.length === 0 ? (
        <div className="feed-empty">
          No agents assigned to {room.name}. Connect an agent to add them to this roster.
        </div>
      ) : (
        <div className="editorial-roster">
          {agents.map((agent) => {
            const isSel = agent.id === selectedAgentId;
            return (
              <div
                key={agent.id}
                className={`editorial-agent-row ${isSel ? "selected" : ""}`}
                onClick={() =>
                  setSelectedAgentId((prev) =>
                    prev === agent.id ? null : agent.id
                  )
                }
                role="button"
                tabIndex={0}
              >
                <div
                  className="editorial-monogram"
                  style={{
                    backgroundColor: agent.visualSpec.primaryColour || "#1d4ed8",
                  }}
                >
                  {initials(agent.name)}
                </div>

                <div className="editorial-agent-main">
                  <div className="editorial-agent-head">
                    <span className="editorial-agent-name">{agent.name}</span>
                    <span className={`platform-badge platform-${formatPlatformLabel(agent.clientType).tone}`}>
                      {formatPlatformLabel(agent.clientType).label}
                    </span>
                    <span className={`agent-state-tag state-${agent.state}`}>
                      {agent.state}
                    </span>
                    <span className="actor-tag">{agent.role || "Agent"}</span>
                  </div>
                  <div className="editorial-agent-sub">
                    {agent.statusLine || "Standing by"}
                  </div>
                </div>

                <div className="editorial-agent-tags">
                  <span className="mono-path">
                    {agent.visualSpec.prop || "laptop"}
                    {agent.visualSpec.accessory &&
                    agent.visualSpec.accessory !== "none"
                      ? ` · ${agent.visualSpec.accessory}`
                      : ""}
                  </span>
                  {onCustomizeAgent && (
                    <button
                      type="button"
                      className="btn btn-sm btn-ghost"
                      onClick={(e) => {
                        e.stopPropagation();
                        onCustomizeAgent(agent);
                      }}
                    >
                      Customize visual
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      )}

      {selectedAgent && (
        <div className="agent-inspector-bar">
          <div className="agent-inspector-head">
            <div className="agent-summary-head">
              <span className="agent-summary-name">{selectedAgent.name}</span>
              <span className={`agent-state-tag state-${selectedAgent.state}`}>
                {selectedAgent.state}
              </span>
            </div>
            <button
              type="button"
              className="btn btn-sm btn-ghost"
              onClick={() => setSelectedAgentId(null)}
            >
              Close
            </button>
          </div>

          <div className="agent-inspector-controls">
            <div className="state-pill-row">
              {AGENT_STATES.map((st) => (
                <button
                  key={st}
                  type="button"
                  disabled={savingAgent}
                  className={`filter-chip ${
                    selectedAgent.state === st ? "active" : ""
                  }`}
                  onClick={() => void handleQuickState(st)}
                >
                  {st}
                </button>
              ))}
            </div>
            <form
              className="agent-status-form"
              onSubmit={(e) => void handleStatusSubmit(e)}
            >
              <input
                type="text"
                value={statusDraft}
                onChange={(e) => setStatusDraft(e.target.value)}
                placeholder="Short status line..."
                maxLength={120}
                disabled={savingAgent}
              />
              <button
                type="submit"
                className="btn btn-sm"
                disabled={savingAgent}
              >
                Update
              </button>
              {allRooms.length > 1 && (
                <select
                  value={selectedAgent.roomId ?? room.id}
                  disabled={savingAgent}
                  onChange={(e) => void handleMoveRoom(e.target.value)}
                >
                  {allRooms.map((r) => (
                    <option key={r.id} value={r.id}>
                      Room: {r.name}
                    </option>
                  ))}
                </select>
              )}
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
