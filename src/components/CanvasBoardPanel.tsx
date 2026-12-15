import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import { CanvasCard, CanvasEdge, Room } from "../types";
import {
  CardSide,
  Point,
  cardRect,
  computeBezierEdge,
  computeRubberBandPath,
  getPortPoint,
} from "../canvas/canvasGeometry";
import {
  MediaLightbox,
  MediaThumb,
  primeMediaCache,
} from "./MediaThumb";

interface CanvasBoardPanelProps {
  mode?: "room" | "central";
  studioId?: string;
  room?: Room | null;
}

const CARD_COLOURS = [
  "#ffffff",
  "#fef9c3",
  "#e6f4ec",
  "#eff6ff",
  "#fce7f3",
  "#f3f4f6",
];

const EDGE_COLOURS = ["", "#2dd4bf", "#f59e0b", "#60a5fa", "#f87171", "#a78bfa"];

const CARD_SIDES: CardSide[] = ["top", "right", "bottom", "left"];

export function CanvasBoardPanel({
  mode = "room",
  studioId = "",
  room = null,
}: CanvasBoardPanelProps) {
  const isCentral = mode === "central";
  const mediaStudioKey = isCentral ? "__central__" : studioId;
  const mediaRoomKey = isCentral ? null : room?.id ?? null;
  const [cards, setCards] = useState<CanvasCard[]>([]);
  const [edges, setEdges] = useState<CanvasEdge[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Pin composer state
  const [showPinForm, setShowPinForm] = useState(false);
  const [title, setTitle] = useState("");
  const [text, setText] = useState("");
  const [link, setLink] = useState("");
  const [image, setImage] = useState("");
  const [colour, setColour] = useState("#ffffff");
  const [pinning, setPinning] = useState(false);
  const [lightbox, setLightbox] = useState<{ url: string; alt: string } | null>(
    null
  );

  // Pan & zoom state
  const [pan, setPan] = useState<Point>({ x: 0, y: 0 });
  const [zoom, setZoom] = useState(1);

  // Connect mode & selection state
  const [connectMode, setConnectMode] = useState(false);
  const [connectSourceId, setConnectSourceId] = useState<string | null>(null);
  const [selectedEdgeId, setSelectedEdgeId] = useState<string | null>(null);
  const [edgeLabelDraft, setEdgeLabelDraft] = useState("");
  const [editingCardId, setEditingCardId] = useState<string | null>(null);
  const [cardEditDraft, setCardEditDraft] = useState<{
    title: string;
    text: string;
    link: string;
    image: string;
    colour: string;
  } | null>(null);

  // Rubber-band port drag state
  const [portDrag, setPortDrag] = useState<{
    fromCardId: string;
    fromSide: CardSide;
    start: Point;
    current: Point;
  } | null>(null);

  const boardRef = useRef<HTMLDivElement | null>(null);
  const cardDragRef = useRef<{
    cardId: string;
    startClientX: number;
    startClientY: number;
    origX: number;
    origY: number;
  } | null>(null);
  const panDragRef = useRef<{
    startClientX: number;
    startClientY: number;
    origPanX: number;
    origPanY: number;
  } | null>(null);

  const cardMap = useMemo(() => {
    const m = new Map<string, CanvasCard>();
    for (const c of cards) m.set(c.id, c);
    return m;
  }, [cards]);

  const selectedEdge = useMemo(
    () => edges.find((e) => e.id === selectedEdgeId) ?? null,
    [edges, selectedEdgeId]
  );

  useEffect(() => {
    if (selectedEdge) {
      setEdgeLabelDraft(selectedEdge.label || "");
    }
  }, [selectedEdge?.id, selectedEdge?.label]);

  const fitToView = useCallback((targetCards: CanvasCard[]) => {
    const el = boardRef.current;
    if (!el || targetCards.length === 0) {
      setPan({ x: 0, y: 0 });
      setZoom(1);
      return;
    }
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const c of targetCards) {
      const r = cardRect(c);
      minX = Math.min(minX, r.x);
      minY = Math.min(minY, r.y);
      maxX = Math.max(maxX, r.x + r.w);
      maxY = Math.max(maxY, r.y + r.h);
    }
    const contentW = Math.max(200, maxX - minX);
    const contentH = Math.max(120, maxY - minY);
    const viewW = Math.max(320, el.clientWidth);
    const viewH = Math.max(320, el.clientHeight);
    const pad = 44;
    const nextZoom = Math.min(
      1.05,
      Math.max(
        0.45,
        Math.min((viewW - pad * 2) / contentW, (viewH - pad * 2) / contentH)
      )
    );
    const nextX = Math.round((viewW - contentW * nextZoom) / 2 - minX * nextZoom);
    const nextY = Math.round((viewH - contentH * nextZoom) / 2 - minY * nextZoom);
    setZoom(Number(nextZoom.toFixed(2)));
    setPan({ x: nextX, y: nextY });
  }, []);

  const loadCanvas = useCallback(async () => {
    if (!isCentral && !room) {
      setCards([]);
      setEdges([]);
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const board = isCentral
        ? await api.getCentralBoard()
        : await api.getCanvas(studioId, room!.id);
      setCards(board.cards ?? []);
      setEdges(board.edges ?? []);
      setSelectedEdgeId(null);
      setConnectSourceId(null);
      setEditingCardId(null);
      window.requestAnimationFrame(() => fitToView(board.cards ?? []));
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, [isCentral, studioId, room, fitToView]);

  useEffect(() => {
    void loadCanvas();
  }, [loadCanvas]);

  function clientToWorld(clientX: number, clientY: number): Point {
    const el = boardRef.current;
    if (!el) return { x: 0, y: 0 };
    const rect = el.getBoundingClientRect();
    return {
      x: (clientX - rect.left - pan.x) / zoom,
      y: (clientY - rect.top - pan.y) / zoom,
    };
  }

  async function createEdge(
    fromCard: string,
    fromSide: string,
    toCard: string,
    toSide: string
  ) {
    if ((!isCentral && !room) || fromCard === toCard) return;
    const duplicate = edges.find(
      (e) => e.fromCard === fromCard && e.toCard === toCard
    );
    if (duplicate) {
      setSelectedEdgeId(duplicate.id);
      return;
    }
    const newEdge: CanvasEdge = {
      id: "",
      fromCard,
      fromSide,
      toCard,
      toSide,
      label: "",
      colour: "",
      style: "solid",
      createdAt: "",
    };
    try {
      const saved = isCentral
        ? await api.upsertCentralEdge(newEdge)
        : await api.upsertCanvasEdge(studioId, room!.id, newEdge);
      setEdges((prev) => [...prev.filter((e) => e.id !== saved.id), saved]);
      setSelectedEdgeId(saved.id);
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleUpdateSelectedEdge(updates: Partial<CanvasEdge>) {
    if ((!isCentral && !room) || !selectedEdge) return;
    const merged: CanvasEdge = { ...selectedEdge, ...updates };
    setEdges((prev) => prev.map((e) => (e.id === merged.id ? merged : e)));
    try {
      const saved = isCentral
        ? await api.upsertCentralEdge(merged)
        : await api.upsertCanvasEdge(studioId, room!.id, merged);
      setEdges((prev) => prev.map((e) => (e.id === saved.id ? saved : e)));
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleDeleteEdge(edgeId: string) {
    if (!isCentral && !room) return;
    try {
      if (isCentral) {
        await api.deleteCentralEdge(edgeId);
      } else {
        await api.deleteCanvasEdge(studioId, room!.id, edgeId);
      }
      setEdges((prev) => prev.filter((e) => e.id !== edgeId));
      if (selectedEdgeId === edgeId) setSelectedEdgeId(null);
    } catch (err) {
      setError(String(err));
    }
  }

  async function saveNewCard(params: {
    cardType: string;
    title: string;
    text: string | null;
    image: string | null;
    link: string | null;
    x: number;
    y: number;
    colour: string;
  }): Promise<CanvasCard> {
    if (isCentral) {
      return api.upsertCentralCard({
        id: "",
        type: params.cardType,
        title: params.title,
        text: params.text,
        image: params.image,
        link: params.link,
        x: params.x,
        y: params.y,
        width: 220,
        height: params.image ? 196 : 140,
        colour: params.colour,
        author: "human",
        createdAt: "",
        updatedAt: "",
      });
    }
    return api.pinCanvasCard({
      studioId,
      roomId: room!.id,
      cardType: params.cardType,
      title: params.title,
      text: params.text,
      image: params.image,
      link: params.link,
      x: params.x,
      y: params.y,
      colour: params.colour,
    });
  }

  async function persistCard(card: CanvasCard): Promise<CanvasCard> {
    if (isCentral) {
      return api.upsertCentralCard(card);
    }
    return api.upsertCanvasCard(studioId, room!.id, card);
  }

  async function importMedia(sourcePath: string) {
    return isCentral
      ? api.importCentralMedia(sourcePath)
      : api.importCanvasMedia(studioId, room!.id, sourcePath);
  }

  async function handleQuickImportMedia() {
    if (!isCentral && !room) return;
    const selected = await openDialog({
      multiple: false,
      title: "Select an image or GIF to pin on Canvas",
      filters: [
        {
          name: "Images & GIFs",
          extensions: ["png", "jpg", "jpeg", "webp", "gif", "svg"],
        },
      ],
    });
    if (typeof selected !== "string" || !selected) return;
    setPinning(true);
    setError(null);
    try {
      const imported = await importMedia(selected);
      primeMediaCache(
        mediaStudioKey,
        imported.relativePath,
        imported.dataUrl,
        mediaRoomKey
      );
      const offset = (cards.length % 4) * 44;
      const cleanTitle = imported.fileName.replace(/\.[^.]+$/, "");
      const created = await saveNewCard({
        cardType: "image",
        title: cleanTitle || "Image",
        text: null,
        image: imported.relativePath,
        link: null,
        x: Math.round((40 - pan.x) / zoom + offset),
        y: Math.round((40 - pan.y) / zoom + offset),
        colour: "#ffffff",
      });
      setCards((prev) => [...prev, created]);
    } catch (err) {
      setError(String(err));
    } finally {
      setPinning(false);
    }
  }

  async function handlePickMediaForForm(
    onPicked: (relativePath: string, fileName: string) => void
  ) {
    if (!isCentral && !room) return;
    const selected = await openDialog({
      multiple: false,
      title: "Select an image or GIF",
      filters: [
        {
          name: "Images & GIFs",
          extensions: ["png", "jpg", "jpeg", "webp", "gif", "svg"],
        },
      ],
    });
    if (typeof selected !== "string" || !selected) return;
    try {
      const imported = await importMedia(selected);
      primeMediaCache(
        mediaStudioKey,
        imported.relativePath,
        imported.dataUrl,
        mediaRoomKey
      );
      onPicked(imported.relativePath, imported.fileName);
    } catch (err) {
      setError(String(err));
    }
  }

  async function handlePin(e: React.FormEvent) {
    e.preventDefault();
    if (
      (!isCentral && !room) ||
      (!title.trim() && !text.trim() && !link.trim() && !image.trim())
    )
      return;
    setPinning(true);
    setError(null);
    try {
      const offset = (cards.length % 4) * 44;
      const cardType = image.trim()
        ? "image"
        : link.trim()
          ? "link"
          : "note";
      const created = await saveNewCard({
        cardType,
        title: title.trim() || (cardType === "image" ? "Image" : "Note"),
        text: text.trim() || null,
        image: image.trim() || null,
        link: link.trim() || null,
        x: Math.round((40 - pan.x) / zoom + offset),
        y: Math.round((40 - pan.y) / zoom + offset),
        colour,
      });
      setCards((prev) => [...prev, created]);
      setTitle("");
      setText("");
      setLink("");
      setImage("");
      setShowPinForm(false);
    } catch (err) {
      setError(String(err));
    } finally {
      setPinning(false);
    }
  }

  async function handleDeleteCard(cardId: string) {
    if (!isCentral && !room) return;
    setError(null);
    try {
      if (isCentral) {
        await api.deleteCentralCard(cardId);
      } else {
        await api.deleteCanvasCard(studioId, room!.id, cardId);
      }
      setCards((prev) => prev.filter((c) => c.id !== cardId));
      setEdges((prev) =>
        prev.filter((e) => e.fromCard !== cardId && e.toCard !== cardId)
      );
      if (editingCardId === cardId) {
        setEditingCardId(null);
        setCardEditDraft(null);
      }
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleSaveCardEdit(card: CanvasCard) {
    if ((!isCentral && !room) || !cardEditDraft) return;
    const nextImage = cardEditDraft.image.trim() || null;
    const updated: CanvasCard = {
      ...card,
      type: nextImage ? "image" : card.type,
      title: cardEditDraft.title.trim() || card.title,
      text: cardEditDraft.text.trim() || null,
      link: cardEditDraft.link.trim() || null,
      image: nextImage,
      colour: cardEditDraft.colour,
    };
    setCards((prev) => prev.map((c) => (c.id === updated.id ? updated : c)));
    setEditingCardId(null);
    setCardEditDraft(null);
    try {
      await persistCard(updated);
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleAutoArrange() {
    if ((!isCentral && !room) || cards.length === 0) return;
    // Simple left-to-right topological column layout
    const incoming = new Map<string, number>();
    const outgoing = new Map<string, string[]>();
    for (const c of cards) {
      incoming.set(c.id, 0);
      outgoing.set(c.id, []);
    }
    for (const e of edges) {
      if (incoming.has(e.toCard) && outgoing.has(e.fromCard)) {
        incoming.set(e.toCard, (incoming.get(e.toCard) ?? 0) + 1);
        outgoing.get(e.fromCard)!.push(e.toCard);
      }
    }

    const colOf = new Map<string, number>();
    const queue: string[] = [];
    for (const c of cards) {
      if ((incoming.get(c.id) ?? 0) === 0) {
        colOf.set(c.id, 0);
        queue.push(c.id);
      }
    }
    while (queue.length > 0) {
      const id = queue.shift()!;
      const baseCol = colOf.get(id) ?? 0;
      for (const nextId of outgoing.get(id) ?? []) {
        const nextCol = Math.max(colOf.get(nextId) ?? 0, baseCol + 1);
        colOf.set(nextId, nextCol);
        queue.push(nextId);
      }
    }

    const cols = new Map<number, CanvasCard[]>();
    for (const c of cards) {
      const col = colOf.get(c.id) ?? 0;
      const list = cols.get(col) ?? [];
      list.push(c);
      cols.set(col, list);
    }

    const nextCards: CanvasCard[] = [];
    const sortedCols = Array.from(cols.keys()).sort((a, b) => a - b);
    for (const col of sortedCols) {
      const colCards = cols.get(col) ?? [];
      colCards.forEach((c, rowIdx) => {
        nextCards.push({
          ...c,
          x: 40 + col * 290,
          y: 44 + rowIdx * 185,
        });
      });
    }

    setCards(nextCards);
    window.requestAnimationFrame(() => fitToView(nextCards));
    try {
      await Promise.all(nextCards.map((c) => persistCard(c)));
    } catch (err) {
      setError(String(err));
    }
  }

  // Board pan pointer handlers
  function handleBoardPointerDown(e: React.PointerEvent) {
    if ((e.target as HTMLElement).closest(".canvas-card-item, .canvas-edge-label-pill")) {
      return;
    }
    setSelectedEdgeId(null);
    if (connectMode) {
      setConnectSourceId(null);
    }
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    panDragRef.current = {
      startClientX: e.clientX,
      startClientY: e.clientY,
      origPanX: pan.x,
      origPanY: pan.y,
    };
  }

  function handleBoardPointerMove(e: React.PointerEvent) {
    if (portDrag) {
      setPortDrag((prev) =>
        prev ? { ...prev, current: clientToWorld(e.clientX, e.clientY) } : null
      );
      return;
    }
    const p = panDragRef.current;
    if (!p) return;
    setPan({
      x: Math.round(p.origPanX + (e.clientX - p.startClientX)),
      y: Math.round(p.origPanY + (e.clientY - p.startClientY)),
    });
  }

  function handleBoardPointerUp(e: React.PointerEvent) {
    if (portDrag) {
      const worldPt = clientToWorld(e.clientX, e.clientY);
      const hitCard = cards.find((c) => {
        if (c.id === portDrag.fromCardId) return false;
        const r = cardRect(c);
        return (
          worldPt.x >= r.x - 14 &&
          worldPt.x <= r.x + r.w + 14 &&
          worldPt.y >= r.y - 14 &&
          worldPt.y <= r.y + r.h + 14
        );
      });
      const dragSnapshot = portDrag;
      setPortDrag(null);
      if (hitCard) {
        void createEdge(
          dragSnapshot.fromCardId,
          dragSnapshot.fromSide,
          hitCard.id,
          "auto"
        );
      }
      return;
    }
    if (panDragRef.current) {
      panDragRef.current = null;
      try {
        (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
      } catch {
        // ignore
      }
    }
  }

  function handleCardPointerDown(e: React.PointerEvent, card: CanvasCard) {
    if ((e.target as HTMLElement).closest("button, a, input, textarea")) return;
    if (connectMode) {
      e.stopPropagation();
      if (!connectSourceId) {
        setConnectSourceId(card.id);
      } else if (connectSourceId === card.id) {
        setConnectSourceId(null);
      } else {
        void createEdge(connectSourceId, "auto", card.id, "auto");
        setConnectSourceId(null);
      }
      return;
    }
    e.stopPropagation();
    setSelectedEdgeId(null);
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    cardDragRef.current = {
      cardId: card.id,
      startClientX: e.clientX,
      startClientY: e.clientY,
      origX: card.x,
      origY: card.y,
    };
  }

  function handleCardPointerMove(e: React.PointerEvent) {
    const drag = cardDragRef.current;
    if (!drag) return;
    e.stopPropagation();
    const dx = (e.clientX - drag.startClientX) / zoom;
    const dy = (e.clientY - drag.startClientY) / zoom;
    const nextX = Math.round(drag.origX + dx);
    const nextY = Math.round(drag.origY + dy);
    setCards((prev) =>
      prev.map((c) => (c.id === drag.cardId ? { ...c, x: nextX, y: nextY } : c))
    );
  }

  async function handleCardPointerUp(e: React.PointerEvent) {
    const drag = cardDragRef.current;
    if (!drag || (!isCentral && !room)) return;
    e.stopPropagation();
    cardDragRef.current = null;
    try {
      (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
    } catch {
      // ignore
    }
    const moved = cards.find((c) => c.id === drag.cardId);
    if (!moved || (moved.x === drag.origX && moved.y === drag.origY)) return;
    try {
      await persistCard(moved);
    } catch (err) {
      setError(String(err));
    }
  }

  function handlePortPointerDown(
    e: React.PointerEvent,
    card: CanvasCard,
    side: CardSide
  ) {
    e.stopPropagation();
    const start = getPortPoint(card, side);
    setPortDrag({
      fromCardId: card.id,
      fromSide: side,
      start,
      current: start,
    });
  }

  if (!isCentral && !room) {
    return (
      <section className="card">
        <div className="feed-empty">
          Create a room in this studio to use its interactive Canvas board.
        </div>
      </section>
    );
  }

  return (
    <section className="card">
      <div className="section-header">
        <div>
          <h2 className="section-title">
            {isCentral ? "Central Board" : `Canvas Board · ${room!.name}`}
          </h2>
          <p className="feed-sub">
            {isCentral ? (
              <>
                Workspace-wide spatial board across all studios ·{" "}
                <span className="mono-path">board.json</span>
              </>
            ) : (
              <>
                Drag cards to position, drag from any edge port to connect, drag
                background to pan ·{" "}
                <span className="mono-path">rooms/{room!.id}/canvas.json</span>
              </>
            )}
          </p>
        </div>

        <div className="canvas-toolbar">
          <button
            type="button"
            className={`btn btn-sm ${connectMode ? "btn-primary" : ""}`}
            onClick={() => {
              setConnectMode((m) => !m);
              setConnectSourceId(null);
            }}
            title="Click Card A then Card B to connect"
          >
            {connectMode ? "Connecting…" : "Connect"}
          </button>

          <div className="segmented" aria-label="Zoom controls">
            <button
              type="button"
              className="seg-btn"
              onClick={() =>
                setZoom((z) => Math.max(0.4, Number((z - 0.15).toFixed(2))))
              }
              title="Zoom out"
            >
              −
            </button>
            <button
              type="button"
              className="seg-btn num"
              onClick={() => {
                setZoom(1);
                setPan({ x: 0, y: 0 });
              }}
              title="Reset zoom"
            >
              {Math.round(zoom * 100)}%
            </button>
            <button
              type="button"
              className="seg-btn"
              onClick={() =>
                setZoom((z) => Math.min(1.8, Number((z + 0.15).toFixed(2))))
              }
              title="Zoom in"
            >
              +
            </button>
          </div>

          <button
            type="button"
            className="btn btn-sm"
            onClick={() => fitToView(cards)}
            title="Fit all cards in view"
          >
            Fit
          </button>

          <button
            type="button"
            className="btn btn-sm"
            onClick={() => void handleAutoArrange()}
            disabled={cards.length === 0}
            title="Auto-arrange connected flow left-to-right"
          >
            Auto-arrange
          </button>

          <button
            type="button"
            className="btn btn-sm"
            disabled={pinning}
            onClick={() => void handleQuickImportMedia()}
            title="Import a local PNG, JPG, WebP, GIF, or SVG onto this Canvas"
          >
            + Image / GIF
          </button>

          <button
            type="button"
            className="btn btn-sm btn-primary"
            onClick={() => setShowPinForm((s) => !s)}
          >
            {showPinForm ? "Cancel" : "+ Pin card"}
          </button>
        </div>
      </div>

      {error && <div className="error-banner">{error}</div>}

      {connectMode && (
        <div className="canvas-mode-hint">
          {connectSourceId
            ? `Source selected (${
                cardMap.get(connectSourceId)?.title || "Card"
              }) — click another card to draw a connection.`
            : "Connect mode: click any source card, then click a target card to connect them."}
        </div>
      )}

      {showPinForm && (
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
          <input
            type="text"
            value={image}
            onChange={(e) => setImage(e.target.value)}
            placeholder="Image/GIF URL or pick file"
            disabled={pinning}
          />
          <button
            type="button"
            className="btn btn-sm"
            disabled={pinning}
            onClick={() =>
              void handlePickMediaForForm((rel, fileName) => {
                setImage(rel);
                if (!title.trim()) {
                  setTitle(fileName.replace(/\.[^.]+$/, ""));
                }
              })
            }
          >
            Pick file
          </button>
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
            disabled={
              pinning ||
              (!title.trim() && !text.trim() && !link.trim() && !image.trim())
            }
          >
            Pin
          </button>
        </form>
      )}

      {selectedEdge && (
        <div className="canvas-edge-inspector">
          <span className="section-meta">
            Connection:{" "}
            <strong>
              {cardMap.get(selectedEdge.fromCard)?.title || "Card"}
            </strong>{" "}
            →{" "}
            <strong>{cardMap.get(selectedEdge.toCard)?.title || "Card"}</strong>
          </span>
          <form
            className="canvas-edge-form"
            onSubmit={(e) => {
              e.preventDefault();
              void handleUpdateSelectedEdge({ label: edgeLabelDraft.trim() });
            }}
          >
            <input
              type="text"
              value={edgeLabelDraft}
              onChange={(e) => setEdgeLabelDraft(e.target.value)}
              placeholder="Edge label (e.g. storyboard, voice sync)…"
            />
            <button type="submit" className="btn btn-sm">
              Set label
            </button>
          </form>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() =>
              void handleUpdateSelectedEdge({
                style: selectedEdge.style === "dashed" ? "solid" : "dashed",
              })
            }
          >
            {selectedEdge.style === "dashed" ? "Dashed" : "Solid"}
          </button>
          <div className="swatch-row">
            {EDGE_COLOURS.map((hex) => (
              <button
                key={hex || "default"}
                type="button"
                className={`swatch-btn ${
                  (selectedEdge.colour || "") === hex ? "selected" : ""
                }`}
                style={{ backgroundColor: hex || "#64748b" }}
                onClick={() => void handleUpdateSelectedEdge({ colour: hex })}
                title={hex || "Default colour"}
              />
            ))}
          </div>
          <button
            type="button"
            className="btn btn-sm btn-danger"
            onClick={() => void handleDeleteEdge(selectedEdge.id)}
          >
            Delete edge
          </button>
        </div>
      )}

      <div
        ref={boardRef}
        className={`canvas-board-surface ${connectMode ? "connect-cursor" : ""}`}
        style={{
          backgroundPosition: `${pan.x}px ${pan.y}px`,
          backgroundSize: `${Math.max(12, Math.round(22 * zoom))}px ${Math.max(
            12,
            Math.round(22 * zoom)
          )}px`,
        }}
        onPointerDown={handleBoardPointerDown}
        onPointerMove={handleBoardPointerMove}
        onPointerUp={handleBoardPointerUp}
        onWheel={(e) => {
          if (e.ctrlKey || e.metaKey) {
            e.preventDefault();
            const delta = e.deltaY > 0 ? -0.08 : 0.08;
            setZoom((z) =>
              Math.min(1.8, Math.max(0.4, Number((z + delta).toFixed(2))))
            );
          }
        }}
      >
        {loading ? (
          <p className="feed-sub" style={{ padding: 16 }}>
            Loading canvas…
          </p>
        ) : cards.length === 0 ? (
          <div className="canvas-board-empty">
            No cards pinned yet. Click <strong>+ Pin card</strong> or let an
            agent call <span className="mono-path">pin_canvas</span>.
          </div>
        ) : (
          <div
            className="canvas-transform-layer"
            style={{
              transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
            }}
          >
            {/* Curved Bézier Connections SVG Layer */}
            <svg className="canvas-edges-svg" aria-hidden="true">
              <defs>
                <marker
                  id="canvas-arrow-default"
                  viewBox="0 0 10 10"
                  refX="8.5"
                  refY="5"
                  markerWidth="6.5"
                  markerHeight="6.5"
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
                const isSel = edge.id === selectedEdgeId;
                const strokeColor =
                  edge.colour || (isSel ? "#2dd4bf" : "var(--canvas-edge-stroke)");

                return (
                  <g
                    key={edge.id}
                    className={`canvas-edge-group ${isSel ? "selected" : ""}`}
                    style={{ color: strokeColor }}
                    onClick={(e) => {
                      e.stopPropagation();
                      setSelectedEdgeId(edge.id);
                    }}
                  >
                    <path
                      d={geom.path}
                      fill="none"
                      stroke="transparent"
                      strokeWidth="14"
                      className="canvas-edge-hit"
                    />
                    <path
                      d={geom.path}
                      fill="none"
                      stroke="currentColor"
                      strokeWidth={isSel ? 2.6 : 1.9}
                      strokeDasharray={
                        edge.style === "dashed" ? "6 5" : undefined
                      }
                      markerEnd="url(#canvas-arrow-default)"
                    />
                  </g>
                );
              })}

              {portDrag && (
                <path
                  d={computeRubberBandPath(
                    portDrag.start,
                    portDrag.fromSide,
                    portDrag.current
                  )}
                  fill="none"
                  stroke="#2dd4bf"
                  strokeWidth="2"
                  strokeDasharray="5 4"
                />
              )}
            </svg>

            {/* Edge midpoint labels */}
            {edges.map((edge) => {
              if (!edge.label) return null;
              const from = cardMap.get(edge.fromCard);
              const to = cardMap.get(edge.toCard);
              if (!from || !to) return null;
              const geom = computeBezierEdge(
                from,
                edge.fromSide,
                to,
                edge.toSide
              );
              const isSel = edge.id === selectedEdgeId;
              return (
                <button
                  key={`label-${edge.id}`}
                  type="button"
                  className={`canvas-edge-label-pill ${isSel ? "selected" : ""}`}
                  style={{
                    left: geom.mid.x,
                    top: geom.mid.y,
                  }}
                  onClick={(e) => {
                    e.stopPropagation();
                    setSelectedEdgeId(edge.id);
                  }}
                >
                  {edge.label}
                </button>
              );
            })}

            {/* Spatial Cards */}
            {cards.map((card) => {
              const isSource = connectSourceId === card.id;
              const isEditing = editingCardId === card.id && cardEditDraft;
              return (
                <div
                  key={card.id}
                  className={`canvas-card-item ${
                    isSource ? "connect-source" : ""
                  }`}
                  style={{
                    left: card.x,
                    top: card.y,
                    width: Math.max(180, card.width || 220),
                    minHeight: Math.max(100, card.height || 132),
                    backgroundColor: card.colour || "#ffffff",
                  }}
                  onPointerDown={(e) => handleCardPointerDown(e, card)}
                  onPointerMove={handleCardPointerMove}
                  onPointerUp={(e) => void handleCardPointerUp(e)}
                >
                  {/* 4 Connection Ports */}
                  {CARD_SIDES.map((side) => (
                    <button
                      key={side}
                      type="button"
                      className={`canvas-port port-${side}`}
                      title={`Drag to connect from ${side}`}
                      onPointerDown={(e) => handlePortPointerDown(e, card, side)}
                    />
                  ))}

                  {isEditing ? (
                    <div className="canvas-card-edit-form">
                      <input
                        type="text"
                        value={cardEditDraft.title}
                        onChange={(e) =>
                          setCardEditDraft({
                            ...cardEditDraft,
                            title: e.target.value,
                          })
                        }
                        placeholder="Title"
                      />
                      <textarea
                        rows={2}
                        value={cardEditDraft.text}
                        onChange={(e) =>
                          setCardEditDraft({
                            ...cardEditDraft,
                            text: e.target.value,
                          })
                        }
                        placeholder="Text"
                      />
                      <div className="row-actions">
                        <input
                          type="text"
                          value={cardEditDraft.image}
                          onChange={(e) =>
                            setCardEditDraft({
                              ...cardEditDraft,
                              image: e.target.value,
                            })
                          }
                          placeholder="Image/GIF path or URL"
                        />
                        <button
                          type="button"
                          className="btn btn-sm"
                          onClick={() =>
                            void handlePickMediaForForm((rel) =>
                              setCardEditDraft((d) =>
                                d ? { ...d, image: rel } : d
                              )
                            )
                          }
                        >
                          File
                        </button>
                      </div>
                      <div className="swatch-row">
                        {CARD_COLOURS.map((hex) => (
                          <button
                            key={hex}
                            type="button"
                            className={`swatch-btn ${
                              cardEditDraft.colour === hex ? "selected" : ""
                            }`}
                            style={{ backgroundColor: hex }}
                            onClick={() =>
                              setCardEditDraft({ ...cardEditDraft, colour: hex })
                            }
                          />
                        ))}
                      </div>
                      <div className="row-actions">
                        <button
                          type="button"
                          className="btn btn-sm btn-primary"
                          onClick={() => void handleSaveCardEdit(card)}
                        >
                          Save
                        </button>
                        <button
                          type="button"
                          className="btn btn-sm btn-ghost"
                          onClick={() => {
                            setEditingCardId(null);
                            setCardEditDraft(null);
                          }}
                        >
                          Cancel
                        </button>
                      </div>
                    </div>
                  ) : (
                    <>
                      <div className="canvas-card-head">
                        <span className="canvas-card-title">
                          {card.title || card.type}
                        </span>
                        <div className="row-actions">
                          <button
                            type="button"
                            className="btn-icon-close"
                            onClick={() => {
                              setEditingCardId(card.id);
                              setCardEditDraft({
                                title: card.title || "",
                                text: card.text || "",
                                link: card.link || "",
                                image: card.image || "",
                                colour: card.colour || "#ffffff",
                              });
                            }}
                            title="Edit card"
                          >
                            ✎
                          </button>
                          <button
                            type="button"
                            className="btn-icon-close"
                            onClick={() => void handleDeleteCard(card.id)}
                            title="Remove card"
                          >
                            ×
                          </button>
                        </div>
                      </div>
                      {card.image && (
                        <MediaThumb
                          studioId={mediaStudioKey}
                          roomId={mediaRoomKey}
                          src={card.image}
                          alt={card.title || "Canvas image"}
                          className="canvas-card-media"
                          onExpand={(url, alt) => setLightbox({ url, alt })}
                        />
                      )}
                      {card.text && (
                        <p className="canvas-card-text">{card.text}</p>
                      )}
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
                        <span className="actor-tag">
                          {card.author || "human"}
                        </span>
                        <span className="mono-path">{card.type}</span>
                      </div>
                    </>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>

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
