import { useEffect, useState } from "react";
import { api } from "../api";
import { JoinSnippet, McpStatus, Studio } from "../types";

interface JoinSnippetModalProps {
  studios: Studio[];
  initialStudioId: string | null;
  mcpStatus: McpStatus | null;
  onClose: () => void;
}

type CopyKey = "prompt" | "desktop" | "mcp" | "sse" | "rest" | "stdio" | null;

export function JoinSnippetModal({
  studios,
  initialStudioId,
  mcpStatus,
  onClose,
}: JoinSnippetModalProps) {
  const [studioId, setStudioId] = useState<string>(initialStudioId ?? "");
  const [roomId, setRoomId] = useState<string>("");
  const [snippet, setSnippet] = useState<JoinSnippet | null>(null);
  const [status, setStatus] = useState<McpStatus | null>(mcpStatus);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState<CopyKey>(null);

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const selectedStudio = studios.find((s) => s.id === studioId) ?? null;
  const availableRooms = selectedStudio?.rooms ?? [];

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    Promise.all([
      api.getMcpStatus(),
      api.getJoinSnippet(studioId || null, roomId || null),
    ])
      .then(([nextStatus, nextSnippet]) => {
        if (cancelled) return;
        setStatus(nextStatus);
        setSnippet(nextSnippet);
      })
      .catch((err) => {
        if (!cancelled) setError(String(err));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [studioId, roomId]);

  async function handleCopy(key: Exclude<CopyKey, null>, text: string) {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(key);
      window.setTimeout(() => {
        setCopied((curr) => (curr === key ? null : curr));
      }, 1800);
    } catch (err) {
      setError(`Copy failed: ${String(err)}`);
    }
  }

  const isRunning = status?.running ?? false;

  return (
    <div
      className="modal-backdrop"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-label="Connect Agent"
    >
      <div className="modal modal-wide" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header-row">
          <div>
            <h2>Connect an Agent</h2>
            <p className="modal-sub">
              Point Claude Chat, Claude Desktop, or any MCP client to your local Arachne server.
            </p>
          </div>
          <div className="mcp-status-pill" data-running={isRunning ? "true" : "false"}>
            <span className={`status-dot ${isRunning ? "online" : "offline"}`} />
            <span className="num">
              {isRunning && status
                ? `Running on 127.0.0.1:${status.port}`
                : status && !status.enabled
                  ? "Disabled"
                  : "Offline"}
            </span>
          </div>
        </div>

        {error && (
          <div className="error-banner" style={{ marginBottom: 14 }}>
            {error}
          </div>
        )}

        <div className="join-context-row">
          <div className="field">
            <label htmlFor="join-studio">Target Studio</label>
            <select
              id="join-studio"
              value={studioId}
              onChange={(e) => {
                setStudioId(e.target.value);
                setRoomId("");
              }}
            >
              <option value="">Workspace-wide (agent chooses)</option>
              {studios.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.name}
                </option>
              ))}
            </select>
          </div>

          <div className="field">
            <label htmlFor="join-room">Target Room</label>
            <select
              id="join-room"
              value={roomId}
              disabled={!selectedStudio || availableRooms.length === 0}
              onChange={(e) => setRoomId(e.target.value)}
            >
              <option value="">
                {!selectedStudio
                  ? "Select a studio first"
                  : availableRooms.length === 0
                    ? "No rooms in studio"
                    : "Any room in studio"}
              </option>
              {availableRooms.map((r) => (
                <option key={r.id} value={r.id}>
                  {r.name}
                </option>
              ))}
            </select>
          </div>
        </div>

        {loading && !snippet ? (
          <p className="page-sub">Loading connection details…</p>
        ) : snippet ? (
          <div className="join-sections">
            <div className="join-endpoints">
              <div className="endpoint-row">
                <span className="endpoint-label">POST /mcp</span>
                <code className="endpoint-url">{snippet.mcpUrl}</code>
                <button
                  type="button"
                  className="btn btn-sm btn-ghost"
                  onClick={() => void handleCopy("mcp", snippet.mcpUrl)}
                >
                  {copied === "mcp" ? "Copied" : "Copy"}
                </button>
              </div>
              <div className="endpoint-row">
                <span className="endpoint-label">GET /sse</span>
                <code className="endpoint-url">{snippet.sseUrl}</code>
                <button
                  type="button"
                  className="btn btn-sm btn-ghost"
                  onClick={() => void handleCopy("sse", snippet.sseUrl)}
                >
                  {copied === "sse" ? "Copied" : "Copy"}
                </button>
              </div>
              <div className="endpoint-row">
                <span className="endpoint-label">REST /api/v1</span>
                <code className="endpoint-url">{snippet.restUrl}</code>
                <button
                  type="button"
                  className="btn btn-sm btn-ghost"
                  onClick={() => void handleCopy("rest", snippet.restUrl)}
                >
                  {copied === "rest" ? "Copied" : "Copy"}
                </button>
              </div>
            </div>

            <div className="snippet-block">
              <div className="snippet-header">
                <label>Claude Chat Join Prompt</label>
                <button
                  type="button"
                  className={`btn btn-sm ${copied === "prompt" ? "btn-approve" : "btn-primary"}`}
                  onClick={() => void handleCopy("prompt", snippet.claudeChatPrompt)}
                >
                  {copied === "prompt" ? "Copied prompt" : "Copy prompt"}
                </button>
              </div>
              <pre className="code-box">{snippet.claudeChatPrompt}</pre>
            </div>

            <div className="snippet-block">
              <div className="snippet-header">
                <label>Claude Desktop mcpServers Config (stdio)</label>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => void handleCopy("desktop", snippet.claudeDesktopConfig)}
                >
                  {copied === "desktop" ? "Copied JSON" : "Copy JSON"}
                </button>
              </div>
              <pre className="code-box">{snippet.claudeDesktopConfig}</pre>
            </div>
          </div>
        ) : null}

        <div className="modal-actions">
          <button type="button" className="btn" onClick={onClose}>
            Done
          </button>
        </div>
      </div>
    </div>
  );
}
