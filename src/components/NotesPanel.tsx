import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import { NoteDocument, NoteSummary, Room, Studio } from "../types";

interface NotesPanelProps {
  studio: Studio;
  activeRoom: Room | null;
}

function renderSimpleMarkdown(md: string) {
  const lines = md.split("\n");
  return lines.map((line, i) => {
    if (line.startsWith("### ")) {
      return <h4 key={i} className="md-h3">{line.slice(4)}</h4>;
    }
    if (line.startsWith("## ")) {
      return <h3 key={i} className="md-h2">{line.slice(3)}</h3>;
    }
    if (line.startsWith("# ")) {
      return <h2 key={i} className="md-h1">{line.slice(2)}</h2>;
    }
    if (line.startsWith("- ") || line.startsWith("* ")) {
      return <li key={i} className="md-li">{line.slice(2)}</li>;
    }
    if (line.trim() === "") {
      return <div key={i} className="md-spacer" />;
    }
    return <p key={i} className="md-p">{line}</p>;
  });
}

export function NotesPanel({ studio, activeRoom }: NotesPanelProps) {
  const [scope, setScope] = useState<"all" | "brain" | "room">("all");
  const [notes, setNotes] = useState<NoteSummary[]>([]);
  const [selected, setSelected] = useState<NoteSummary | null>(null);
  const [doc, setDoc] = useState<NoteDocument | null>(null);
  const [draft, setDraft] = useState("");
  const [preview, setPreview] = useState(false);
  const [newName, setNewName] = useState("");
  const [newScope, setNewScope] = useState<"brain" | "room">(
    activeRoom ? "room" : "brain"
  );
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [savedToast, setSavedToast] = useState(false);

  const loadNotes = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const effectiveScope = scope === "room" && !activeRoom ? "all" : scope;
      const list = await api.listNotes(
        studio.id,
        effectiveScope === "room" ? activeRoom?.id ?? null : null,
        effectiveScope
      );
      setNotes(list);
      if (list.length > 0 && !selected) {
        setSelected(list[0]);
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, [studio.id, activeRoom, scope, selected]);

  useEffect(() => {
    setSelected(null);
    setDoc(null);
    setDraft("");
  }, [studio.id]);

  useEffect(() => {
    void loadNotes();
  }, [loadNotes]);

  useEffect(() => {
    if (!selected) {
      setDoc(null);
      setDraft("");
      return;
    }
    let active = true;
    api
      .readNote(
        studio.id,
        selected.filename,
        selected.roomId,
        selected.scope === "room" ? "room" : "brain"
      )
      .then((loaded) => {
        if (active) {
          setDoc(loaded);
          setDraft(loaded.content);
        }
      })
      .catch((err) => {
        if (active) setError(String(err));
      });
    return () => {
      active = false;
    };
  }, [studio.id, selected]);

  async function handleSave() {
    if (!selected) return;
    setSaving(true);
    setError(null);
    try {
      const updated = await api.writeNote(
        studio.id,
        selected.filename,
        draft,
        selected.roomId,
        selected.scope === "room" ? "room" : "brain"
      );
      setDoc(updated);
      setSavedToast(true);
      window.setTimeout(() => setSavedToast(false), 1800);
      await loadNotes();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleCreate(e: React.FormEvent) {
    e.preventDefault();
    const raw = newName.trim();
    if (!raw) return;
    const filename = raw.endsWith(".md") ? raw : `${raw}.md`;
    const targetScope = newScope === "room" && activeRoom ? "room" : "brain";
    const targetRoomId = targetScope === "room" ? activeRoom?.id ?? null : null;
    setSaving(true);
    setError(null);
    try {
      const created = await api.writeNote(
        studio.id,
        filename,
        `# ${filename.replace(/\.md$/, "")}\n\n`,
        targetRoomId,
        targetScope
      );
      setNewName("");
      const summary: NoteSummary = {
        filename: created.filename,
        scope: created.scope,
        studioId: created.studioId,
        roomId: created.roomId,
        bytes: created.bytes,
        updatedAt: created.updatedAt,
      };
      setSelected(summary);
      setDoc(created);
      setDraft(created.content);
      setPreview(false);
      await loadNotes();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleDelete() {
    if (!selected) return;
    setSaving(true);
    setError(null);
    try {
      await api.deleteNote(
        studio.id,
        selected.filename,
        selected.roomId,
        selected.scope === "room" ? "room" : "brain"
      );
      setSelected(null);
      setDoc(null);
      setDraft("");
      await loadNotes();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  }

  const isDirty = doc !== null && draft !== doc.content;

  return (
    <section className="card">
      <div className="section-header">
        <div>
          <h2 className="section-title">Markdown Notes</h2>
          <p className="feed-sub">
            Plain <span className="mono-path">.md</span> files stored in{" "}
            <span className="mono-path">studios/{studio.id}/brain/</span> and room{" "}
            <span className="mono-path">notes/</span> folders.
          </p>
        </div>

        <div className="segmented" role="tablist" aria-label="Note scope">
          <button
            type="button"
            className={`seg-btn ${scope === "all" ? "active" : ""}`}
            onClick={() => setScope("all")}
          >
            All
          </button>
          <button
            type="button"
            className={`seg-btn ${scope === "brain" ? "active" : ""}`}
            onClick={() => setScope("brain")}
          >
            Studio Brain
          </button>
          {activeRoom && (
            <button
              type="button"
              className={`seg-btn ${scope === "room" ? "active" : ""}`}
              onClick={() => setScope("room")}
            >
              {activeRoom.name}
            </button>
          )}
        </div>
      </div>

      {error && <div className="error-banner">{error}</div>}

      <div className="notes-split">
        <aside className="notes-sidebar">
          <form className="notes-new-form" onSubmit={(e) => void handleCreate(e)}>
            <input
              type="text"
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              placeholder="new-note.md"
              disabled={saving}
            />
            {activeRoom && (
              <select
                value={newScope}
                onChange={(e) => setNewScope(e.target.value as "brain" | "room")}
                disabled={saving}
                aria-label="New note location"
              >
                <option value="room">Room</option>
                <option value="brain">Brain</option>
              </select>
            )}
            <button
              type="submit"
              className="btn btn-sm btn-primary"
              disabled={saving || !newName.trim()}
            >
              Add
            </button>
          </form>

          {loading ? (
            <p className="feed-sub">Loading notes…</p>
          ) : notes.length === 0 ? (
            <div className="feed-empty">No markdown notes yet.</div>
          ) : (
            <ul className="notes-list">
              {notes.map((n) => {
                const key = `${n.scope}:${n.roomId ?? ""}:${n.filename}`;
                const isSel =
                  selected?.filename === n.filename &&
                  selected?.scope === n.scope &&
                  selected?.roomId === n.roomId;
                return (
                  <li key={key}>
                    <button
                      type="button"
                      className={`note-list-item ${isSel ? "active" : ""}`}
                      onClick={() => setSelected(n)}
                    >
                      <span className="note-filename">{n.filename}</span>
                      <span className="note-meta">
                        <span className="actor-tag">
                          {n.scope === "brain" ? "brain" : n.roomId ?? "room"}
                        </span>
                        <span className="mono-path num">{n.bytes}B</span>
                      </span>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </aside>

        <div className="notes-editor-pane">
          {selected && doc ? (
            <>
              <div className="notes-editor-bar">
                <div className="notes-editor-title">
                  <span className="mono-path">
                    {doc.scope === "brain"
                      ? `brain/${doc.filename}`
                      : `rooms/${doc.roomId}/notes/${doc.filename}`}
                  </span>
                  {isDirty && <span className="feed-badge">Unsaved</span>}
                  {savedToast && <span className="feed-badge">Saved</span>}
                </div>
                <div className="row-actions">
                  <button
                    type="button"
                    className="btn btn-sm btn-ghost"
                    onClick={() => setPreview((p) => !p)}
                  >
                    {preview ? "Edit" : "Preview"}
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm btn-primary"
                    disabled={saving || !isDirty}
                    onClick={() => void handleSave()}
                  >
                    {saving ? "Saving…" : "Save"}
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm btn-ghost"
                    disabled={saving}
                    onClick={() => void handleDelete()}
                  >
                    Delete
                  </button>
                </div>
              </div>

              {preview ? (
                <div className="md-preview">{renderSimpleMarkdown(draft)}</div>
              ) : (
                <textarea
                  className="md-textarea"
                  value={draft}
                  onChange={(e) => setDraft(e.target.value)}
                  rows={16}
                  spellCheck={false}
                />
              )}
            </>
          ) : (
            <div className="feed-empty">
              Select a note on the left or create a new markdown file.
            </div>
          )}
        </div>
      </div>
    </section>
  );
}
