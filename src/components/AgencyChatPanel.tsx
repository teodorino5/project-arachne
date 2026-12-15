import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import { AgencyMessage, Agent, Room, Studio } from "../types";

export function formatPlatformLabel(platform: string | undefined): {
  label: string;
  tone: string;
} {
  const key = (platform || "agent").toLowerCase();
  if (key.includes("claude")) return { label: "Claude", tone: "claude" };
  if (key.includes("codex") || key.includes("openai"))
    return { label: "Codex", tone: "codex" };
  if (key.includes("gemini")) return { label: "Gemini", tone: "gemini" };
  if (key.includes("human")) return { label: "Human", tone: "human" };
  return { label: platform || "Agent", tone: "other" };
}

function formatClockTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

function renderInlineTokens(text: string) {
  // Split inline code, bold, and @mentions cleanly without heavy markdown deps
  const parts = text.split(/(`[^`]+`|\*\*[^*]+\*\*|@[a-zA-Z0-9_-]+)/g);
  return parts.map((part, idx) => {
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      return (
        <code key={idx} className="agency-inline-code">
          {part.slice(1, -1)}
        </code>
      );
    }
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
      return <strong key={idx}>{part.slice(2, -2)}</strong>;
    }
    if (part.startsWith("@") && part.length > 1) {
      return (
        <span key={idx} className="agency-mention">
          {part}
        </span>
      );
    }
    return <span key={idx}>{part}</span>;
  });
}

function renderMarkdownMessage(text: string) {
  const lines = text.split("\n");
  const blocks: React.ReactNode[] = [];
  let bullets: string[] = [];

  const flushBullets = (keyPrefix: number) => {
    if (bullets.length === 0) return;
    blocks.push(
      <ul key={`ul-${keyPrefix}`} className="agency-md-list">
        {bullets.map((b, i) => (
          <li key={i}>{renderInlineTokens(b)}</li>
        ))}
      </ul>
    );
    bullets = [];
  };

  lines.forEach((rawLine, idx) => {
    const trimmed = rawLine.trim();
    if (trimmed.startsWith("- ") || trimmed.startsWith("* ")) {
      bullets.push(trimmed.slice(2));
    } else {
      flushBullets(idx);
      if (trimmed.length === 0) {
        blocks.push(<div key={`sp-${idx}`} className="agency-md-spacer" />);
      } else {
        blocks.push(
          <p key={`p-${idx}`} className="agency-md-p">
            {renderInlineTokens(rawLine)}
          </p>
        );
      }
    }
  });
  flushBullets(lines.length);

  return blocks;
}

interface AgencyChatPanelProps {
  studio: Studio | null;
  activeRoom: Room | null;
  agents: Agent[];
}

export function AgencyChatPanel({
  studio,
  activeRoom,
  agents,
}: AgencyChatPanelProps) {
  const isCentral = studio === null;
  const [scope, setScope] = useState<"room" | "studio">(
    activeRoom ? "room" : "studio"
  );
  const [messages, setMessages] = useState<AgencyMessage[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const [sending, setSending] = useState(false);
  const listRef = useRef<HTMLDivElement | null>(null);

  const effectiveStudioId = isCentral ? null : studio.id;
  const effectiveRoomId =
    !isCentral && scope === "room" && activeRoom ? activeRoom.id : null;

  const loadMessages = useCallback(async () => {
    setError(null);
    try {
      const list = await api.listRoomMessages(
        effectiveStudioId,
        effectiveRoomId,
        150
      );
      setMessages(list);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, [effectiveStudioId, effectiveRoomId]);

  useEffect(() => {
    setLoading(true);
    void loadMessages();
  }, [loadMessages]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    listen("arachne:messages", () => {
      if (active) void loadMessages();
    }).then((fn) => {
      if (active) unlisten = fn;
      else fn();
    });
    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [loadMessages]);

  useEffect(() => {
    const el = listRef.current;
    if (el) {
      el.scrollTop = el.scrollHeight;
    }
  }, [messages.length]);

  async function handleSend(e: React.FormEvent) {
    e.preventDefault();
    const clean = draft.trim();
    if (!clean) return;
    setSending(true);
    setError(null);
    try {
      const mentionMatch = clean.match(/@([a-zA-Z0-9_-]+)/);
      const targetAgent = mentionMatch
        ? agents.find(
            (a) =>
              a.id.toLowerCase() === mentionMatch[1].toLowerCase() ||
              a.name.toLowerCase() === mentionMatch[1].toLowerCase()
          )
        : null;
      await api.postHumanMessage(
        effectiveStudioId,
        clean,
        effectiveRoomId,
        targetAgent?.id ?? null
      );
      setDraft("");
      await loadMessages();
    } catch (err) {
      setError(String(err));
    } finally {
      setSending(false);
    }
  }

  function insertMention(handle: string) {
    setDraft((prev) =>
      prev.trim().length === 0 ? `@${handle} ` : `${prev.trimEnd()} @${handle} `
    );
  }

  const roomAgents = effectiveRoomId
    ? agents.filter((a) => a.roomId === effectiveRoomId)
    : agents;
  const quickMentionAgents = roomAgents.length > 0 ? roomAgents : agents;

  return (
    <section className="card agency-chat-card">
      <div className="section-header">
        <div>
          <h2 className="section-title">
            {isCentral
              ? "Central Message Board"
              : effectiveRoomId && activeRoom
                ? `Agency Chat · ${activeRoom.name}`
                : `Agency Chat · ${studio.name}`}
          </h2>
          <p className="feed-sub">
            Numbered chronological feed where Claude, Codex, and you coordinate ·{" "}
            <span className="mono-path">
              {isCentral
                ? "messages.jsonl"
                : effectiveRoomId
                  ? `rooms/${effectiveRoomId}/messages.jsonl`
                  : `studios/${studio.id}/messages.jsonl`}
            </span>
          </p>
        </div>

        {!isCentral && activeRoom && (
          <div className="segmented">
            <button
              type="button"
              className={`seg-btn ${scope === "room" ? "active" : ""}`}
              onClick={() => setScope("room")}
            >
              {activeRoom.name}
            </button>
            <button
              type="button"
              className={`seg-btn ${scope === "studio" ? "active" : ""}`}
              onClick={() => setScope("studio")}
            >
              Studio-wide
            </button>
          </div>
        )}
      </div>

      {error && <div className="error-banner">{error}</div>}

      <div ref={listRef} className="agency-message-list">
        {loading ? (
          <p className="feed-sub">Loading message board…</p>
        ) : messages.length === 0 ? (
          <div className="feed-empty">
            No messages posted yet. Post a direction below or let Claude &amp; Codex collaborate via{" "}
            <span className="mono-path">arachne_post_message</span>.
          </div>
        ) : (
          messages.map((msg, idx) => {
            const plat = formatPlatformLabel(msg.fromPlatform);
            const senderHandle = msg.fromAgentId || msg.fromName;
            const initials = msg.fromName
              .split(/[\s-_]+/)
              .filter(Boolean)
              .slice(0, 2)
              .map((p) => p[0]?.toUpperCase() ?? "")
              .join("");
            const recipients =
              msg.mentions && msg.mentions.length > 0
                ? msg.mentions
                : msg.toAgentId
                  ? [msg.toAgentId]
                  : [];
            const seqNum = msg.seq && msg.seq > 0 ? msg.seq : idx + 1;
            const clock = formatClockTime(msg.timestamp);

            return (
              <div
                key={msg.id}
                className={`agency-msg-row platform-${plat.tone}`}
              >
                <div className={`agency-msg-avatar platform-${plat.tone}`}>
                  {initials || "A"}
                </div>
                <div className="agency-msg-body">
                  <div className="agency-msg-head-split">
                    <div className="agency-msg-route">
                      <span className="agency-msg-name">@{senderHandle}</span>
                      {recipients.length > 0 && (
                        <>
                          <span className="agency-arrow">→</span>
                          {recipients.slice(0, 4).map((r) => (
                            <span key={r} className="agency-recipient-pill">
                              @{r.replace(/^@/, "")}
                            </span>
                          ))}
                        </>
                      )}
                      <span className={`platform-badge platform-${plat.tone}`}>
                        {plat.label}
                      </span>
                    </div>
                    <span className="agency-seq-meta num">
                      #{seqNum}
                      {clock ? ` · ${clock}` : ""}
                    </span>
                  </div>
                  <div className="agency-msg-text">
                    {renderMarkdownMessage(msg.text)}
                  </div>
                </div>
              </div>
            );
          })
        )}
      </div>

      <div className="agency-mention-bar">
        <span className="section-meta">Mention:</span>
        <button
          type="button"
          className="filter-chip"
          onClick={() => insertMention("all")}
        >
          @all
        </button>
        {quickMentionAgents.slice(0, 10).map((a) => {
          const plat = formatPlatformLabel(a.clientType);
          return (
            <button
              key={a.id}
              type="button"
              className="filter-chip"
              onClick={() => insertMention(a.id)}
              title={`Mention @${a.id} (${plat.label})`}
            >
              @{a.id}
              <span className={`platform-dot platform-${plat.tone}`} />
            </button>
          );
        })}
      </div>

      <form className="feed-composer" onSubmit={(e) => void handleSend(e)}>
        <input
          type="text"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          placeholder="Post to the board (supports @mentions, `code`, and - bullets)…"
          disabled={sending}
        />
        <button
          type="submit"
          className="btn btn-sm btn-primary"
          disabled={sending || !draft.trim()}
        >
          {sending ? "Posting…" : "Post"}
        </button>
      </form>
    </section>
  );
}

interface RoomAgencyPreviewProps {
  studioId: string;
  room: Room;
  onOpenAgencyChat: () => void;
}

export function RoomAgencyPreview({
  studioId,
  room,
  onOpenAgencyChat,
}: RoomAgencyPreviewProps) {
  const [messages, setMessages] = useState<AgencyMessage[]>([]);

  const load = useCallback(async () => {
    try {
      const list = await api.listRoomMessages(studioId, room.id, 3);
      setMessages(list);
    } catch {
      setMessages([]);
    }
  }, [studioId, room.id]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    listen("arachne:messages", () => {
      if (active) void load();
    }).then((fn) => {
      if (active) unlisten = fn;
      else fn();
    });
    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [load]);

  if (messages.length === 0) return null;

  return (
    <div className="room-agency-preview">
      <div className="section-header" style={{ marginBottom: 8 }}>
        <div className="feed-title-row">
          <h3 className="ceo-sub-title" style={{ margin: 0 }}>
            Agency Chat · {room.name}
          </h3>
          <span className="actor-tag num">{messages.length} recent</span>
        </div>
        <button
          type="button"
          className="btn btn-sm"
          onClick={onOpenAgencyChat}
        >
          Open Agency Chat
        </button>
      </div>

      <div className="agency-preview-list">
        {messages.map((m, idx) => {
          const plat = formatPlatformLabel(m.fromPlatform);
          return (
            <button
              key={m.id}
              type="button"
              className="agency-preview-item"
              onClick={onOpenAgencyChat}
            >
              <span className="mono-path num">#{m.seq || idx + 1}</span>
              <span className={`platform-badge platform-${plat.tone}`}>
                {plat.label}
              </span>
              <strong>@{m.fromAgentId || m.fromName}</strong>
              <span className="agency-preview-snippet">
                {m.text.length > 96 ? `${m.text.slice(0, 95)}…` : m.text}
              </span>
            </button>
          );
        })}
      </div>
    </div>
  );
}
