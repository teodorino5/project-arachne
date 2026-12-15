import { FormEvent, useState } from "react";
import { ActivityFeed, Studio } from "../types";

interface ActivityFeedPanelProps {
  feed: ActivityFeed | null;
  studios: Studio[];
  sinceOnly: boolean;
  onToggleSinceOnly: (sinceOnly: boolean) => void;
  onMarkCaughtUp: () => Promise<void>;
  onLogNote: (summary: string, studioId: string | null) => Promise<void>;
  onSelectStudio: (studioId: string) => void;
}

function relativeTime(iso: string): string {
  const diffMs = Date.now() - new Date(iso).getTime();
  if (Number.isNaN(diffMs) || diffMs < 0) return "just now";
  const sec = Math.floor(diffMs / 1000);
  if (sec < 45) return "just now";
  const min = Math.floor(sec / 60);
  if (min < 60) return `${min}m ago`;
  const hr = Math.floor(min / 60);
  if (hr < 24) return `${hr}h ago`;
  const days = Math.floor(hr / 24);
  return `${days}d ago`;
}

function isAfterTimestamp(evtTs: string, sinceTs: string): boolean {
  const evtMs = Date.parse(evtTs);
  const sinceMs = Date.parse(sinceTs);
  if (!Number.isNaN(evtMs) && !Number.isNaN(sinceMs)) {
    return evtMs > sinceMs;
  }
  return evtTs > sinceTs;
}

export function ActivityFeedPanel({
  feed,
  studios,
  sinceOnly,
  onToggleSinceOnly,
  onMarkCaughtUp,
  onLogNote,
  onSelectStudio,
}: ActivityFeedPanelProps) {
  const [filterStudioId, setFilterStudioId] = useState<string | null>(null);
  const [noteText, setNoteText] = useState("");
  const [submitting, setSubmitting] = useState(false);

  const studioMap = new Map(studios.map((s) => [s.id, s]));
  const events = (feed?.events ?? []).filter((e) =>
    filterStudioId ? e.studioId === filterStudioId : true
  );
  const sinceCount = feed?.sinceCount ?? 0;

  async function handleAddNote(e: FormEvent) {
    e.preventDefault();
    if (!noteText.trim()) return;
    setSubmitting(true);
    try {
      await onLogNote(noteText.trim(), filterStudioId);
      setNoteText("");
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <section className="card">
      <div className="feed-header">
        <div>
          <div className="feed-title-row">
            <h2 className="section-title">Since you were gone</h2>
            {sinceCount > 0 && (
              <span className="feed-badge num">{sinceCount} new</span>
            )}
          </div>
          <p className="feed-sub">
            {feed?.sinceTimestamp
              ? `Changes since ${relativeTime(feed.sinceTimestamp)}`
              : "First session — all recent workspace events appear here."}
          </p>
        </div>

        <div className="feed-controls">
          <div className="segmented" role="tablist" aria-label="Feed scope">
            <button
              type="button"
              role="tab"
              aria-selected={sinceOnly}
              className={`seg-btn ${sinceOnly ? "active" : ""}`}
              onClick={() => onToggleSinceOnly(true)}
            >
              Since last visit
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={!sinceOnly}
              className={`seg-btn ${!sinceOnly ? "active" : ""}`}
              onClick={() => onToggleSinceOnly(false)}
            >
              All activity
            </button>
          </div>

          {sinceCount > 0 && (
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => void onMarkCaughtUp()}
            >
              Mark caught up
            </button>
          )}
        </div>
      </div>

      {studios.length > 0 && (
        <div className="feed-filters">
          <button
            type="button"
            className={`filter-chip ${filterStudioId === null ? "active" : ""}`}
            onClick={() => setFilterStudioId(null)}
          >
            All studios
          </button>
          {studios.map((s) => (
            <button
              key={s.id}
              type="button"
              className={`filter-chip ${filterStudioId === s.id ? "active" : ""}`}
              onClick={() => setFilterStudioId(s.id)}
            >
              <span
                className="studio-dot"
                style={{ backgroundColor: s.colour }}
              />
              <span>{s.name}</span>
            </button>
          ))}
        </div>
      )}

      {events.length === 0 ? (
        <div className="feed-empty">
          {sinceOnly
            ? "All quiet since your last visit."
            : "No activity recorded yet. Create a studio or room, or log a note below."}
        </div>
      ) : (
        <ul className="feed-list">
          {events.map((evt) => {
            const studio = evt.studioId ? studioMap.get(evt.studioId) : null;
            const isUnread =
              !feed?.sinceTimestamp ||
              isAfterTimestamp(evt.timestamp, feed.sinceTimestamp);
            return (
              <li
                key={evt.id}
                className={`feed-row ${isUnread ? "unread" : ""}`}
              >
                <span
                  className="studio-dot"
                  style={{
                    backgroundColor: studio?.colour ?? "#787872",
                  }}
                />
                <div className="feed-body">
                  <div className="feed-line">
                    <span className="feed-summary">{evt.summary}</span>
                    {studio && (
                      <button
                        type="button"
                        className="feed-studio-link"
                        onClick={() => onSelectStudio(studio.id)}
                      >
                        {studio.name}
                      </button>
                    )}
                  </div>
                  {evt.detail && <p className="feed-detail">{evt.detail}</p>}
                </div>
                <div className="feed-meta">
                  <span className="actor-tag">{evt.actor.name}</span>
                  <span
                    className="feed-time num"
                    title={new Date(evt.timestamp).toLocaleString()}
                  >
                    {relativeTime(evt.timestamp)}
                  </span>
                </div>
              </li>
            );
          })}
        </ul>
      )}

      <form className="feed-composer" onSubmit={(e) => void handleAddNote(e)}>
        <input
          type="text"
          value={noteText}
          onChange={(e) => setNoteText(e.target.value)}
          placeholder="Log a quick note to activity.log.jsonl…"
          disabled={submitting}
        />
        <button
          type="submit"
          className="btn btn-sm"
          disabled={submitting || !noteText.trim()}
        >
          Log
        </button>
      </form>
    </section>
  );
}
