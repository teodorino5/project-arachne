import { CanvasCard } from "../types";

export type CardSide = "top" | "right" | "bottom" | "left";

export interface Point {
  x: number;
  y: number;
}

export interface BezierEdgeGeometry {
  path: string;
  start: Point;
  end: Point;
  mid: Point;
  fromSide: CardSide;
  toSide: CardSide;
}

export function cardRect(card: CanvasCard) {
  return {
    x: card.x,
    y: card.y,
    w: Math.max(180, card.width || 220),
    h: Math.max(100, card.height || 132),
  };
}

export function pickAutoSide(from: CanvasCard, to: CanvasCard): CardSide {
  const a = cardRect(from);
  const b = cardRect(to);
  const dx = b.x + b.w / 2 - (a.x + a.w / 2);
  const dy = b.y + b.h / 2 - (a.y + a.h / 2);
  if (Math.abs(dx) >= Math.abs(dy)) {
    return dx >= 0 ? "right" : "left";
  }
  return dy >= 0 ? "bottom" : "top";
}

export function getPortPoint(card: CanvasCard, side: CardSide): Point {
  const r = cardRect(card);
  switch (side) {
    case "top":
      return { x: r.x + r.w / 2, y: r.y };
    case "right":
      return { x: r.x + r.w, y: r.y + r.h / 2 };
    case "bottom":
      return { x: r.x + r.w / 2, y: r.y + r.h };
    case "left":
      return { x: r.x, y: r.y + r.h / 2 };
  }
}

function sideNormal(side: CardSide): Point {
  switch (side) {
    case "top":
      return { x: 0, y: -1 };
    case "right":
      return { x: 1, y: 0 };
    case "bottom":
      return { x: 0, y: 1 };
    case "left":
      return { x: -1, y: 0 };
  }
}

function normalizeSide(
  raw: string | undefined,
  card: CanvasCard,
  other: CanvasCard
): CardSide {
  if (raw === "top" || raw === "right" || raw === "bottom" || raw === "left") {
    return raw;
  }
  return pickAutoSide(card, other);
}

export function computeBezierEdge(
  fromCard: CanvasCard,
  rawFromSide: string | undefined,
  toCard: CanvasCard,
  rawToSide: string | undefined
): BezierEdgeGeometry {
  const fromSide = normalizeSide(rawFromSide, fromCard, toCard);
  const toSide = normalizeSide(rawToSide, toCard, fromCard);
  const start = getPortPoint(fromCard, fromSide);
  const end = getPortPoint(toCard, toSide);

  const dist = Math.hypot(end.x - start.x, end.y - start.y);
  const offset = Math.max(44, Math.min(140, dist * 0.36));

  const n1 = sideNormal(fromSide);
  const n2 = sideNormal(toSide);

  const c1x = start.x + n1.x * offset;
  const c1y = start.y + n1.y * offset;
  const c2x = end.x + n2.x * offset;
  const c2y = end.y + n2.y * offset;

  // Cubic Bézier midpoint at t = 0.5
  const mid: Point = {
    x: 0.125 * start.x + 0.375 * c1x + 0.375 * c2x + 0.125 * end.x,
    y: 0.125 * start.y + 0.375 * c1y + 0.375 * c2y + 0.125 * end.y,
  };

  const path = `M ${start.x.toFixed(1)} ${start.y.toFixed(1)} C ${c1x.toFixed(
    1
  )} ${c1y.toFixed(1)}, ${c2x.toFixed(1)} ${c2y.toFixed(1)}, ${end.x.toFixed(
    1
  )} ${end.y.toFixed(1)}`;

  return { path, start, end, mid, fromSide, toSide };
}

export function computeRubberBandPath(
  start: Point,
  fromSide: CardSide,
  end: Point
): string {
  const dist = Math.hypot(end.x - start.x, end.y - start.y);
  const offset = Math.max(36, Math.min(120, dist * 0.35));
  const n1 = sideNormal(fromSide);
  const c1x = start.x + n1.x * offset;
  const c1y = start.y + n1.y * offset;
  const c2x = end.x - n1.x * (offset * 0.4);
  const c2y = end.y - n1.y * (offset * 0.4);
  return `M ${start.x.toFixed(1)} ${start.y.toFixed(1)} C ${c1x.toFixed(
    1
  )} ${c1y.toFixed(1)}, ${c2x.toFixed(1)} ${c2y.toFixed(1)}, ${end.x.toFixed(
    1
  )} ${end.y.toFixed(1)}`;
}
