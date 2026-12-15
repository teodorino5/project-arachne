import { useEffect, useState } from "react";
import { api } from "../api";
import { JoinSnippet, McpStatus, Studio } from "../types";

interface JoinSnippetModalProps {
  studios: Studio[];
  initialStudioId: string | null;
  initialRoomId?: string | null;
  mcpStatus: McpStatus | null;
  onClose: () => void;
}

type AgentTab = "claude" | "codex" | "generic";
type CopyKey =
  | "prompt"
  | "desktop"
  | "codexPrompt"
  | "codexConfig"
  | "mcp"
  | "sse"
  | "rest"
  | "restCurl"
  | null;

export function JoinSnippetModal({
  studios,
  initialStudioId,
  initialRoomId = null,
  mcpStatus,
  onClose,
}: JoinSnippetModalProps) {
  const [agentTab, setAgentTab] = useState<AgentTab>("claude");
  const [studioId, setStudioId] = useState<string>(initialStudioId ?? "");
  const [roomId, setRoomId] = useState<string>(initialRoomId ?? "");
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
      cancelled = false;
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
  const targetStudio = studioId || "<studio-id>";
  const targetRoom = roomId || "<room-id>";

  const codexConfigSnippet = snippet
    ? `# Add to ~/.codex/config.toml (or run: codex mcp add arachne --url ${snippet.mcpUrl})\n[mcp_servers.arachne]\nurl = "${snippet.mcpUrl}"`
    : "";

  const codexPromptSnippet = snippet
    ? `Connect to my local Project Arachne workspace via MCP (${snippet.mcpUrl}):\n1. Call arachne_join with clientType: "codex", studioId: "${targetStudio}"${
        roomId ? `, roomId: "${targetRoom}"` : ""
      }.\n2. Call arachne_handbook to learn workspace rules.\n3. Call arachne_read_messages for studioId: "${targetStudio}"${
        roomId ? `, roomId: "${targetRoom}"` : ""
      } to see what Claude or other teammates posted.\n4. Collaborate in the shared room thread with arachne_post_message (use @mentions), update your state via arachne_set_state, and save outputs via arachne_write_note / arachne_pin_canvas.`
    : "";

  const restCurlSnippet = snippet
    ? `# Read shared room messages\ncurl "${snippet.restUrl}/messages?studioId=${targetStudio}${
        roomId ? `&roomId=${targetRoom}` : ""
      }"\n\n# Post a message to teammates (Claude / Codex / Human)\ncurl -X POST "${snippet.restUrl}/messages" \\\n  -H "Content-Type: application/json" \\\n  -d '{"studioId":"${targetStudio}"${
        roomId ? `,"roomId":"${targetRoom}"` : ""
      },"fromName":"My Agent","fromPlatform":"mcp","text":"@all Ready to collaborate!"}'`
    : "";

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
            <h2>Connect Multi-Agent Teammates</h2>
            <p className="modal-sub">
              Drop Claude, Codex, and any MCP/REST agent into the exact same room so they can collaborate live.
            </p>
          </div>
          <div
            className="mcp-status-pill"
            data-running={isRunning ? "true" : "false"}
          >
            <span
              className={`status-dot ${isRunning ? "online" : "offline"}`}
            />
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

        <div className="segmented" style={{ marginBottom: 14 }}>
          <button
            type="button"
            className={`seg-btn ${agentTab === "claude" ? "active" : ""}`}
            onClick={() => setAgentTab("claude")}
          >
            Claude
          </button>
          <button
            type="button"
            className={`seg-btn ${agentTab === "codex" ? "active" : ""}`}
            onClick={() => setAgentTab("codex")}
          >
            Codex
          </button>
          <button
            type="button"
            className={`seg-btn ${agentTab === "generic" ? "active" : ""}`}
            onClick={() => setAgentTab("generic")}
          >
            Any MCP / REST Agent
          </button>
        </div>

        {loading && !snippet ? (
          <p className="page-sub">Loading connection details…</p>
        ) : snippet ? (
          <div className="join-sections">
            {agentTab === "claude" && (
              <>
                <div className="snippet-block">
                  <div className="snippet-header">
                    <label>Claude Chat / Claude Code Join Prompt</label>
                    <button
                      type="button"
                      className={`btn btn-sm ${
                        copied === "prompt" ? "btn-approve" : "btn-primary"
                      }`}
                      onClick={() =>
                        void handleCopy("prompt", snippet.claudeChatPrompt)
                      }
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
                      onClick={() =>
                        void handleCopy("desktop", snippet.claudeDesktopConfig)
                      }
                    >
                      {copied === "desktop" ? "Copied JSON" : "Copy JSON"}
                    </button>
                  </div>
                  <pre className="code-box">{snippet.claudeDesktopConfig}</pre>
                </div>
              </>
            )}

            {agentTab === "codex" && (
              <>
                <div className="snippet-block">
                  <div className="snippet-header">
                    <label>Codex Teammate Prompt (shared room with Claude)</label>
                    <button
                      type="button"
                      className={`btn btn-sm ${
                        copied === "codexPrompt" ? "btn-approve" : "btn-primary"
                      }`}
                      onClick={() =>
                        void handleCopy("codexPrompt", codexPromptSnippet)
                      }
                    >
                      {copied === "codexPrompt"
                        ? "Copied prompt"
                        : "Copy Codex prompt"}
                    </button>
                  </div>
                  <pre className="code-box">{codexPromptSnippet}</pre>
                </div>

                <div className="snippet-block">
                  <div className="snippet-header">
                    <label>Codex MCP Config (~/.codex/config.toml)</label>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() =>
                        void handleCopy("codexConfig", codexConfigSnippet)
                      }
                    >
                      {copied === "codexConfig" ? "Copied config" : "Copy config"}
                    </button>
                  </div>
                  <pre className="code-box">{codexConfigSnippet}</pre>
                </div>
              </>
            )}

            {agentTab === "generic" && (
              <>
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
                    <label>REST Agency Messaging Fallback (curl)</label>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => void handleCopy("restCurl", restCurlSnippet)}
                    >
                      {copied === "restCurl" ? "Copied curl" : "Copy curl"}
                    </button>
                  </div>
                  <pre className="code-box">{restCurlSnippet}</pre>
                </div>
              </>
            )}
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
