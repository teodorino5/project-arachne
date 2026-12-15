import { useEffect, useRef } from "react";
import { CharacterVisualSpec } from "../types";
import { drawPixelCharacter } from "../canvas/pixelCharacter";

interface PixelAvatarProps {
  spec: CharacterVisualSpec;
  state?: string;
  size?: number;
  className?: string;
}

/**
 * Featherweight static 2D Canvas avatar for agent chips, cards, and headers.
 * Renders once when spec/state changes (zero animation loop overhead).
 */
export function PixelAvatar({
  spec,
  state = "idle",
  size = 44,
  className,
}: PixelAvatarProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.round(size * dpr);
    canvas.height = Math.round(size * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.imageSmoothingEnabled = false;
    ctx.clearRect(0, 0, size, size);

    const pixelSize = Math.max(1.5, Math.floor((size / 22) * 2) / 2);
    const spriteW = 16 * pixelSize;
    const spriteH = 22 * pixelSize;
    const ox = Math.round((size - spriteW) / 2);
    const oy = Math.round((size - spriteH) / 2) + 2;

    drawPixelCharacter(ctx, {
      x: ox,
      y: oy,
      pixelSize,
      spec,
      state,
      frame: 0,
      showStateBadge: false,
      showShadow: true,
    });
  }, [spec, state, size]);

  return (
    <canvas
      ref={canvasRef}
      width={size}
      height={size}
      className={className ? `pixel-avatar ${className}` : "pixel-avatar"}
      style={{ width: size, height: size }}
      aria-hidden="true"
    />
  );
}
