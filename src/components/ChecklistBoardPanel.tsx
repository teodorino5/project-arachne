import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import { ChecklistItem, Studio } from "../types";

interface ChecklistBoardPanelProps {
  studio: Studio;
}

const CHECKLIST_STATUSES = ["open", "in_progress", "done", "blocked"] as const;

export function ChecklistBoardPanel({ studio }: ChecklistBoardPanelProps) {
  const [items, setItems] = useState<ChecklistItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [newQuestion, setNewQuestion] = useState("");
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [busyId, setBusyId] = useState<string | null>(null);

  const loadChecklist = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const doc = await api.getChecklist(studio.id);
      setItems(doc.items);
      const nextDrafts: Record<string, string> = {};
      for (const item of doc.items) {
        nextDrafts[item.id] = item.answer;
      }
      setDrafts(nextDrafts);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, [studio.id]);

  useEffect(() => {
    void loadChecklist();
  }, [loadChecklist]);

  async function handleAddQuestion(e: React.FormEvent) {
    e.preventDefault();
    const q = newQuestion.trim();
    if (!q) return;
    setBusyId("__new__");
    setError(null);
    try {
      const doc = await api.addChecklistQuestion(studio.id, q);
      setItems(doc.items);
      setNewQuestion("");
    } catch (err) {
      setError(String(err));
    } finally {
      setBusyId(null);
    }
  }

  async function handleSaveItem(item: ChecklistItem, nextStatus?: string) {
    setBusyId(item.id);
    setError(null);
    try {
      const answer = drafts[item.id] ?? item.answer;
      const updated = await api.answerChecklistItem({
        studioId: studio.id,
        questionId: item.id,
        question: item.question,
        answer,
        status: nextStatus ?? item.status,
      });
      setItems((prev) => prev.map((it) => (it.id === item.id ? updated : it)));
    } catch (err) {
      setError(String(err));
    } finally {
      setBusyId(null);
    }
  }

  async function handleDelete(itemId: string) {
    setBusyId(itemId);
    setError(null);
    try {
      const doc = await api.deleteChecklistItem(studio.id, itemId);
      setItems(doc.items);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusyId(null);
    }
  }

  const doneCount = items.filter((i) => i.status === "done").length;

  return (
    <section className="card">
      <div className="section-header">
        <div>
          <h2 className="section-title">Checklist Board</h2>
          <p className="feed-sub">
            Key studio questions & milestones tracked in{" "}
            <span className="mono-path">studios/{studio.id}/checklist.json</span>
          </p>
        </div>
        <span className="section-meta num">
          {doneCount}/{items.length} done
        </span>
      </div>

      {error && <div className="error-banner">{error}</div>}

      <form
        className="feed-composer"
        style={{ marginTop: 0, marginBottom: 14, paddingTop: 0, borderTop: "none" }}
        onSubmit={(e) => void handleAddQuestion(e)}
      >
        <input
          type="text"
          value={newQuestion}
          onChange={(e) => setNewQuestion(e.target.value)}
          placeholder="Add a studio checklist question or milestone…"
          disabled={busyId === "__new__"}
        />
        <button
          type="submit"
          className="btn btn-sm btn-primary"
          disabled={busyId === "__new__" || !newQuestion.trim()}
        >
          Add question
        </button>
      </form>

      {loading ? (
        <p className="feed-sub">Loading checklist…</p>
      ) : items.length === 0 ? (
        <div className="feed-empty">
          No checklist items yet. Add a question above so humans and agents can track answers.
        </div>
      ) : (
        <div className="checklist-list">
          {items.map((item) => {
            const draft = drafts[item.id] ?? item.answer;
            const dirty = draft !== item.answer;
            return (
              <div key={item.id} className="checklist-row">
                <div className="checklist-row-head">
                  <span className="checklist-question">{item.question}</span>
                  <div className="row-actions">
                    <select
                      className={`checklist-status-select status-${item.status}`}
                      value={item.status}
                      disabled={busyId === item.id}
                      onChange={(e) => void handleSaveItem(item, e.target.value)}
                    >
                      {CHECKLIST_STATUSES.map((st) => (
                        <option key={st} value={st}>
                          {st.replace("_", " ")}
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      className="btn btn-sm btn-ghost"
                      disabled={busyId === item.id}
                      onClick={() => void handleDelete(item.id)}
                    >
                      Delete
                    </button>
                  </div>
                </div>

                <div className="checklist-answer-row">
                  <input
                    type="text"
                    value={draft}
                    onChange={(e) =>
                      setDrafts((prev) => ({
                        ...prev,
                        [item.id]: e.target.value,
                      }))
                    }
                    placeholder="Record answer or status update…"
                    disabled={busyId === item.id}
                  />
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={busyId === item.id || !dirty}
                    onClick={() => void handleSaveItem(item)}
                  >
                    Save
                  </button>
                </div>

                {item.updatedBy && (
                  <div className="checklist-meta">
                    <span className="actor-tag">Updated by {item.updatedBy}</span>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
