import { useEffect, useState } from "react";
import { AGENT_STATES, Agent, ROOM_STYLE_LABELS, Room } from "../types";
import { AgentAvatarChip } from "./AgentAvatarChip";

interface MissionControlRoomViewProps {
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

export function MissionControlRoomView({
  room,
  agents,
  allRooms,
  onUpdateAgent,
  onCustomizeAgent,
  onOpenConnect,
}: MissionControlRoomViewProps) {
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
      await onUpdateAgent(selectedAgent.id, {
        statusLine: statusDraft.trim(),
      });
    } finally {
      setSavingAgent(false);
    }
  }

  async function handleMoveRoom(nextRoomId: string) {
    if (!selectedAgent) return;
    setSavingAgent(true);
    try {
      await onUpdateAgent(selectedAgent.id, { roomId: nextRoomId });
      if (nextRoomId !== room.id) {
        setSelectedAgentId(null);
      }
    } finally {
      setSavingAgent(false);
    }
  }

  const activeCount = agents.filter(
    (a) => a.state === "working" || a.state === "researching"
  ).length;
  const blockedCount = agents.filter((a) => a.state === "blocked").length;

  return (
    <div className="mc-room-shell">
      <div className="pixel-room-toolbar">
        <div className="pixel-room-meta">
          <span className="pixel-room-preset-pill">Mission Control</span>
          <span className="section-meta">
            {ROOM_STYLE_LABELS[room.style] ?? room.style}
          </span>
          <span className="section-meta num">
            {activeCount} active
            {blockedCount > 0 ? ` · ${blockedCount} blocked` : ""}
          </span>
        </div>

        <button type="button" className="btn btn-sm" onClick={onOpenConnect}>
          + Connect agent
        </button>
      </div>

      {agents.length === 0 ? (
        <div className="feed-empty">
          No agents assigned to {room.name} yet. Connect or move an agent here to populate the bay.
        </div>
      ) : (
        <div className="mc-chip-grid">
          {agents.map((agent) => (
            <AgentAvatarChip
              key={agent.id}
              agent={agent}
              selected={agent.id === selectedAgentId}
              onClick={() =>
                setSelectedAgentId((prev) =>
                  prev === agent.id ? null : agent.id
                )
              }
            />
          ))}
        </div>
      )}

      {selectedAgent && (
        <div className="agent-inspector-bar">
          <div className="agent-inspector-head">
            <div>
              <div className="agent-summary-head">
                <span className="agent-summary-name">{selectedAgent.name}</span>
                <span
                  className={`agent-state-tag state-${selectedAgent.state}`}
                >
                  {selectedAgent.state}
                </span>
                <span className="actor-tag">{selectedAgent.clientType}</span>
              </div>
              <div className="agent-summary-sub">
                {selectedAgent.role || "Studio agent"}
              </div>
            </div>
            <div className="row-actions">
              {onCustomizeAgent && (
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => onCustomizeAgent(selectedAgent)}
                >
                  Customize visual
                </button>
              )}
              <button
                type="button"
                className="btn btn-sm btn-ghost"
                onClick={() => setSelectedAgentId(null)}
              >
                Close
              </button>
            </div>
          </div>

          <div className="agent-inspector-controls">
            <div className="state-pill-row" role="group" aria-label="Agent state">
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
                  title="Move agent to another room"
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
