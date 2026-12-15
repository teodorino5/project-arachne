import { useEffect, useRef, useState } from "react";
import { SpiderwebGraph, SpiderwebNode } from "../types";

interface SpiderwebCanvasProps {
  graph: SpiderwebGraph | null;
  theme?: "dark" | "light";
  onSelectStudio: (studioId: string, roomId?: string | null) => void;
}

interface PositionedNode {
  node: SpiderwebNode;
  x: number;
  y: number;
  radius: number;
}

export function SpiderwebCanvas({
  graph,
  theme = "light",
  onSelectStudio,
}: SpiderwebCanvasProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const positionedRef = useRef<PositionedNode[]>([]);

  const [width, setWidth] = useState(640);
  const [tick, setTick] = useState(0);
  const [hovered, setHovered] = useState<SpiderwebNode | null>(null);
  const [paused, setPaused] = useState(false);

  const height = 320;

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
      if (reducedMotion || !activeFocus || !graph || graph.nodes.length <= 1) {
        setPaused(!activeFocus && !reducedMotion);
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
  }, [graph]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !graph) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const dark = theme === "dark";

    // Calm flat background
    ctx.fillStyle = dark ? "#121215" : "#faf9f6";
    ctx.fillRect(0, 0, width, height);

    const cx = width / 2;
    const cy = height / 2;
    const studioRingR = Math.min(width * 0.25, height * 0.3);
    const roomRingR = Math.min(width * 0.42, height * 0.44);

    // Subtle concentric spiderweb silk rings
    ctx.strokeStyle = dark
      ? "rgba(244, 244, 245, 0.08)"
      : "rgba(24, 24, 23, 0.055)";
    ctx.lineWidth = 1;
    for (const r of [studioRingR * 0.52, studioRingR, roomRingR]) {
      ctx.beginPath();
      ctx.arc(cx, cy, r, 0, Math.PI * 2);
      ctx.stroke();
    }

    const ceoNode = graph.nodes.find((n) => n.kind === "ceo");
    const studioNodes = graph.nodes.filter((n) => n.kind === "studio");
    const roomNodes = graph.nodes.filter((n) => n.kind === "room");

    const posMap = new Map<string, PositionedNode>();
    const positioned: PositionedNode[] = [];

    if (ceoNode) {
      const p: PositionedNode = { node: ceoNode, x: cx, y: cy, radius: 18 };
      posMap.set(ceoNode.id, p);
      positioned.push(p);
    }

    studioNodes.forEach((studio, i) => {
      const angle =
        -Math.PI / 2 + (i / Math.max(1, studioNodes.length)) * Math.PI * 2;
      const sx = cx + Math.cos(angle) * studioRingR;
      const sy = cy + Math.sin(angle) * studioRingR;
      const sp: PositionedNode = { node: studio, x: sx, y: sy, radius: 13 };
      posMap.set(studio.id, sp);
      positioned.push(sp);

      // Fan rooms belonging to this studio around its sector
      const rooms = roomNodes.filter((r) => r.studioId === studio.studioId);
      const sectorSpan = Math.min(
        Math.PI * 0.65,
        (Math.PI * 2) / Math.max(1, studioNodes.length) * 0.78
      );
      rooms.forEach((room, ri) => {
        const offset =
          rooms.length === 1
            ? 0
            : (ri / (rooms.length - 1) - 0.5) * sectorSpan;
        const rAngle = angle + offset;
        const rx = cx + Math.cos(rAngle) * roomRingR;
        const ry = cy + Math.sin(rAngle) * roomRingR;
        const rp: PositionedNode = { node: room, x: rx, y: ry, radius: 8.5 };
        posMap.set(room.id, rp);
        positioned.push(rp);
      });
    });

    positionedRef.current = positioned;

    // Draw edges (threads)
    for (const edge of graph.edges) {
      const a = posMap.get(edge.from);
      const b = posMap.get(edge.to);
      if (!a || !b) continue;

      const isStale = edge.health === "stale";
      const isBlocked = edge.health === "blocked";
      const isActive = edge.health === "active" || edge.glow > 0.5;

      ctx.save();
      if (isStale) {
        ctx.setLineDash([4, 4]);
        ctx.strokeStyle = dark
          ? "rgba(161, 161, 170, 0.28)"
          : "rgba(120, 120, 114, 0.34)";
        ctx.lineWidth = 1;
      } else if (isBlocked) {
        ctx.strokeStyle = dark
          ? "rgba(248, 113, 113, 0.65)"
          : "rgba(185, 28, 28, 0.55)";
        ctx.lineWidth = 1.75;
      } else if (isActive) {
        ctx.strokeStyle = b.node.colour || "#247b50";
        ctx.globalAlpha = dark ? 0.72 : 0.55;
        ctx.lineWidth = 1.8;
      } else {
        ctx.strokeStyle = dark
          ? "rgba(244, 244, 245, 0.2)"
          : "rgba(24, 24, 23, 0.18)";
        ctx.lineWidth = 1.2;
      }

      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      ctx.stroke();

      // Subtle glowing travelling pulse bead on active threads
      if (isActive && !isStale) {
        const progress = ((tick * 0.035) % 1 + 1) % 1;
        const px = a.x + (b.x - a.x) * progress;
        const py = a.y + (b.y - a.y) * progress;
        ctx.globalAlpha = 0.9;
        ctx.fillStyle = b.node.colour || "#247b50";
        ctx.beginPath();
        ctx.arc(px, py, 2.5, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.restore();
    }

    // Draw nodes
    for (const item of positioned) {
      const { node, x, y, radius } = item;
      const isStale = node.health === "stale";
      const isBlocked = node.health === "blocked";
      const isActive = node.health === "active" || node.glow > 0.5;
      const isHover = hovered?.id === node.id;

      ctx.save();
      // Active glow halo
      if (isActive && !isStale) {
        const pulse = 1 + Math.sin(tick * 0.25) * 0.14;
        ctx.beginPath();
        ctx.arc(x, y, radius + 5 * pulse, 0, Math.PI * 2);
        ctx.fillStyle =
          node.kind === "ceo"
            ? "rgba(36, 123, 80, 0.14)"
            : `${node.colour || "#247b50"}24`;
        ctx.fill();
      } else if (isBlocked) {
        ctx.beginPath();
        ctx.arc(x, y, radius + 5, 0, Math.PI * 2);
        ctx.fillStyle = "rgba(185, 28, 28, 0.15)";
        ctx.fill();
      }

      // Node fill
      ctx.beginPath();
      ctx.arc(x, y, radius, 0, Math.PI * 2);
      if (node.kind === "ceo") {
        ctx.fillStyle = dark ? "#f4f4f5" : "#1d1f20";
      } else if (isStale) {
        ctx.fillStyle = dark ? "#3f3f46" : "#d4d4cf";
      } else {
        ctx.fillStyle = node.colour || "#247b50";
      }
      ctx.fill();

      // Node border
      ctx.lineWidth = isHover ? 2.5 : 1.5;
      ctx.strokeStyle = isBlocked
        ? dark
          ? "#f87171"
          : "#b91c1c"
        : isHover
          ? dark
            ? "#f4f4f5"
            : "#181817"
          : dark
            ? "#151518"
            : "#ffffff";
      ctx.stroke();

      // Label
      ctx.textAlign = "center";
      if (node.kind === "ceo") {
        ctx.font = '700 9.5px -apple-system, BlinkMacSystemFont, "Inter", sans-serif';
        ctx.fillStyle = dark ? "#111113" : "#ffffff";
        ctx.fillText("CEO", x, y + 3.5);
      } else {
        const label =
          node.label.length > 16 ? `${node.label.slice(0, 15)}…` : node.label;
        ctx.font =
          node.kind === "studio"
            ? '600 11.5px -apple-system, BlinkMacSystemFont, "Inter", sans-serif'
            : '500 10.5px -apple-system, BlinkMacSystemFont, "Inter", sans-serif';
        ctx.fillStyle = isStale
          ? dark
            ? "#71717a"
            : "#787872"
          : dark
            ? "#e4e4e7"
            : "#181817";
        ctx.fillText(label, x, y + radius + 13);
      }
      ctx.restore();
    }
  }, [graph, width, height, tick, hovered, theme]);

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
    <section className="card">
      <div className="section-header">
        <div>
          <h2 className="section-title">Spiderweb</h2>
          <p className="feed-sub">
            Live studio topology · glowing threads = active, dashed dusty threads = stale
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
