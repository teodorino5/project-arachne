import { useEffect, useState } from "react";
import { api } from "../api";
import { CanvasCard, Room } from "../types";

interface RoomCanvasPreviewProps {
  studioId: string;
  room: Room;
  onOpenCanvasBoard: () => void;
}

export function RoomCanvasPreview({
  studioId,
  room,
  onOpenCanvasBoard,
}: RoomCanvasPreviewProps) {
  const [cards, setCards] = useState<CanvasCard[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let active = true;
    setLoading(true);
    api
      .getCanvas(studioId, room.id)
      .then((board) => {
        if (active) {
          setCards(board.cards);
          setLoading(false);
        }
      })
      .catch(() => {
        if (active) {
          setCards([]);
          setLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [studioId, room.id]);

  if (loading || cards.length === 0) {
    return null;
  }

  return (
    <div className="room-canvas-preview">
      <div className="section-header" style={{ marginBottom: 8 }}>
        <div className="feed-title-row">
          <h3 className="ceo-sub-title" style={{ margin: 0 }}>
            Canvas Preview · {room.name}
          </h3>
          <span className="actor-tag num">
            {cards.length} {cards.length === 1 ? "card" : "cards"}
          </span>
        </div>
        <button
          type="button"
          className="btn btn-sm"
          onClick={onOpenCanvasBoard}
        >
          Open Canvas board
        </button>
      </div>

      <div className="canvas-preview-grid">
        {cards.slice(0, 4).map((card) => (
          <button
            key={card.id}
            type="button"
            className="canvas-preview-card"
            onClick={onOpenCanvasBoard}
          >
            <div className="canvas-preview-head">
              <span
                className="studio-dot"
                style={{
                  backgroundColor:
                    card.colour && card.colour !== "#ffffff"
                      ? card.colour
                      : "#2dd4bf",
                }}
              />
              <span className="canvas-preview-title">
                {card.title || card.type}
              </span>
              <span className="actor-tag">{card.type}</span>
            </div>
            {card.text && (
              <p className="canvas-preview-text">
                {card.text.length > 100
                  ? `${card.text.slice(0, 99)}…`
                  : card.text}
              </p>
            )}
          </button>
        ))}
      </div>
    </div>
  );
}
