import { Agent } from "../types";
import { formatPlatformLabel } from "./AgencyChatPanel";

interface AgentAvatarChipProps {
  agent: Agent;
  selected?: boolean;
  compact?: boolean;
  onClick?: () => void;
}

const STATE_RING_COLOR: Record<string, string> = {
  working: "#2dd4bf",
  researching: "#f59e0b",
  idle: "#64748b",
  blocked: "#f87171",
  done: "#34d399",
};

function getInitials(name: string): string {
  return name
    .split(/[\s-_]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((p) => p[0]?.toUpperCase() ?? "")
    .join("");
}

function PropGlyph({ prop }: { prop: string }) {
  const key = (prop || "laptop").toLowerCase();
  if (key === "book" || key === "clipboard") {
    return (
      <svg width="11" height="11" viewBox="0 0 16 16" fill="none" aria-hidden="true">
        <rect x="3" y="2.5" width="10" height="11" rx="1.5" stroke="currentColor" strokeWidth="1.4" />
        <path d="M6 6H10M6 9H10" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" />
      </svg>
    );
  }
  if (key === "gamepad") {
    return (
      <svg width="11" height="11" viewBox="0 0 16 16" fill="none" aria-hidden="true">
        <rect x="2" y="5" width="12" height="6.5" rx="3" stroke="currentColor" strokeWidth="1.4" />
        <circle cx="5.5" cy="8.2" r="1" fill="currentColor" />
        <circle cx="10.8" cy="7.6" r="0.8" fill="currentColor" />
        <circle cx="9.6" cy="9.1" r="0.8" fill="currentColor" />
      </svg>
    );
  }
  if (key === "camera") {
    return (
      <svg width="11" height="11" viewBox="0 0 16 16" fill="none" aria-hidden="true">
        <rect x="2" y="4.5" width="12" height="8" rx="1.5" stroke="currentColor" strokeWidth="1.4" />
        <circle cx="8" cy="8.5" r="2.2" stroke="currentColor" strokeWidth="1.3" />
      </svg>
    );
  }
  if (key === "coffee") {
    return (
      <svg width="11" height="11" viewBox="0 0 16 16" fill="none" aria-hidden="true">
        <path d="M3 6H11V10.5C11 12 9.8 13 8.3 13H5.7C4.2 13 3 12 3 10.5V6Z" stroke="currentColor" strokeWidth="1.4" />
        <path d="M11 7H12.5C13.3 7 13.8 7.5 13.8 8.3C13.8 9 13.3 9.6 12.5 9.6H11" stroke="currentColor" strokeWidth="1.3" />
      </svg>
    );
  }
  // Default laptop/terminal glyph
  return (
    <svg width="11" height="11" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <rect x="3" y="3.5" width="10" height="7" rx="1.2" stroke="currentColor" strokeWidth="1.4" />
      <path d="M1.8 12.5H14.2" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
    </svg>
  );
}

/**
 * Sleek Mission Control avatar chip with glowing status ring,
 * mapping CharacterVisualSpec colours, accessory, and prop without image generation.
 */
export function AgentAvatarChip({
  agent,
  selected = false,
  compact = false,
  onClick,
}: AgentAvatarChipProps) {
  const stateKey = (agent.state || "idle").toLowerCase();
  const ringColor = STATE_RING_COLOR[stateKey] ?? STATE_RING_COLOR.idle;
  const primary = agent.visualSpec.primaryColour || "#2dd4bf";
  const secondary = agent.visualSpec.secondaryColour || "#f59e0b";
  const isLive =
    stateKey === "working" ||
    stateKey === "researching" ||
    stateKey === "blocked";

  return (
    <button
      type="button"
      className={`mc-avatar-chip ${selected ? "selected" : ""} ${
        compact ? "compact" : ""
      } state-${stateKey}`}
      onClick={onClick}
      style={{ ["--mc-ring" as string]: ringColor }}
    >
      <div className="mc-chip-avatar-wrap">
        <span
          className={`mc-chip-ring ${isLive ? "is-live" : ""}`}
          style={{
            borderColor: ringColor,
            boxShadow: isLive
              ? `0 0 12px color-mix(in srgb, ${ringColor} 45%, transparent)`
              : undefined,
          }}
        >
          <span
            className="mc-chip-core"
            style={{
              background: `linear-gradient(135deg, ${primary}, color-mix(in srgb, ${primary} 55%, ${secondary}))`,
            }}
          >
            {getInitials(agent.name)}
          </span>
        </span>
        <span
          className="mc-chip-status-dot"
          style={{ backgroundColor: ringColor }}
          title={agent.state}
        />
      </div>

      <div className="mc-chip-body">
        <div className="mc-chip-head">
          <span className="mc-chip-name">{agent.name}</span>
          <span className={`platform-badge platform-${formatPlatformLabel(agent.clientType).tone}`}>
            {formatPlatformLabel(agent.clientType).label}
          </span>
          <span className={`agent-state-tag state-${stateKey}`}>
            {agent.state}
          </span>
        </div>
        <div className="mc-chip-status">
          {agent.statusLine || agent.role || "Standing by"}
        </div>
        {!compact && (
          <div className="mc-chip-traits">
            <span className="mc-trait-pill">
              <PropGlyph prop={agent.visualSpec.prop} />
              <span>{agent.visualSpec.prop || "laptop"}</span>
            </span>
            {agent.visualSpec.accessory &&
              agent.visualSpec.accessory !== "none" && (
                <span className="mc-trait-pill">
                  {agent.visualSpec.accessory}
                </span>
              )}
          </div>
        )}
      </div>
    </button>
  );
}
