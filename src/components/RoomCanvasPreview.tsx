import { useEffect, useMemo, useState } from "react";
import { api } from "../api";
import { CanvasCard, CanvasEdge, Room } from "../types";
import { cardRect, computeBezierEdge } from "../canvas/canvasGeometry";
import { isGifSource, resolveMediaUrl } from "./MediaThumb";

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
  const [edges, setEdges] = useState<CanvasEdge[]>([]);
  const [thumbMap, setThumbMap] = useState<Record<string, string>>({});
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let active = true;
    setLoading(true);
    api
      .getCanvas(studioId, room.id)
      .then(async (board) => {
        if (!active) return;
        const loadedCards = board.cards ?? [];
        setCards(loadedCards);
        setEdges(board.edges ?? []);
        setLoading(false);

        const nextThumbs: Record<string, string> = {};
        await Promise.all(
          loadedCards
            .filter((c) => Boolean(c.image))
            .map(async (c) => {
              try {
                const url = await resolveMediaUrl(studioId, c.image!, room.id);
                nextThumbs[c.id] = url;
              } catch {
                // ignore broken image
              }
            })
        );
        if (active) setThumbMap(nextThumbs);
      })
      .catch(() => {
        if (active) {
          setCards([]);
          setEdges([]);
          setThumbMap({});
          setLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [studioId, room.id]);

  const cardMap = useMemo(() => {
    const m = new Map<string, CanvasCard>();
    for (const c of cards) m.set(c.id, c);
    return m;
  }, [cards]);

  const viewBox = useMemo(() => {
    if (cards.length === 0) return "0 0 800 260";
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const c of cards) {
      const r = cardRect(c);
      minX = Math.min(minX, r.x);
      minY = Math.min(minY, r.y);
      maxX = Math.max(maxX, r.x + r.w);
      maxY = Math.max(maxY, r.y + r.h);
    }
    const pad = 28;
    const w = Math.max(420, maxX - minX + pad * 2);
    const h = Math.max(180, maxY - minY + pad * 2);
    return `${Math.round(minX - pad)} ${Math.round(minY - pad)} ${Math.round(
      w
    )} ${Math.round(h)}`;
  }, [cards]);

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
            {edges.length > 0
              ? ` · ${edges.length} ${edges.length === 1 ? "link" : "links"}`
              : ""}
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

      <button
        type="button"
        className="canvas-minimap-btn"
        onClick={onOpenCanvasBoard}
        title="Click to open interactive Canvas board"
      >
        <svg
          className="canvas-minimap-svg"
          viewBox={viewBox}
          preserveAspectRatio="xMidYMid meet"
        >
          <defs>
            <marker
              id="minimap-arrow"
              viewBox="0 0 10 10"
              refX="8.5"
              refY="5"
              markerWidth="6"
              markerHeight="6"
              orient="auto-start-reverse"
            >
              <path d="M 0 1.2 L 9 5 L 0 8.8 z" fill="currentColor" />
            </marker>
          </defs>

          {edges.map((edge) => {
            const from = cardMap.get(edge.fromCard);
            const to = cardMap.get(edge.toCard);
            if (!from || !to) return null;
            const geom = computeBezierEdge(
              from,
              edge.fromSide,
              to,
              edge.toSide
            );
            const col = edge.colour || "#2dd4bf";
            return (
              <g key={edge.id} style={{ color: col }}>
                <path
                  d={geom.path}
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="2.4"
                  strokeDasharray={edge.style === "dashed" ? "6 4" : undefined}
                  markerEnd="url(#minimap-arrow)"
                />
                {edge.label && (
                  <g>
                    <rect
                      x={geom.mid.x - Math.min(72, edge.label.length * 4 + 12)}
                      y={geom.mid.y - 11}
                      width={Math.min(144, edge.label.length * 8 + 24)}
                      height="20"
                      rx="10"
                      className="minimap-label-bg"
                    />
                    <text
                      x={geom.mid.x}
                      y={geom.mid.y + 3}
                      textAnchor="middle"
                      className="minimap-label-text"
                    >
                      {edge.label.length > 20
                        ? `${edge.label.slice(0, 19)}…`
                        : edge.label}
                    </text>
                  </g>
                )}
              </g>
            );
          })}

          {cards.map((card) => {
            const r = cardRect(card);
            const accent =
              card.colour && card.colour !== "#ffffff" ? card.colour : "#2dd4bf";
            const clippedTitle =
              (card.title || card.type).length > 24
                ? `${(card.title || card.type).slice(0, 23)}…`
                : card.title || card.type;
            const clippedText =
              card.text && card.text.length > 40
                ? `${card.text.slice(0, 39)}…`
                : card.text ?? "";
            const thumbUrl = thumbMap[card.id];
            const gif = isGifSource(card.image);
            return (
              <g key={card.id}>
                <rect
                  x={r.x}
                  y={r.y}
                  width={r.w}
                  height={r.h}
                  rx="10"
                  className="minimap-card-rect"
                />
                <rect
                  x={r.x}
                  y={r.y}
                  width={r.w}
                  height="6"
                  rx="3"
                  fill={accent}
                />
                <text
                  x={r.x + 14}
                  y={r.y + 30}
                  className="minimap-card-title"
                >
                  {clippedTitle}
                </text>
                {thumbUrl ? (
                  <>
                    <image
                      href={thumbUrl}
                      x={r.x + 12}
                      y={r.y + 38}
                      width={r.w - 24}
                      height={Math.max(44, r.h - 62)}
                      preserveAspectRatio="xMidYMid slice"
                    />
                    <rect
                      x={r.x + r.w - 46}
                      y={r.y + 42}
                      width="30"
                      height="16"
                      rx="4"
                      fill={gif ? "#f59e0b" : "#2dd4bf"}
                    />
                    <text
                      x={r.x + r.w - 31}
                      y={r.y + 54}
                      textAnchor="middle"
                      fill="#041218"
                      fontSize="10"
                      fontWeight="700"
                    >
                      {gif ? "GIF" : "IMG"}
                    </text>
                  </>
                ) : (
                  clippedText && (
                    <text
                      x={r.x + 14}
                      y={r.y + 56}
                      className="minimap-card-text"
                    >
                      {clippedText}
                    </text>
                  )
                )}
                <text
                  x={r.x + 14}
                  y={r.y + r.h - 10}
                  className="minimap-card-meta"
                >
                  {card.author || "human"} · {card.type}
                </text>
              </g>
            );
          })}
        </svg>
      </button>
    </div>
  );
}
