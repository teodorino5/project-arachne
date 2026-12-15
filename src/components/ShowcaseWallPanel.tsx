import { useCallback, useEffect, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import { Room, ShowcaseItem, Studio } from "../types";
import {
  MediaLightbox,
  MediaThumb,
  isImagePath,
  primeMediaCache,
} from "./MediaThumb";

interface ShowcaseWallPanelProps {
  studio: Studio;
  activeRoom: Room | null;
}

export function ShowcaseWallPanel({
  studio,
  activeRoom,
}: ShowcaseWallPanelProps) {
  const [scope, setScope] = useState<"studio" | "room">("studio");
  const [items, setItems] = useState<ShowcaseItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [showForm, setShowForm] = useState(false);

  const [title, setTitle] = useState("");
  const [kind, setKind] = useState("artifact");
  const [summary, setSummary] = useState("");
  const [url, setUrl] = useState("");
  const [path, setPath] = useState("");
  const [saving, setSaving] = useState(false);
  const [lightbox, setLightbox] = useState<{ url: string; alt: string } | null>(
    null
  );

  const roomIdParam = scope === "room" && activeRoom ? activeRoom.id : null;

  async function handlePickShowcaseMedia() {
    const selected = await openDialog({
      multiple: false,
      title: "Select an image or GIF for Showcase",
      filters: [
        {
          name: "Images & GIFs",
          extensions: ["png", "jpg", "jpeg", "webp", "gif", "svg"],
        },
      ],
    });
    if (typeof selected !== "string" || !selected) return;
    setError(null);
    try {
      const imported = await api.importShowcaseMedia(
        studio.id,
        selected,
        roomIdParam
      );
      primeMediaCache(
        studio.id,
        imported.relativePath,
        imported.dataUrl,
        roomIdParam
      );
      setPath(imported.relativePath);
      setKind("image");
      if (!title.trim()) {
        setTitle(imported.fileName.replace(/\.[^.]+$/, ""));
      }
    } catch (err) {
      setError(String(err));
    }
  }

  const loadShowcase = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const idx = await api.getShowcase(studio.id, roomIdParam);
      setItems(idx.items);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, [studio.id, roomIdParam]);

  useEffect(() => {
    void loadShowcase();
  }, [loadShowcase]);

  async function handlePin(e: React.FormEvent) {
    e.preventDefault();
    if (!title.trim()) return;
    setSaving(true);
    setError(null);
    try {
      await api.pinShowcaseItem({
        studioId: studio.id,
        roomId: roomIdParam,
        title: title.trim(),
        kind,
        summary: summary.trim(),
        url: url.trim() || null,
        path: path.trim() || null,
      });
      setTitle("");
      setSummary("");
      setUrl("");
      setPath("");
      setShowForm(false);
      await loadShowcase();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleDelete(itemId: string) {
    setError(null);
    try {
      await api.deleteShowcaseItem(studio.id, itemId, roomIdParam);
      setItems((prev) => prev.filter((i) => i.id !== itemId));
    } catch (err) {
      setError(String(err));
    }
  }

  return (
    <section className="card">
      <div className="section-header">
        <div>
          <h2 className="section-title">Showcase Wall</h2>
          <p className="feed-sub">
            Finished deliverables & pinned outputs in{" "}
            <span className="mono-path">
              {roomIdParam
                ? `rooms/${roomIdParam}/showcase/showcase.json`
                : `studios/${studio.id}/showcase/showcase.json`}
            </span>
          </p>
        </div>

        <div className="row-actions">
          <div className="segmented">
            <button
              type="button"
              className={`seg-btn ${scope === "studio" ? "active" : ""}`}
              onClick={() => setScope("studio")}
            >
              Studio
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
          <button
            type="button"
            className="btn btn-sm btn-primary"
            onClick={() => setShowForm((s) => !s)}
          >
            {showForm ? "Cancel" : "+ Pin showcase"}
          </button>
        </div>
      </div>

      {error && <div className="error-banner">{error}</div>}

      {showForm && (
        <form className="inline-form-card" onSubmit={(e) => void handlePin(e)}>
          <div className="inline-form-row">
            <input
              type="text"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="Deliverable title"
              required
              disabled={saving}
            />
            <select
              value={kind}
              onChange={(e) => setKind(e.target.value)}
              disabled={saving}
            >
              <option value="artifact">Artifact</option>
              <option value="report">Report</option>
              <option value="image">Image</option>
              <option value="video">Video</option>
              <option value="link">Link</option>
              <option value="build">Build</option>
            </select>
          </div>
          <input
            type="text"
            value={summary}
            onChange={(e) => setSummary(e.target.value)}
            placeholder="Short summary of what shipped…"
            disabled={saving}
          />
          <div className="inline-form-row">
            <input
              type="text"
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              placeholder="Optional URL (https://...)"
              disabled={saving}
            />
            <input
              type="text"
              value={path}
              onChange={(e) => setPath(e.target.value)}
              placeholder="Optional relative path (e.g. showcase/media/shot.gif)"
              disabled={saving}
            />
            <button
              type="button"
              className="btn btn-sm"
              disabled={saving}
              onClick={() => void handlePickShowcaseMedia()}
            >
              Pick Image / GIF
            </button>
            <button
              type="submit"
              className="btn btn-sm btn-primary"
              disabled={saving || !title.trim()}
            >
              {saving ? "Pinning…" : "Pin"}
            </button>
          </div>
        </form>
      )}

      {loading ? (
        <p className="feed-sub">Loading showcase…</p>
      ) : items.length === 0 ? (
        <div className="feed-empty">
          Nothing pinned to the Showcase wall yet.
        </div>
      ) : (
        <div className="grid-2">
          {items.map((item) => {
            const mediaSrc =
              item.path && isImagePath(item.path)
                ? item.path
                : item.url && isImagePath(item.url)
                  ? item.url
                  : null;
            return (
              <div key={item.id} className="showcase-card">
                <div>
                  {mediaSrc && (
                    <MediaThumb
                      studioId={studio.id}
                      roomId={item.roomId ?? roomIdParam}
                      src={mediaSrc}
                      alt={item.title}
                      className="showcase-card-media"
                      onExpand={(resolvedUrl, alt) =>
                        setLightbox({ url: resolvedUrl, alt })
                      }
                    />
                  )}
                  <div className="card-title-row">
                    <span>{item.title}</span>
                    <span className="actor-tag">{item.kind}</span>
                  </div>
                  {item.summary && <p className="card-desc">{item.summary}</p>}
                  {item.path && (
                    <p className="mono-path" style={{ marginTop: 6 }}>
                      {item.path}
                    </p>
                  )}
                  {item.url && (
                    <a
                      href={item.url}
                      target="_blank"
                      rel="noreferrer"
                      className="canvas-card-link"
                    >
                      {item.url}
                    </a>
                  )}
                </div>
                <div className="card-foot">
                  <span className="actor-tag">{item.author || "human"}</span>
                  <button
                    type="button"
                    className="btn btn-sm btn-ghost"
                    onClick={() => void handleDelete(item.id)}
                  >
                    Remove
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {lightbox && (
        <MediaLightbox
          url={lightbox.url}
          alt={lightbox.alt}
          onClose={() => setLightbox(null)}
        />
      )}
    </section>
  );
}
