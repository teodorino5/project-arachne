import { Agent, PresetManifest, Room } from "../types";
import { drawPixelCharacter } from "./pixelCharacter";

export interface AgentHitBox {
  agent: Agent;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface RoomRenderOptions {
  ctx: CanvasRenderingContext2D;
  width: number;
  height: number;
  room: Room;
  agents: Agent[];
  preset: PresetManifest;
  studioColour: string;
  frame: number;
  selectedAgentId: string | null;
  hoveredAgentId: string | null;
  theme?: "dark" | "light";
}

export const FALLBACK_PRESET: PresetManifest = {
  id: "pixel-office",
  name: "Pixel Office v1",
  version: 1,
  description:
    "Cozy 2D pixel studios with desks, props, and live agent animations.",
  author: "Project Arachne",
  frameMs: 84,
  palette: {
    floorLight: "#ebe6da",
    floorDark: "#dfd8c8",
    wall: "#f5f2eb",
    trim: "#c9c1b0",
    desk: "#9c7048",
    deskTop: "#b8895d",
    accent: "#247b50",
  },
  roomStyles: [
    "pixel-office",
    "desk-loft",
    "research-lab",
    "war-room",
    "atelier",
    "screening-room",
  ],
};

function getStylePalette(
  preset: PresetManifest,
  roomStyle: string,
  dark: boolean
) {
  const base = preset.palette;
  if (dark) {
    switch (roomStyle) {
      case "research-lab":
        return {
          ...base,
          floorLight: "#191c20",
          floorDark: "#14171a",
          wall: "#20242a",
          trim: "#323842",
          desk: "#3d4652",
          deskTop: "#525e6e",
        };
      case "war-room":
        return {
          ...base,
          floorLight: "#1b1a18",
          floorDark: "#151412",
          wall: "#23211e",
          trim: "#3a3632",
          desk: "#44403c",
          deskTop: "#57534e",
        };
      case "desk-loft":
        return {
          ...base,
          floorLight: "#1f1b16",
          floorDark: "#191612",
          wall: "#26211c",
          trim: "#3f362c",
          desk: "#5c3f26",
          deskTop: "#785334",
        };
      case "atelier":
        return {
          ...base,
          floorLight: "#1e1c1a",
          floorDark: "#181614",
          wall: "#262320",
          trim: "#3e3934",
          desk: "#634c35",
          deskTop: "#7f6346",
        };
      case "screening-room":
        return {
          ...base,
          floorLight: "#16161b",
          floorDark: "#111116",
          wall: "#1e1e26",
          trim: "#343442",
          desk: "#353442",
          deskTop: "#49485a",
        };
      default:
        return {
          ...base,
          floorLight: "#1a1a1d",
          floorDark: "#151518",
          wall: "#212126",
          trim: "#34343c",
          desk: "#63472f",
          deskTop: "#7d5b3d",
        };
    }
  }
  switch (roomStyle) {
    case "research-lab":
      return {
        ...base,
        floorLight: "#eef2f4",
        floorDark: "#e2e8ec",
        wall: "#f7fafc",
        trim: "#cbd5e1",
        desk: "#64748b",
        deskTop: "#94a3b8",
      };
    case "war-room":
      return {
        ...base,
        floorLight: "#e5e3dc",
        floorDark: "#d8d5cc",
        wall: "#efede6",
        trim: "#a8a29e",
        desk: "#57534e",
        deskTop: "#78716c",
      };
    case "desk-loft":
      return {
        ...base,
        floorLight: "#e8dcc8",
        floorDark: "#decba9",
        wall: "#f6efe4",
        trim: "#c4a882",
        desk: "#7c5333",
        deskTop: "#9f6e47",
      };
    case "atelier":
      return {
        ...base,
        floorLight: "#f1ece4",
        floorDark: "#e7dfd3",
        wall: "#faf7f2",
        trim: "#d6cab8",
        desk: "#8b6b4a",
        deskTop: "#b4916c",
      };
    case "screening-room":
      return {
        ...base,
        floorLight: "#dedde4",
        floorDark: "#d2d0da",
        wall: "#e9e8ee",
        trim: "#9e9cad",
        desk: "#474656",
        deskTop: "#636275",
      };
    default:
      return base;
  }
}

function drawRoundedPill(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number
) {
  const radius = Math.min(r, h / 2, w / 2);
  ctx.beginPath();
  ctx.moveTo(x + radius, y);
  ctx.lineTo(x + w - radius, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + radius);
  ctx.lineTo(x + w, y + h - radius);
  ctx.quadraticCurveTo(x + w, y + h, x + w - radius, y + h);
  ctx.lineTo(x + radius, y + h);
  ctx.quadraticCurveTo(x, y + h, x, y + h - radius);
  ctx.lineTo(x, y + radius);
  ctx.quadraticCurveTo(x, y, x + radius, y);
  ctx.closePath();
}

function drawDesk(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  deskColor: string,
  deskTopColor: string,
  accentColor: string,
  isWorking: boolean,
  frame: number
) {
  // Shadow
  ctx.fillStyle = "rgba(24, 24, 23, 0.1)";
  ctx.fillRect(x + 4, y + h, w - 4, 6);

  // Legs
  ctx.fillStyle = deskColor;
  ctx.fillRect(x + 4, y + h - 8, 6, 12);
  ctx.fillRect(x + w - 10, y + h - 8, 6, 12);

  // Front apron
  ctx.fillStyle = deskColor;
  ctx.fillRect(x, y + 8, w, h - 8);

  // Tabletop
  ctx.fillStyle = deskTopColor;
  ctx.fillRect(x - 2, y, w + 4, 10);

  // Monitor on desk
  const monX = x + Math.floor(w * 0.28);
  const monY = y - 16;
  ctx.fillStyle = "#334155";
  ctx.fillRect(monX + 8, y - 3, 8, 4);
  ctx.fillRect(monX + 4, y, 16, 2);
  ctx.fillStyle = "#1e293b";
  ctx.fillRect(monX, monY, 24, 15);
  ctx.fillStyle = isWorking
    ? frame % 6 < 3
      ? "#bae6fd"
      : "#7dd3fc"
    : "#475569";
  ctx.fillRect(monX + 2, monY + 2, 20, 11);
  if (isWorking) {
    // Little code/text lines on screen
    ctx.fillStyle = "#0369a1";
    ctx.fillRect(monX + 4, monY + 4, 10, 2);
    ctx.fillRect(monX + 4, monY + 7, 14, 2);
    ctx.fillRect(monX + 4, monY + 10, 7, 2);
  }

  // Desk mug / lamp accent
  ctx.fillStyle = accentColor;
  ctx.fillRect(x + w - 18, y - 5, 7, 7);
  ctx.fillStyle = "#ffffff";
  ctx.fillRect(x + w - 16, y - 3, 3, 2);
}

function drawPlant(ctx: CanvasRenderingContext2D, x: number, y: number) {
  // Pot
  ctx.fillStyle = "#b45309";
  ctx.fillRect(x + 4, y + 14, 16, 12);
  ctx.fillStyle = "#92400e";
  ctx.fillRect(x + 2, y + 12, 20, 4);
  // Leaves
  ctx.fillStyle = "#247b50";
  ctx.fillRect(x + 6, y + 4, 12, 8);
  ctx.fillRect(x + 2, y + 6, 6, 6);
  ctx.fillRect(x + 16, y + 5, 6, 6);
  ctx.fillStyle = "#34a86c";
  ctx.fillRect(x + 9, y, 6, 6);
}

function drawBackWallDecor(
  ctx: CanvasRenderingContext2D,
  width: number,
  wallHeight: number,
  roomStyle: string,
  accent: string,
  trim: string,
  frame: number,
  dark: boolean
) {
  // Baseboard trim
  ctx.fillStyle = trim;
  ctx.fillRect(0, wallHeight - 6, width, 6);

  if (roomStyle === "screening-room") {
    // Wide storyboard / screening monitor on back wall
    const sw = Math.min(220, width * 0.42);
    const sx = Math.floor((width - sw) / 2);
    ctx.fillStyle = "#111114";
    ctx.fillRect(sx, 14, sw, wallHeight - 28);
    ctx.fillStyle = "#27272e";
    ctx.fillRect(sx + 6, 20, sw - 12, wallHeight - 40);
    // Storyboard frames
    const frameW = Math.floor((sw - 28) / 3);
    for (let i = 0; i < 3; i++) {
      ctx.fillStyle =
        i === Math.floor(frame / 10) % 3
          ? dark
            ? "#d97706"
            : "#fef3c7"
          : dark
            ? "#3f3f46"
            : "#cbd5e1";
      ctx.fillRect(sx + 10 + i * (frameW + 4), 24, frameW, wallHeight - 48);
    }
    return;
  }

  // Left window
  const winX = 28;
  const winY = 14;
  const winW = 72;
  const winH = Math.max(36, wallHeight - 28);
  ctx.fillStyle = trim;
  ctx.fillRect(winX - 3, winY - 3, winW + 6, winH + 6);
  ctx.fillStyle = dark ? "#181a24" : "#dbeafe";
  ctx.fillRect(winX, winY, winW, winH);
  // Subtle cloud (light) or quiet stars/moon (dark)
  if (dark) {
    ctx.fillStyle = "rgba(244, 244, 245, 0.72)";
    ctx.fillRect(winX + 12, winY + 9, 2, 2);
    ctx.fillRect(winX + 52, winY + 11, 2, 2);
    ctx.fillRect(winX + 26, winY + 22, 2, 2);
    ctx.fillStyle = "#fde68a";
    ctx.fillRect(winX + 54, winY + 6, 5, 5);
  } else {
    ctx.fillStyle = "rgba(255,255,255,0.85)";
    ctx.fillRect(winX + 10 + (Math.floor(frame / 16) % 14), winY + 10, 18, 6);
    ctx.fillRect(winX + 40, winY + 18, 14, 5);
  }
  // Window muntins
  ctx.fillStyle = dark ? "#3f3f46" : "#ffffff";
  ctx.fillRect(winX + Math.floor(winW / 2) - 1, winY, 3, winH);
  ctx.fillRect(winX, winY + Math.floor(winH / 2) - 1, winW, 3);

  // Center wall feature based on style
  const cx = Math.floor(width / 2) - 56;
  if (roomStyle === "research-lab") {
    // Whiteboard with chart
    ctx.fillStyle = trim;
    ctx.fillRect(cx - 2, 14, 116, wallHeight - 26);
    ctx.fillStyle = "#ffffff";
    ctx.fillRect(cx, 16, 112, wallHeight - 30);
    ctx.fillStyle = "#2563eb";
    ctx.fillRect(cx + 10, 24, 34, 3);
    ctx.fillStyle = accent;
    ctx.fillRect(cx + 10, 32, 52, 3);
    ctx.fillStyle = "#f59e0b";
    ctx.fillRect(cx + 72, 24, 10, 16);
    ctx.fillStyle = "#247b50";
    ctx.fillRect(cx + 86, 20, 10, 20);
  } else if (roomStyle === "war-room") {
    // Corkboard with pinned notes & thread
    ctx.fillStyle = "#92400e";
    ctx.fillRect(cx - 2, 14, 116, wallHeight - 26);
    ctx.fillStyle = "#d6b588";
    ctx.fillRect(cx, 16, 112, wallHeight - 30);
    ctx.fillStyle = "#fef9c3";
    ctx.fillRect(cx + 10, 22, 20, 16);
    ctx.fillStyle = "#e0f2fe";
    ctx.fillRect(cx + 44, 24, 22, 14);
    ctx.fillStyle = "#fee2e2";
    ctx.fillRect(cx + 80, 20, 20, 16);
    ctx.fillStyle = "#dc2626";
    ctx.fillRect(cx + 19, 22, 3, 3);
    ctx.fillRect(cx + 54, 24, 3, 3);
    ctx.fillRect(cx + 89, 20, 3, 3);
  } else if (roomStyle === "atelier") {
    // Framed art trio
    const colours = [accent, "#b45309", "#2563eb"];
    for (let i = 0; i < 3; i++) {
      const fx = cx + i * 38;
      ctx.fillStyle = trim;
      ctx.fillRect(fx, 16, 30, 34);
      ctx.fillStyle = "#ffffff";
      ctx.fillRect(fx + 3, 19, 24, 28);
      ctx.fillStyle = colours[i];
      ctx.fillRect(fx + 7, 24, 16, 16);
    }
  } else {
    // Pixel-office / desk-loft framed studio banner & clock
    ctx.fillStyle = trim;
    ctx.fillRect(cx, 16, 74, 32);
    ctx.fillStyle = "#ffffff";
    ctx.fillRect(cx + 3, 19, 68, 26);
    ctx.fillStyle = accent;
    ctx.fillRect(cx + 9, 25, 22, 14);
    ctx.fillStyle = "#e5e5e1";
    ctx.fillRect(cx + 36, 26, 26, 4);
    ctx.fillRect(cx + 36, 33, 18, 4);

    // Wall clock
    const clkX = cx + 94;
    ctx.fillStyle = trim;
    ctx.fillRect(clkX, 20, 22, 22);
    ctx.fillStyle = "#ffffff";
    ctx.fillRect(clkX + 3, 23, 16, 16);
    ctx.fillStyle = "#181817";
    ctx.fillRect(clkX + 10, 26, 2, 6);
    ctx.fillRect(clkX + 10, 30, 5, 2);
  }

  // Right bookshelf
  const shX = width - 86;
  if (shX > cx + 124) {
    ctx.fillStyle = "#8b6343";
    ctx.fillRect(shX, 16, 58, wallHeight - 22);
    ctx.fillStyle = "#6d4c32";
    ctx.fillRect(shX + 4, 20, 50, 14);
    ctx.fillRect(shX + 4, 38, 50, 14);
    // Tiny pixel books
    const bookCols = ["#247b50", "#2563eb", "#b45309", "#be123c", "#475569"];
    for (let i = 0; i < 6; i++) {
      ctx.fillStyle = bookCols[i % bookCols.length];
      ctx.fillRect(shX + 6 + i * 8, 23, 6, 11);
      ctx.fillStyle = bookCols[(i + 2) % bookCols.length];
      ctx.fillRect(shX + 6 + i * 8, 41, 6, 11);
    }
  }
}

export function renderPixelOfficeRoom(opts: RoomRenderOptions): AgentHitBox[] {
  const {
    ctx,
    width,
    height,
    room,
    agents,
    preset,
    studioColour,
    frame,
    selectedAgentId,
    hoveredAgentId,
    theme = "light",
  } = opts;

  const dark = theme === "dark";
  ctx.imageSmoothingEnabled = false;
  const pal = getStylePalette(preset, room.style, dark);
  const accent = studioColour || pal.accent;
  const wallHeight = Math.max(66, Math.floor(height * 0.28));

  // 1. Back wall
  ctx.fillStyle = pal.wall;
  ctx.fillRect(0, 0, width, wallHeight);
  drawBackWallDecor(
    ctx,
    width,
    wallHeight,
    room.style,
    accent,
    pal.trim,
    frame,
    dark
  );

  // 2. Checkered / plank pixel floor
  const tileSize = 24;
  for (let ty = wallHeight; ty < height; ty += tileSize) {
    for (let tx = 0; tx < width; tx += tileSize) {
      const col = Math.floor(tx / tileSize);
      const row = Math.floor((ty - wallHeight) / tileSize);
      const isAlt =
        room.style === "desk-loft" ? row % 2 === 1 : (col + row) % 2 === 1;
      ctx.fillStyle = isAlt ? pal.floorDark : pal.floorLight;
      ctx.fillRect(tx, ty, tileSize, tileSize);
    }
  }

  // Subtle ambient rug in the center
  const rugW = Math.min(width - 96, 360);
  const rugH = Math.max(44, height - wallHeight - 68);
  const rugX = Math.floor((width - rugW) / 2);
  const rugY = wallHeight + 28;
  ctx.fillStyle = "rgba(24, 24, 23, 0.035)";
  ctx.fillRect(rugX, rugY, rugW, rugH);
  ctx.strokeStyle = "rgba(24, 24, 23, 0.07)";
  ctx.lineWidth = 2;
  ctx.strokeRect(rugX + 4, rugY + 4, rugW - 8, rugH - 8);

  // Corner potted plants
  drawPlant(ctx, 14, wallHeight - 10);
  drawPlant(ctx, width - 38, wallHeight - 10);

  const hitBoxes: AgentHitBox[] = [];

  if (agents.length === 0) {
    // Draw one inviting empty workstation in center
    const deskW = 104;
    const deskH = 30;
    const dx = Math.floor((width - deskW) / 2);
    const dy = wallHeight + Math.floor((height - wallHeight) * 0.42);
    drawDesk(ctx, dx, dy, deskW, deskH, pal.desk, pal.deskTop, accent, false, frame);

    ctx.font = '500 12px -apple-system, BlinkMacSystemFont, "Inter", sans-serif';
    ctx.textAlign = "center";
    ctx.fillStyle = dark ? "#a1a1aa" : "#5c5c58";
    ctx.fillText(
      "Room ready — connect or assign an agent to populate this desk",
      width / 2,
      dy + deskH + 30
    );
    return hitBoxes;
  }

  // Lay out workstations in 1 or 2 clean rows
  const maxCols = width < 520 ? 2 : agents.length <= 3 ? agents.length : Math.min(4, Math.ceil(agents.length / 2));
  const rows = Math.ceil(agents.length / maxCols);
  const usableW = width - 72;
  const usableH = height - wallHeight - 28;
  const cellW = usableW / Math.max(1, maxCols);
  const cellH = usableH / Math.max(1, rows);
  const pixelSize = rows > 1 ? 2.5 : 3;
  const spriteW = 16 * pixelSize;
  const spriteH = 22 * pixelSize;

  agents.forEach((agent, index) => {
    const row = Math.floor(index / maxCols);
    const col = index % maxCols;
    const rowCount =
      row === rows - 1 ? agents.length - row * maxCols : maxCols;
    const rowOffset = ((maxCols - rowCount) * cellW) / 2;

    const cx = Math.round(36 + rowOffset + col * cellW + cellW / 2);
    const cy = Math.round(wallHeight + 16 + row * cellH + cellH * 0.54);

    const deskW = Math.min(104, Math.floor(cellW - 22));
    const deskH = 24;
    const deskX = Math.round(cx - deskW / 2);
    const deskY = Math.round(cy + 8);

    const isSelected = agent.id === selectedAgentId;
    const isHovered = agent.id === hoveredAgentId;

    // Selection / hover highlight ring on floor
    if (isSelected || isHovered) {
      ctx.fillStyle = isSelected
        ? "rgba(36, 123, 80, 0.14)"
        : "rgba(24, 24, 23, 0.07)";
      drawRoundedPill(ctx, deskX - 10, cy - spriteH + 8, deskW + 20, spriteH + deskH + 22, 10);
      ctx.fill();
      if (isSelected) {
        ctx.strokeStyle = accent;
        ctx.lineWidth = 1.5;
        ctx.stroke();
      }
    }

    // Character stands/sits behind desk
    const charX = Math.round(cx - spriteW / 2);
    const charY = Math.round(deskY - spriteH + 16);

    drawPixelCharacter(ctx, {
      x: charX,
      y: charY,
      pixelSize,
      spec: agent.visualSpec,
      state: agent.state,
      frame,
      seed: index * 7,
      showStateBadge: true,
      showShadow: false,
    });

    // Desk in front of character
    drawDesk(
      ctx,
      deskX,
      deskY,
      deskW,
      deskH,
      pal.desk,
      pal.deskTop,
      agent.visualSpec.primaryColour || accent,
      agent.state === "working" || agent.state === "researching",
      frame + index * 3
    );

    // Nameplate & short status line beneath desk
    const labelY = deskY + deskH + 14;
    ctx.font = '600 11.5px -apple-system, BlinkMacSystemFont, "Inter", sans-serif';
    ctx.textAlign = "center";
    const nameText = agent.name.length > 18 ? `${agent.name.slice(0, 17)}…` : agent.name;
    const nameW = ctx.measureText(nameText).width + 14;
    ctx.fillStyle = isSelected
      ? dark
        ? "#f4f4f5"
        : "#1d1f20"
      : dark
        ? "rgba(21, 21, 24, 0.92)"
        : "rgba(255, 255, 255, 0.92)";
    drawRoundedPill(ctx, cx - nameW / 2, labelY - 11, nameW, 17, 6);
    ctx.fill();
    ctx.strokeStyle = isSelected
      ? dark
        ? "#f4f4f5"
        : "#1d1f20"
      : dark
        ? "rgba(244, 244, 245, 0.16)"
        : "rgba(24, 24, 23, 0.12)";
    ctx.lineWidth = 1;
    ctx.stroke();

    ctx.fillStyle = isSelected
      ? dark
        ? "#111113"
        : "#ffffff"
      : dark
        ? "#f4f4f5"
        : "#181817";
    ctx.fillText(nameText, cx, labelY + 1);

    const statusText = (agent.statusLine || agent.state || "").trim();
    if (statusText) {
      ctx.font = '500 10.5px -apple-system, BlinkMacSystemFont, "Inter", sans-serif';
      const clipped =
        statusText.length > 26 ? `${statusText.slice(0, 25)}…` : statusText;
      ctx.fillStyle = dark ? "#a1a1aa" : "#5c5c58";
      ctx.fillText(clipped, cx, labelY + 16);
    }

    hitBoxes.push({
      agent,
      x: deskX - 10,
      y: charY - 14,
      width: deskW + 20,
      height: spriteH + deskH + 34,
    });
  });

  return hitBoxes;
}
