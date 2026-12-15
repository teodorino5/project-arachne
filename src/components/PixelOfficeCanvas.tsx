import { useEffect, useRef, useState } from "react";
import {
  AGENT_STATES,
  Agent,
  PresetManifest,
  ROOM_STYLE_LABELS,
  Room,
} from "../types";
import {
  AgentHitBox,
  FALLBACK_PRESET,
  renderPixelOfficeRoom,
} from "../canvas/pixelRoom";
import { PixelAvatar } from "./PixelAvatar";

interface PixelOfficeCanvasProps {
  room: Room;
  studioColour: string;
  agents: Agent[];
  allRooms: Room[];
  preset: PresetManifest | null;
  theme?: "dark" | "light";
  onChangeRoomStyle: (style: string) => Promise<void>;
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

export function PixelOfficeCanvas({
  room,
  studioColour,
  agents,
  allRooms,
  preset,
  theme = "light",
  onChangeRoomStyle,
  onUpdateAgent,
  onCustomizeAgent,
  onOpenConnect,
}: PixelOfficeCanvasProps) {
  const activePreset = preset ?? FALLBACK_PRESET;
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const hitBoxesRef = useRef<AgentHitBox[]>([]);

  const [canvasWidth, setCanvasWidth] = useState(640);
  const [frame, setFrame] = useState(0);
  const [isPaused, setIsPaused] = useState(false);
  const [selectedAgentId, setSelectedAgentId] = useState<string | null>(null);
  const [hoveredAgentId, setHoveredAgentId] = useState<string | null>(null);
  const [statusDraft, setStatusDraft] = useState("");
  const [savingAgent, setSavingAgent] = useState(false);
  const [savingStyle, setSavingStyle] = useState(false);

  const selectedAgent =
    agents.find((a) => a.id === selectedAgentId) ?? null;

  useEffect(() => {
    if (selectedAgent) {
      setStatusDraft(selectedAgent.statusLine || "");
    }
  }, [selectedAgent?.id, selectedAgent?.statusLine]);

  // Responsive canvas width via ResizeObserver
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const update = () => {
      const next = Math.max(320, Math.floor(el.clientWidth));
      setCanvasWidth(next);
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Pause/throttle animation when hidden, unfocused, or prefers-reduced-motion
  useEffect(() => {
    const reducedMotion =
      typeof window !== "undefined" &&
      window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

    let focused =
      typeof document !== "undefined"
        ? !document.hidden && document.hasFocus()
        : true;
    let timerId: number | null = null;

    const frameMs = Math.max(84, activePreset.frameMs || 84);

    const stopLoop = () => {
      if (timerId !== null) {
        window.clearInterval(timerId);
        timerId = null;
      }
    };

    const startLoop = () => {
      stopLoop();
      if (reducedMotion || !focused || agents.length === 0) {
        setIsPaused(!focused && !reducedMotion && agents.length > 0);
        return;
      }
      setIsPaused(false);
      timerId = window.setInterval(() => {
        setFrame((f) => (f + 1) % 10000);
      }, frameMs);
    };

    const syncState = () => {
      focused = !document.hidden && document.hasFocus();
      startLoop();
    };

    const onBlur = () => {
      focused = false;
      startLoop();
    };

    const onFocus = () => {
      focused = !document.hidden;
      startLoop();
    };

    document.addEventListener("visibilitychange", syncState);
    window.addEventListener("blur", onBlur);
    window.addEventListener("focus", onFocus);

    startLoop();

    return () => {
      stopLoop();
      document.removeEventListener("visibilitychange", syncState);
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("focus", onFocus);
    };
  }, [activePreset.frameMs, agents.length]);

  const canvasHeight = agents.length > 4 ? 330 : 250;

  // Render 2D canvas whenever visual inputs or frame tick change
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.round(canvasWidth * dpr);
    canvas.height = Math.round(canvasHeight * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    hitBoxesRef.current = renderPixelOfficeRoom({
      ctx,
      width: canvasWidth,
      height: canvasHeight,
      room,
      agents,
      preset: activePreset,
      studioColour,
      frame,
      selectedAgentId,
      hoveredAgentId,
      theme,
    });
  }, [
    canvasWidth,
    canvasHeight,
    room,
    agents,
    activePreset,
    studioColour,
    frame,
    selectedAgentId,
    hoveredAgentId,
    theme,
  ]);

  function findAgentAt(clientX: number, clientY: number): Agent | null {
    const canvas = canvasRef.current;
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    for (const box of hitBoxesRef.current) {
      if (
        x >= box.x &&
        x <= box.x + box.width &&
        y >= box.y &&
        y <= box.y + box.height
      ) {
        return box.agent;
      }
    }
    return null;
  }

  async function handleStyleChange(nextStyle: string) {
    setSavingStyle(true);
    try {
      await onChangeRoomStyle(nextStyle);
    } finally {
      setSavingStyle(false);
    }
  }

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

  const availableStyles =
    activePreset.roomStyles.length > 0
      ? activePreset.roomStyles
      : FALLBACK_PRESET.roomStyles;

  return (
    <div className="pixel-room-shell">
      <div className="pixel-room-toolbar">
        <div className="pixel-room-meta">
          <span className="pixel-room-preset-pill">{activePreset.name}</span>
          <span className="section-meta num">
            {agents.length} {agents.length === 1 ? "agent" : "agents"}
          </span>
          {isPaused && (
            <span className="pixel-paused-pill" title="Animation paused while window is unfocused to save CPU">
              Idle paused
            </span>
          )}
        </div>

        <div className="pixel-room-controls">
          <label className="inline-select-label">
            <span>Style</span>
            <select
              value={room.style || "pixel-office"}
              disabled={savingStyle}
              onChange={(e) => void handleStyleChange(e.target.value)}
            >
              {availableStyles.map((st) => (
                <option key={st} value={st}>
                  {ROOM_STYLE_LABELS[st] ?? st}
                </option>
              ))}
            </select>
          </label>
          <button
            type="button"
            className="btn btn-sm"
            onClick={onOpenConnect}
          >
            + Connect agent
          </button>
        </div>
      </div>

      <div ref={containerRef} className="pixel-canvas-frame">
        <canvas
          ref={canvasRef}
          style={{
            width: canvasWidth,
            height: canvasHeight,
            cursor: hoveredAgentId ? "pointer" : "default",
          }}
          onMouseMove={(e) => {
            const hit = findAgentAt(e.clientX, e.clientY);
            const nextId = hit?.id ?? null;
            if (nextId !== hoveredAgentId) {
              setHoveredAgentId(nextId);
            }
          }}
          onMouseLeave={() => setHoveredAgentId(null)}
          onClick={(e) => {
            const hit = findAgentAt(e.clientX, e.clientY);
            setSelectedAgentId(hit ? hit.id : null);
          }}
        />
      </div>

      {selectedAgent && (
        <div className="agent-inspector-bar">
          <div className="agent-inspector-head">
            <div className="agent-inspector-identity">
              <PixelAvatar
                spec={selectedAgent.visualSpec}
                state={selectedAgent.state}
                size={40}
              />
              <div>
                <div className="agent-summary-head">
                  <span className="agent-summary-name">
                    {selectedAgent.name}
                  </span>
                  <span className={`agent-state-tag state-${selectedAgent.state}`}>
                    {selectedAgent.state}
                  </span>
                  <span className="actor-tag">{selectedAgent.clientType}</span>
                </div>
                <div className="agent-summary-sub">
                  {selectedAgent.role || "Studio agent"} ·{" "}
                  <span className="mono-path">
                    {selectedAgent.visualSpec.body} /{" "}
                    {selectedAgent.visualSpec.accessory} /{" "}
                    {selectedAgent.visualSpec.prop}
                  </span>
                </div>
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
