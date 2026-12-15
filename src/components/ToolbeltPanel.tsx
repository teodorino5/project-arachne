import { useState } from "react";
import { api } from "../api";
import { Studio } from "../types";

interface ToolbeltPanelProps {
  studio: Studio;
  onUpdated: () => Promise<void>;
}

export function ToolbeltPanel({ studio, onUpdated }: ToolbeltPanelProps) {
  const [newTool, setNewTool] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function saveList(next: string[]) {
    setSaving(true);
    setError(null);
    try {
      await api.updateStudioToolbelt(studio.id, next);
      await onUpdated();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleAdd(e: React.FormEvent) {
    e.preventDefault();
    const clean = newTool.trim();
    if (!clean) return;
    if (studio.toolbelt.includes(clean)) {
      setNewTool("");
      return;
    }
    await saveList([...studio.toolbelt, clean]);
    setNewTool("");
  }

  async function handleRemove(index: number) {
    const next = studio.toolbelt.filter((_, i) => i !== index);
    await saveList(next);
  }

  return (
    <section className="card">
      <div className="section-header">
        <div>
          <h2 className="section-title">Studio Toolbelt</h2>
          <p className="feed-sub">
            Tools, MCP servers, scripts, and references available to {studio.name} agents.
          </p>
        </div>
        <span className="section-meta num">
          {studio.toolbelt.length} {studio.toolbelt.length === 1 ? "tool" : "tools"}
        </span>
      </div>

      {error && <div className="error-banner">{error}</div>}

      <form
        className="feed-composer"
        style={{ marginTop: 0, marginBottom: 14, paddingTop: 0, borderTop: "none" }}
        onSubmit={(e) => void handleAdd(e)}
      >
        <input
          type="text"
          value={newTool}
          onChange={(e) => setNewTool(e.target.value)}
          placeholder="Add a tool, workflow, or MCP capability…"
          disabled={saving}
        />
        <button
          type="submit"
          className="btn btn-sm btn-primary"
          disabled={saving || !newTool.trim()}
        >
          Add tool
        </button>
      </form>

      {studio.toolbelt.length === 0 ? (
        <div className="feed-empty">
          No tools listed yet. Add the scripts, apps, or workflows agents use in this studio.
        </div>
      ) : (
        <ul className="toolbelt-list">
          {studio.toolbelt.map((tool, index) => (
            <li key={`${tool}-${index}`} className="toolbelt-item">
              <span className="toolbelt-name">{tool}</span>
              <button
                type="button"
                className="btn btn-sm btn-ghost"
                disabled={saving}
                onClick={() => void handleRemove(index)}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
