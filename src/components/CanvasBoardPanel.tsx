import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../api";
import { CanvasCard, Room } from "../types";

interface CanvasBoardPanelProps {
  studioId: string;
  room: Room | null;
}

const CARD_COLOURS = [
  "#ffffff",
  "#fef9c3",
  "#e6f4ec",
  "#eff6ff",
  "#fce7f3",
  "#f3f4f6",
];

export function CanvasBoardPanel({ studioId, room }: CanvasBoardPanelProps) {
  const [cards, setCards] = useState<CanvasCard[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [title, setTitle] = useState("");
  const [text, setText] = useState("");
  const [link, setLink] = useState("");
  const [colour, setColour] = useState("#ffffff");
  const [pinning, setPinning] = useState(false);

  const boardRef = useRef<HTMLDivElement | null>(null);
  const dragRef = useRef<{
    cardId: string;
    startX: number;
    startY: number;
    origX: number;
    origY: number;
  } | null>(null);

  const loadCanvas = useCallback(async () => {
    if (!room) {
      setCards([]);
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const board = await api.getCanvas(studioId, room.id);
      setCards(board.cards);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, [studioId, room]);

  useEffect(() => {
    void loadCanvas();
  }, [loadCanvas]);

  async function handlePin(e: React.FormEvent) {
    e.preventDefault();
    if (!room || (!title.trim() && !text.trim() && !link.trim())) return;
    setPinning(true);
    setError(null);
    try {
      const offset = (cards.length % 5) * 32;
      const created = await api.pinCanvasCard({
        studioId,
        roomId: room.id,
        cardType: link.trim() ? "link" : "note",
        title: title.trim() || "Note",
        text: text.trim() || null,
        link: link.trim() || null,
        x: 24 + offset,
        y: 24 + offset,
        colour,
      });
      setCards((prev) => [...prev, created]);
      setTitle("");
      setText("");
      setLink("");
    } catch (err) {
      setError(String(err));
    } finally {
      setPinning(false);
    }
  }

  async function handleDelete(cardId: string) {
    if (!room) return;
    setError(null);
    try {
      await api.deleteCanvasCard(studioId, room.id, cardId);
      setCards((prev) => prev.filter((c) => c.id !== cardId));
    } catch (err) {
      setError(String(err));
    }
  }

  function handlePointerDown(e: React.PointerEvent, card: CanvasCard) {
    if ((e.target as HTMLElement).closest("button, a")) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    dragRef.current = {
      cardId: card.id,
      startX: e.clientX,
      startY: e.clientY,
      origX: card.x,
      origY: card.y,
    };
  }

  function handlePointerMove(e: React.PointerEvent) {
    const drag = dragRef.current;
    if (!drag) return;
    const dx = e.clientX - drag.startX;
    const dy = e.clientY - drag.startY;
    const nextX = Math.max(8, Math.round(drag.origX + dx));
    const nextY = Math.max(8, Math.round(drag.origY + dy));
    setCards((prev) =>
      prev.map((c) => (c.id === drag.cardId ? { ...c, x: nextX, y: nextY } : c))
    );
  }

  async function handlePointerUp(e: React.PointerEvent) {
    const drag = dragRef.current;
    if (!drag || !room) return;
    dragRef.current = null;
    try {
      (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
    } catch {
      // ignore if already released
    }
    const moved = cards.find((c) => c.id === drag.cardId);
    if (!moved) return;
    if (moved.x === drag.origX && moved.y === drag.origY) return;
    try {
      await api.upsertCanvasCard(studioId, room.id, moved);
    } catch (err) {
      setError(String(err));
    }
  }

  if (!room) {
    return (
      <section className="card">
        <div className="feed-empty">
          Create a room in this studio to use its draggable Canvas board.
        </div>
      </section>
    );
  }

  return (
    <section className="card">
      <div className="section-header">
        <div>
          <h2 className="section-title">Canvas Board · {room.name}</h2>
          <p className="feed-sub">
            Drag cards to arrange. Persisted to{" "}
            <span className="mono-path">rooms/{room.id}/canvas.json</span>.
          </p>
        </div>
        <span className="section-meta num">
          {cards.length} {cards.length === 1 ? "card" : "cards"}
        </span>
      </div>

      {error && <div className="error-banner">{error}</div>}

      <form className="canvas-pin-bar" onSubmit={(e) => void handlePin(e)}>
        <input
          type="text"
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          placeholder="Card title"
          disabled={pinning}
        />
        <input
          type="text"
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="Card text or idea…"
          disabled={pinning}
        />
        <input
          type="text"
          value={link}
          onChange={(e) => setLink(e.target.value)}
          placeholder="Optional URL"
          disabled={pinning}
        />
        <div className="swatch-row">
          {CARD_COLOURS.map((hex) => (
            <button
              key={hex}
              type="button"
              className={`swatch-btn ${colour === hex ? "selected" : ""}`}
              style={{ backgroundColor: hex }}
              onClick={() => setColour(hex)}
              title={hex}
            />
          ))}
        </div>
        <button
          type="submit"
          className="btn btn-sm btn-primary"
          disabled={pinning || (!title.trim() && !text.trim() && !link.trim())}
        >
          Pin card
        </button>
      </form>

      <div ref={boardRef} className="canvas-board-surface">
        {loading ? (
          <p className="feed-sub" style={{ padding: 16 }}>
            Loading canvas…
          </p>
        ) : cards.length === 0 ? (
          <div className="canvas-board-empty">
            No cards pinned yet. Pin a card above or let an agent call{" "}
            <span className="mono-path">pin_canvas</span>.
          </div>
        ) : (
          cards.map((card) => (
            <div
              key={card.id}
              className="canvas-card-item"
              style={{
                left: card.x,
                top: card.y,
                width: Math.max(180, card.width || 220),
                backgroundColor: card.colour || "#ffffff",
              }}
              onPointerDown={(e) => handlePointerDown(e, card)}
              onPointerMove={handlePointerMove}
              onPointerUp={(e) => void handlePointerUp(e)}
            >
              <div className="canvas-card-head">
                <span className="canvas-card-title">
                  {card.title || card.type}
                </span>
                <button
                  type="button"
                  className="btn-icon-close"
                  onClick={() => void handleDelete(card.id)}
                  title="Remove card"
                >
                  ×
                </button>
              </div>
              {card.text && <p className="canvas-card-text">{card.text}</p>}
              {card.link && (
                <a
                  href={card.link}
                  target="_blank"
                  rel="noreferrer"
                  className="canvas-card-link"
                >
                  {card.link}
                </a>
              )}
              <div className="canvas-card-foot">
                <span className="actor-tag">{card.author || "human"}</span>
                <span className="mono-path">{card.type}</span>
              </div>
            </div>
          ))
        )}
      </div>
    </section>
  );
}
