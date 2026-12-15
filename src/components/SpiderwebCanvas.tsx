import { useEffect, useRef, useState } from "react";
import { MorningReport, SpiderwebGraph, SpiderwebNode } from "../types";

interface SpiderwebCanvasProps {
  graph: SpiderwebGraph | null;
  theme?: "dark" | "light";
  spiderwebStyle?: string;
  report?: MorningReport | null;
  onSelectStudio: (studioId: string, roomId?: string | null) => void;
  onOpenInbox?: () => void;
}

interface PositionedNode {
  node: SpiderwebNode;
  x: number;
  y: number;
  radius: number;
  angle: number;
}

interface LabelBox {
  text: string;
  x: number;
  y: number;
  align: CanvasTextAlign;
  font: string;
  fillStyle: string;
  accentColor: string;
  isStudio: boolean;
  pillW: number;
  pillH: number;
  left: number;
  right: number;
  top: number;
  bottom: number;
}

function drawRoundedRectPath(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number
) {
  const rad = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + rad, y);
  ctx.lineTo(x + w - rad, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + rad);
  ctx.lineTo(x + w, y + h - rad);
  ctx.quadraticCurveTo(x + w, y + h, x + w - rad, y + h);
  ctx.lineTo(x + rad, y + h);
  ctx.quadraticCurveTo(x, y + h, x, y + h - rad);
  ctx.lineTo(x, y + rad);
  ctx.quadraticCurveTo(x, y, x + rad, y);
  ctx.closePath();
}

function quadBezierPoint(
  ax: number,
  ay: number,
  cx: number,
  cy: number,
  bx: number,
  by: number,
  t: number
) {
  const u = 1 - t;
  return {
    x: u * u * ax + 2 * u * t * cx + t * t * bx,
    y: u * u * ay + 2 * u * t * cy + t * t * by,
  };
}

export function SpiderwebCanvas({
  graph,
  theme = "light",
  spiderwebStyle = "classic",
  report = null,
  onSelectStudio,
  onOpenInbox,
}: SpiderwebCanvasProps) {
  const isOrbital = spiderwebStyle === "orbital-core";
  const isMinimal = spiderwebStyle === "minimal-graph";
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const positionedRef = useRef<PositionedNode[]>([]);

  const [width, setWidth] = useState(640);
  const [tick, setTick] = useState(0);
  const [hovered, setHovered] = useState<SpiderwebNode | null>(null);
  const [paused, setPaused] = useState(false);

  const height = isOrbital ? 410 : 390;

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const sync = () => setWidth(Math.max(320, Math.floor(el.clientWidth)));
    sync();
    const ro = new ResizeObserver(sync);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Near-zero idle CPU: pause animation when document is hidden or unfocused
  useEffect(() => {
    const reducedMotion =
      typeof window !== "undefined" &&
      window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

    let activeFocus =
      typeof document !== "undefined"
        ? !document.hidden && document.hasFocus()
        : true;
    let timer: number | null = null;

    const stop = () => {
      if (timer !== null) {
        window.clearInterval(timer);
        timer = null;
      }
    };

    const start = () => {
      stop();
      if (
        isMinimal ||
        reducedMotion ||
        !activeFocus ||
        !graph ||
        graph.nodes.length <= 1
      ) {
        setPaused(!isMinimal && !activeFocus && !reducedMotion);
        return;
      }
      setPaused(false);
      timer = window.setInterval(() => {
        setTick((t) => (t + 1) % 3600);
      }, 110);
    };

    const onVis = () => {
      activeFocus = !document.hidden && document.hasFocus();
      start();
    };
    const onBlur = () => {
      activeFocus = false;
      start();
    };
    const onFocus = () => {
      activeFocus = !document.hidden;
      start();
    };

    document.addEventListener("visibilitychange", onVis);
    window.addEventListener("blur", onBlur);
    window.addEventListener("focus", onFocus);
    start();

    return () => {
      stop();
      document.removeEventListener("visibilitychange", onVis);
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("focus", onFocus);
    };
  }, [graph, isMinimal]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !graph) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const dark = (theme === "dark" || isOrbital) && !isMinimal;

    // Calm flat background
    ctx.fillStyle = isMinimal
      ? "#faf8f4"
      : isOrbital
        ? "#060b14"
        : dark
          ? "#121215"
          : "#faf9f6";
    ctx.fillRect(0, 0, width, height);

    const cx = width / 2;
    const cy = height / 2;
    // Reserve generous horizontal margin so outer radial labels never clip edges
    const padX = Math.min(168, Math.max(116, width * 0.24));
    const padY = 44;
    const roomRingR = Math.max(
      76,
      Math.min((width - padX * 2) / 2, (height - padY * 2) / 2)
    );
    const studioRingR = Math.max(44, roomRingR * 0.54);

    if (isOrbital) {
      // Soft radial core glow behind CEO centre
      const coreGrad = ctx.createRadialGradient(cx, cy, 4, cx, cy, roomRingR * 1.15);
      coreGrad.addColorStop(0, "rgba(45, 212, 191, 0.14)");
      coreGrad.addColorStop(0.42, "rgba(45, 212, 191, 0.04)");
      coreGrad.addColorStop(1, "rgba(6, 11, 20, 0)");
      ctx.fillStyle = coreGrad;
      ctx.fillRect(0, 0, width, height);
    }

    // Subtle concentric spiderweb / orbital / schematic rings
    ctx.strokeStyle = isMinimal
      ? "rgba(24, 24, 22, 0.09)"
      : isOrbital
        ? "rgba(45, 212, 191, 0.12)"
        : dark
          ? "rgba(244, 244, 245, 0.08)"
          : "rgba(24, 24, 23, 0.055)";
    ctx.lineWidth = 1;
    if (isMinimal) ctx.setLineDash([2, 4]);
    for (const r of [studioRingR * 0.52, studioRingR, roomRingR]) {
      ctx.beginPath();
      ctx.arc(cx, cy, r, 0, Math.PI * 2);
      ctx.stroke();
    }
    ctx.setLineDash([]);

    const ceoNode = graph.nodes.find((n) => n.kind === "ceo");
    const studioNodes = graph.nodes.filter((n) => n.kind === "studio");
    const roomNodes = graph.nodes.filter((n) => n.kind === "room");

    const posMap = new Map<string, PositionedNode>();
    const positioned: PositionedNode[] = [];

    if (ceoNode) {
      const p: PositionedNode = {
        node: ceoNode,
        x: cx,
        y: cy,
        radius: 18,
        angle: 0,
      };
      posMap.set(ceoNode.id, p);
      positioned.push(p);
    }

    // Allocate angular sectors proportional to room count so outer rooms never crowd
    const studioGroups = studioNodes.map((studio) => ({
      studio,
      rooms: roomNodes.filter((r) => r.studioId === studio.studioId),
    }));
    const totalWeight = studioGroups.reduce(
      (sum, g) => sum + Math.max(1, g.rooms.length),
      0
    );
    const gapAngle = studioGroups.length > 1 ? 0.16 : 0;
    const usableArc = Math.max(
      Math.PI,
      Math.PI * 2 - gapAngle * studioGroups.length
    );

    let cursorAngle = -Math.PI / 2;
    studioGroups.forEach(({ studio, rooms }) => {
      const weight = Math.max(1, rooms.length);
      const span = (weight / Math.max(1, totalWeight)) * usableArc;
      const midAngle = cursorAngle + span / 2;

      const sx = cx + Math.cos(midAngle) * studioRingR;
      const sy = cy + Math.sin(midAngle) * studioRingR;
      const sp: PositionedNode = {
        node: studio,
        x: sx,
        y: sy,
        radius: 13,
        angle: midAngle,
      };
      posMap.set(studio.id, sp);
      positioned.push(sp);

      rooms.forEach((room, ri) => {
        const rAngle =
          rooms.length === 1
            ? midAngle
            : cursorAngle + ((ri + 0.5) / rooms.length) * span;
        const rx = cx + Math.cos(rAngle) * roomRingR;
        const ry = cy + Math.sin(rAngle) * roomRingR;
        const rp: PositionedNode = {
          node: room,
          x: rx,
          y: ry,
          radius: 8,
          angle: rAngle,
        };
        posMap.set(room.id, rp);
        positioned.push(rp);
      });

      cursorAngle += span + gapAngle;
    });

    positionedRef.current = positioned;

    // Draw curved Bézier silk-web threads
    for (const edge of graph.edges) {
      const a = posMap.get(edge.from);
      const b = posMap.get(edge.to);
      if (!a || !b) continue;

      const isStale = edge.health === "stale";
      const isBlocked = edge.health === "blocked";
      const isActive = edge.health === "active" || edge.glow > 0.5;

      // Compute graceful quadratic Bézier control point
      const mx = (a.x + b.x) / 2;
      const my = (a.y + b.y) / 2;
      const dx = b.x - a.x;
      const dy = b.y - a.y;
      const dist = Math.hypot(dx, dy) || 1;
      let ctrlX = mx;
      let ctrlY = my;
      if (a.node.kind === "ceo") {
        // Gentle orbital curve from CEO to studio
        const nx = -dy / dist;
        const ny = dx / dist;
        ctrlX = mx + nx * dist * 0.1;
        ctrlY = my + ny * dist * 0.1;
      } else {
        // Outward-sweeping filament from studio to room
        const rayX = a.x + Math.cos(a.angle) * (dist * 0.55);
        const rayY = a.y + Math.sin(a.angle) * (dist * 0.55);
        ctrlX = mx * 0.55 + rayX * 0.45;
        ctrlY = my * 0.55 + rayY * 0.45;
      }

      ctx.save();
      if (isStale) {
        ctx.setLineDash([3, 5]);
        ctx.strokeStyle = isOrbital
          ? "rgba(142, 163, 190, 0.2)"
          : dark
            ? "rgba(161, 161, 170, 0.24)"
            : "rgba(120, 120, 114, 0.28)";
        ctx.lineWidth = 1;
      } else if (isBlocked) {
        ctx.strokeStyle = isOrbital
          ? "rgba(248, 113, 113, 0.78)"
          : dark
            ? "rgba(248, 113, 113, 0.65)"
            : "rgba(185, 28, 28, 0.55)";
        ctx.lineWidth = 1.6;
      } else if (isActive) {
        const grad = ctx.createLinearGradient(a.x, a.y, b.x, b.y);
        if (isOrbital) {
          grad.addColorStop(0, "rgba(45, 212, 191, 0.68)");
          grad.addColorStop(1, b.node.colour || "#2dd4bf");
          ctx.globalAlpha = 0.85;
        } else if (isMinimal) {
          grad.addColorStop(0, "rgba(24, 24, 22, 0.45)");
          grad.addColorStop(1, b.node.colour || "#1d4ed8");
          ctx.globalAlpha = 0.72;
        } else {
          grad.addColorStop(0, dark ? "rgba(244, 244, 245, 0.35)" : "rgba(24, 24, 23, 0.28)");
          grad.addColorStop(1, b.node.colour || "#247b50");
          ctx.globalAlpha = dark ? 0.75 : 0.62;
        }
        ctx.strokeStyle = grad;
        ctx.lineWidth = isOrbital ? 1.85 : 1.5;
      } else {
        ctx.strokeStyle = isOrbital
          ? "rgba(45, 212, 191, 0.18)"
          : dark
            ? "rgba(244, 244, 245, 0.16)"
            : "rgba(24, 24, 23, 0.14)";
        ctx.lineWidth = 1.1;
      }

      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.quadraticCurveTo(ctrlX, ctrlY, b.x, b.y);
      ctx.stroke();

      // Smooth travelling light dot along curved Bézier filament on active threads
      if (!isMinimal && isActive && !isStale) {
        const progress = ((tick * 0.032) % 1 + 1) % 1;
        const pt = quadBezierPoint(a.x, a.y, ctrlX, ctrlY, b.x, b.y, progress);
        ctx.globalAlpha = 0.95;
        ctx.fillStyle = isOrbital ? "#2dd4bf" : b.node.colour || "#247b50";
        ctx.beginPath();
        ctx.arc(pt.x, pt.y, isOrbital ? 2.6 : 2.2, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.restore();
    }

    // Draw refined ringed nodes (dark/surface core + thin colored ring + inner status dot)
    const coreFill = isOrbital
      ? "#091322"
      : isMinimal
        ? "#ffffff"
        : dark
          ? "#151518"
          : "#ffffff";

    for (const item of positioned) {
      const { node, x, y, radius } = item;
      const isStale = node.health === "stale";
      const isBlocked = node.health === "blocked";
      const isActive = node.health === "active" || node.glow > 0.5;
      const isHover = hovered?.id === node.id;

      const ringColor = isBlocked
        ? dark || isOrbital
          ? "#f87171"
          : "#b91c1c"
        : isStale
          ? isOrbital
            ? "#3b4c66"
            : dark
              ? "#52525b"
              : "#a8a29e"
          : node.kind === "ceo"
            ? isOrbital
              ? "#2dd4bf"
              : isMinimal
                ? "#181816"
                : dark
                  ? "#f4f4f5"
                  : "#181817"
            : node.colour || (isOrbital ? "#2dd4bf" : "#247b50");

      ctx.save();

      // Restrained outer halo only when active or blocked (zero glow in minimal-graph)
      if (!isMinimal && (isActive || isBlocked) && !isStale) {
        const pulse = isActive ? 1 + Math.sin(tick * 0.22) * 0.12 : 1;
        ctx.beginPath();
        ctx.arc(x, y, radius + (node.kind === "ceo" ? 7 : 5) * pulse, 0, Math.PI * 2);
        ctx.fillStyle = isBlocked
          ? "rgba(248, 113, 113, 0.16)"
          : node.kind === "ceo" && isOrbital
            ? "rgba(45, 212, 191, 0.16)"
            : `${ringColor}24`;
        ctx.fill();
      }

      // Outer subtle precision ring for CEO
      if (node.kind === "ceo") {
        ctx.beginPath();
        ctx.arc(x, y, radius + 4, 0, Math.PI * 2);
        ctx.strokeStyle = isOrbital
          ? "rgba(45, 212, 191, 0.28)"
          : dark
            ? "rgba(244, 244, 245, 0.18)"
            : "rgba(24, 24, 23, 0.14)";
        ctx.lineWidth = 1;
        ctx.stroke();
      }

      // Refined surface/dark core
      ctx.beginPath();
      ctx.arc(x, y, radius, 0, Math.PI * 2);
      ctx.fillStyle = coreFill;
      ctx.fill();

      // Crisp thin colored ring
      ctx.lineWidth = isHover ? 2.4 : node.kind === "room" ? 1.5 : 1.85;
      ctx.strokeStyle = ringColor;
      ctx.stroke();

      if (node.kind === "ceo") {
        ctx.textAlign = "center";
        ctx.font = '700 9.5px -apple-system, BlinkMacSystemFont, "Inter", sans-serif';
        ctx.fillStyle = isOrbital
          ? "#2dd4bf"
          : dark
            ? "#f4f4f5"
            : "#181816";
        ctx.fillText("CEO", x, y + 3.5);
      } else {
        // Subtle inner status dot
        ctx.beginPath();
        ctx.arc(x, y, node.kind === "studio" ? 3.2 : 2.2, 0, Math.PI * 2);
        ctx.fillStyle = isStale ? "rgba(148, 163, 184, 0.45)" : ringColor;
        ctx.fill();
      }
      ctx.restore();
    }

    // Build non-overlapping translucent pill labels for studios & rooms
    const labels: LabelBox[] = [];
    for (const item of positioned) {
      const { node, x, y, radius, angle } = item;
      if (node.kind === "ceo") continue;
      const isStale = node.health === "stale";
      const isStudio = node.kind === "studio";
      const maxChars = isStudio ? 20 : 18;
      const text =
        node.label.length > maxChars
          ? `${node.label.slice(0, maxChars - 1)}…`
          : node.label;
      const font = isStudio
        ? '600 11px -apple-system, BlinkMacSystemFont, "Inter", sans-serif'
        : '500 10.5px -apple-system, BlinkMacSystemFont, "Inter", sans-serif';
      const fillStyle = isStale
        ? isOrbital
          ? "#7c91ad"
          : dark
            ? "#80808a"
            : "#787872"
        : isOrbital
          ? "#e6f1ff"
          : dark
            ? "#f4f4f5"
            : "#181816";

      ctx.font = font;
      const tw = ctx.measureText(text).width;
      const pillW = tw + 14;
      const pillH = isStudio ? 20 : 18;

      let lx = x;
      let ly = y + radius + 16;
      let align: CanvasTextAlign = "center";

      if (!isStudio) {
        const cos = Math.cos(angle);
        const sin = Math.sin(angle);
        if (Math.abs(cos) < 0.24) {
          align = "center";
          lx = x;
          ly = sin < 0 ? y - radius - 14 : y + radius + 16;
        } else if (cos >= 0) {
          align = "left";
          lx = x + radius + 10;
          ly = y;
        } else {
          align = "right";
          lx = x - radius - 10;
          ly = y;
        }
      }

      // Pill left/right bounds
      let left =
        align === "left"
          ? lx
          : align === "right"
            ? lx - pillW
            : lx - pillW / 2;
      let right = left + pillW;
      if (left < 8) {
        const shift = 8 - left;
        lx += shift;
        left += shift;
        right += shift;
      } else if (right > width - 8) {
        const shift = right - (width - 8);
        lx -= shift;
        left -= shift;
        right -= shift;
      }

      const halfH = pillH / 2;
      ly = Math.max(halfH + 6, Math.min(height - halfH - 6, ly));
      labels.push({
        text,
        x: lx,
        y: ly,
        align,
        font,
        fillStyle,
        accentColor: node.colour || (isOrbital ? "#2dd4bf" : "#247b50"),
        isStudio,
        pillW,
        pillH,
        left,
        right,
        top: ly - halfH,
        bottom: ly + halfH,
      });
    }

    // Iterative AABB vertical nudge pass so zero pill labels ever touch
    for (let iter = 0; iter < 10; iter++) {
      let moved = false;
      for (let i = 0; i < labels.length; i++) {
        for (let j = i + 1; j < labels.length; j++) {
          const a = labels[i];
          const b = labels[j];
          const overlapX = a.left < b.right + 6 && a.right + 6 > b.left;
          const overlapY = a.top < b.bottom + 4 && a.bottom + 4 > b.top;
          if (overlapX && overlapY) {
            const dy =
              a.y <= b.y
                ? (a.bottom + 4 - b.top) / 2 + 1
                : -(b.bottom + 4 - a.top) / 2 - 1;
            const halfA = a.pillH / 2;
            const halfB = b.pillH / 2;
            a.y = Math.max(halfA + 6, Math.min(height - halfA - 6, a.y - dy));
            b.y = Math.max(halfB + 6, Math.min(height - halfB - 6, b.y + dy));
            a.top = a.y - halfA;
            a.bottom = a.y + halfA;
            b.top = b.y - halfB;
            b.bottom = b.y + halfB;
            moved = true;
          }
        }
      }
      if (!moved) break;
    }

    const pillBg = isOrbital
      ? "rgba(6, 11, 20, 0.86)"
      : isMinimal
        ? "rgba(255, 255, 255, 0.94)"
        : dark
          ? "rgba(13, 13, 15, 0.84)"
          : "rgba(255, 255, 255, 0.92)";
    const pillBorder = isOrbital
      ? "rgba(45, 212, 191, 0.22)"
      : isMinimal
        ? "rgba(24, 24, 22, 0.16)"
        : dark
          ? "rgba(244, 244, 245, 0.13)"
          : "rgba(24, 24, 23, 0.12)";

    for (const lb of labels) {
      ctx.save();
      drawRoundedRectPath(ctx, lb.left, lb.top, lb.pillW, lb.pillH, lb.pillH / 2);
      ctx.fillStyle = pillBg;
      ctx.fill();
      ctx.lineWidth = 1;
      ctx.strokeStyle = lb.isStudio ? `${lb.accentColor}66` : pillBorder;
      ctx.stroke();

      ctx.font = lb.font;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillStyle = lb.fillStyle;
      ctx.fillText(lb.text, lb.left + lb.pillW / 2, lb.y + 0.5);
      ctx.restore();
    }
  }, [graph, width, height, tick, hovered, theme, isOrbital, isMinimal]);

  function hitTest(clientX: number, clientY: number): SpiderwebNode | null {
    const canvas = canvasRef.current;
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    for (const item of positionedRef.current) {
      const dist = Math.hypot(x - item.x, y - item.y);
      if (dist <= item.radius + 6) {
        return item.node;
      }
    }
    return null;
  }

  return (
    <section className={`card ${isOrbital ? "orbital-core-card" : ""}`}>
      <div className="section-header">
        <div>
          <h2 className="section-title">
            {isOrbital
              ? "Orbital Core"
              : isMinimal
                ? "Studio Schematic"
                : "Spiderweb"}
          </h2>
          <p className="feed-sub">
            {isOrbital
              ? "Live studio orbits · bright streaks = active, dim = stale, red = blocked"
              : isMinimal
                ? "Architectural studio graph · crisp ink nodes, zero animation overhead"
                : "Live studio topology · glowing threads = active, dashed dusty threads = stale"}
          </p>
        </div>
        <div className="row-actions">
          {paused && <span className="pixel-paused-pill">Idle paused</span>}
          <span className="legend-dot active-dot" />
          <span className="section-meta">Active</span>
          <span className="legend-dot stale-dot" />
          <span className="section-meta">Stale</span>
          <span className="legend-dot blocked-dot" />
          <span className="section-meta">Blocked</span>
        </div>
      </div>

      {isOrbital && report && (
        <div className="orbital-edge-stats">
          <div className="orbital-stat-block">
            <span className="orbital-stat-val num">
              {report.totalEventsWindow}
            </span>
            <span className="orbital-stat-label">
              Changed ({report.windowHours}h)
            </span>
          </div>
          <div className="orbital-stat-block">
            <span className="orbital-stat-val num accent-teal">
              {report.activeAgents}/{report.totalAgents}
            </span>
            <span className="orbital-stat-label">Agents active</span>
          </div>
          <button
            type="button"
            className={`orbital-stat-block orbital-stat-btn ${
              report.pendingApprovals > 0 ? "accent-amber" : ""
            }`}
            onClick={onOpenInbox}
          >
            <span className="orbital-stat-val num">
              {report.pendingApprovals}
            </span>
            <span className="orbital-stat-label">Needs approval</span>
          </button>
          <div
            className={`orbital-stat-block ${
              report.blockedAgents > 0 ? "accent-red" : ""
            }`}
          >
            <span className="orbital-stat-val num">{report.blockedAgents}</span>
            <span className="orbital-stat-label">Blocked</span>
          </div>
        </div>
      )}

      <div ref={containerRef} className="pixel-canvas-frame">
        <canvas
          ref={canvasRef}
          style={{
            width,
            height,
            cursor: hovered && hovered.studioId ? "pointer" : "default",
          }}
          onMouseMove={(e) => {
            const hit = hitTest(e.clientX, e.clientY);
            if (hit?.id !== hovered?.id) {
              setHovered(hit);
            }
          }}
          onMouseLeave={() => setHovered(null)}
          onClick={(e) => {
            const hit = hitTest(e.clientX, e.clientY);
            if (hit?.studioId) {
              onSelectStudio(hit.studioId, hit.roomId);
            }
          }}
        />
      </div>

      {hovered && (
        <div className="spiderweb-tooltip">
          <strong>{hovered.label}</strong>
          <span className={`agent-state-tag state-${hovered.health}`}>
            {hovered.health}
          </span>
          <span className="section-meta num">
            {hovered.agentCount} {hovered.agentCount === 1 ? "agent" : "agents"} ·{" "}
            {hovered.recentEvents} recent events
            {hovered.daysStale !== null && hovered.daysStale > 0
              ? ` · ${hovered.daysStale}d quiet`
              : ""}
          </span>
          {hovered.studioId && (
            <span className="mono-path">Click node to open</span>
          )}
        </div>
      )}
    </section>
  );
}
