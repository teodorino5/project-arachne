import { CharacterVisualSpec } from "../types";

export const DEFAULT_VISUAL_SPEC: CharacterVisualSpec = {
  body: "hoodie",
  primaryColour: "#247b50",
  secondaryColour: "#e5e5e1",
  skinTone: "#f1c27d",
  hairStyle: "short",
  hairColour: "#2c221e",
  accessory: "none",
  prop: "laptop",
};

function safeHex(input: string | undefined, fallback: string): string {
  if (!input) return fallback;
  const trimmed = input.trim();
  if (/^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.test(trimmed)) {
    return trimmed;
  }
  return fallback;
}

function shadeHex(hex: string, factor: number): string {
  let clean = hex.replace("#", "");
  if (clean.length === 3) {
    clean = clean
      .split("")
      .map((c) => c + c)
      .join("");
  }
  const num = parseInt(clean, 16);
  if (Number.isNaN(num)) return hex;
  const r = Math.min(255, Math.max(0, Math.round(((num >> 16) & 255) * factor)));
  const g = Math.min(255, Math.max(0, Math.round(((num >> 8) & 255) * factor)));
  const b = Math.min(255, Math.max(0, Math.round((num & 255) * factor)));
  return `#${((1 << 24) + (r << 16) + (g << 8) + b).toString(16).slice(1)}`;
}

function pxRect(
  ctx: CanvasRenderingContext2D,
  ox: number,
  oy: number,
  px: number,
  gx: number,
  gy: number,
  gw: number,
  gh: number,
  color: string
) {
  ctx.fillStyle = color;
  ctx.fillRect(
    Math.round(ox + gx * px),
    Math.round(oy + gy * px),
    Math.round(gw * px),
    Math.round(gh * px)
  );
}

export interface DrawCharacterOptions {
  /** Top-left x in canvas CSS pixels */
  x: number;
  /** Top-left y in canvas CSS pixels */
  y: number;
  /** Size of one logical pixel (e.g., 2 or 3) */
  pixelSize: number;
  /** Visual spec from agent JSON */
  spec: CharacterVisualSpec;
  /** Current agent state */
  state: string;
  /** Integer animation frame tick */
  frame: number;
  /** Deterministic seed offset so characters don't animate in lockstep */
  seed?: number;
  /** Whether to draw the floating state indicator badge */
  showStateBadge?: boolean;
  /** Whether to draw shadow beneath feet */
  showShadow?: boolean;
}

/**
 * Draws a 16x22 logical-pixel character sprite onto a 2D Canvas.
 * Total rendered dimensions: (16 * pixelSize) x (22 * pixelSize).
 */
export function drawPixelCharacter(
  ctx: CanvasRenderingContext2D,
  opts: DrawCharacterOptions
) {
  const {
    x,
    y,
    pixelSize: px,
    spec: rawSpec,
    state,
    frame,
    seed = 0,
    showStateBadge = true,
    showShadow = true,
  } = opts;

  const spec = { ...DEFAULT_VISUAL_SPEC, ...rawSpec };
  const primary = safeHex(spec.primaryColour, DEFAULT_VISUAL_SPEC.primaryColour);
  const primaryDark = shadeHex(primary, 0.78);
  const secondary = safeHex(
    spec.secondaryColour,
    DEFAULT_VISUAL_SPEC.secondaryColour
  );
  const skin = safeHex(spec.skinTone, DEFAULT_VISUAL_SPEC.skinTone);
  const skinShadow = shadeHex(skin, 0.86);
  const hair = safeHex(spec.hairColour, DEFAULT_VISUAL_SPEC.hairColour);
  const hairHighlight = shadeHex(hair, 1.25);

  const f = frame + seed;
  const normalizedState = (state || "idle").toLowerCase();

  // Compute subtle state-driven offsets (logical pixels)
  let bobY = 0;
  let headX = 0;
  let leftArmY = 0;
  let rightArmY = 0;
  let blink = false;

  if (normalizedState === "working") {
    bobY = f % 6 < 3 ? 0 : 0.4;
    leftArmY = f % 4 < 2 ? -1 : 0;
    rightArmY = f % 4 < 2 ? 0 : -1;
    blink = f % 28 === 0;
  } else if (normalizedState === "researching") {
    bobY = Math.floor(f / 6) % 2 === 0 ? 0 : -0.35;
    headX = Math.floor(f / 8) % 3 === 1 ? 0.5 : Math.floor(f / 8) % 3 === 2 ? -0.5 : 0;
    rightArmY = -1;
    blink = f % 24 === 0;
  } else if (normalizedState === "blocked") {
    bobY = f % 4 < 2 ? -0.5 : 0;
    headX = f % 6 === 0 ? -0.4 : f % 6 === 3 ? 0.4 : 0;
    leftArmY = -2;
    rightArmY = -2;
  } else if (normalizedState === "done") {
    bobY = f % 8 < 3 ? -1 : 0;
    leftArmY = f % 8 < 3 ? -2 : -1;
    rightArmY = f % 8 < 3 ? -2 : -1;
  } else {
    // idle
    bobY = Math.floor(f / 10) % 2 === 0 ? 0 : 0.35;
    blink = f % 22 === 0 || f % 22 === 1;
  }

  // Ground shadow
  if (showShadow) {
    pxRect(ctx, x, y, px, 3, 20, 10, 2, "rgba(24, 24, 23, 0.14)");
  }

  const oy = y + bobY * px;
  const hox = x + headX * px;

  // Legs & shoes (rows 16..20)
  const pantsColor =
    spec.body === "labcoat" ? "#475569" : "#2f3337";
  pxRect(ctx, x, oy, px, 5, 16, 2.5, 3, pantsColor);
  pxRect(ctx, x, oy, px, 8.5, 16, 2.5, 3, pantsColor);
  // Shoes
  pxRect(ctx, x, oy, px, 4.5, 19, 3, 1.5, "#1c1d1f");
  pxRect(ctx, x, oy, px, 8.5, 19, 3, 1.5, "#1c1d1f");

  // Torso (rows 10..16)
  const bodyStyle = (spec.body || "hoodie").toLowerCase();
  if (bodyStyle === "blazer" || bodyStyle === "jacket") {
    pxRect(ctx, x, oy, px, 4, 10, 8, 6, primary);
    pxRect(ctx, x, oy, px, 6.5, 10, 3, 5, secondary); // inner shirt
    pxRect(ctx, x, oy, px, 4, 15, 8, 1, primaryDark);
  } else if (bodyStyle === "labcoat") {
    pxRect(ctx, x, oy, px, 4, 10, 8, 7, "#f8fafc");
    pxRect(ctx, x, oy, px, 6.5, 10, 3, 5, primary); // inner shirt
    pxRect(ctx, x, oy, px, 4, 16, 8, 1, "#cbd5e1");
  } else if (bodyStyle === "kimono") {
    pxRect(ctx, x, oy, px, 4, 10, 8, 6.5, primary);
    pxRect(ctx, x, oy, px, 4, 13.5, 8, 1.5, secondary); // obi sash
    pxRect(ctx, x, oy, px, 6, 10, 4, 2, secondary);
  } else if (bodyStyle === "sweater") {
    pxRect(ctx, x, oy, px, 4, 10, 8, 6, primary);
    pxRect(ctx, x, oy, px, 4, 12, 8, 1.2, secondary); // stripe
    pxRect(ctx, x, oy, px, 4, 15, 8, 1, primaryDark);
  } else {
    // hoodie / tshirt default
    pxRect(ctx, x, oy, px, 4, 10, 8, 6, primary);
    pxRect(ctx, x, oy, px, 5.5, 10, 5, 1.2, primaryDark); // hood collar
    pxRect(ctx, x, oy, px, 6, 13, 4, 2, primaryDark); // front pocket
    pxRect(ctx, x, oy, px, 6.6, 11.2, 0.7, 1.6, secondary); // drawstring L
    pxRect(ctx, x, oy, px, 8.7, 11.2, 0.7, 1.6, secondary); // drawstring R
  }

  // Arms & hands
  const sleeveColor = bodyStyle === "labcoat" ? "#f1f5f9" : primaryDark;
  pxRect(ctx, x, oy + leftArmY * px, px, 2.5, 10.5, 1.5, 4, sleeveColor);
  pxRect(ctx, x, oy + leftArmY * px, px, 2.5, 14.2, 1.5, 1.4, skin);

  pxRect(ctx, x, oy + rightArmY * px, px, 12, 10.5, 1.5, 4, sleeveColor);
  pxRect(ctx, x, oy + rightArmY * px, px, 12, 14.2, 1.5, 1.4, skin);

  // Neck
  pxRect(ctx, hox, oy, px, 6.5, 9, 3, 1.2, skinShadow);

  // Head (rows 3..9)
  pxRect(ctx, hox, oy, px, 4.5, 3.5, 7, 6, skin);
  pxRect(ctx, hox, oy, px, 4.5, 8.5, 7, 1, skinShadow);

  // Hair
  const hairStyle = (spec.hairStyle || "short").toLowerCase();
  if (hairStyle !== "bald") {
    // Base crown
    pxRect(ctx, hox, oy, px, 4, 2, 8, 2.5, hair);
    pxRect(ctx, hox, oy, px, 5, 2, 3, 0.8, hairHighlight);

    if (hairStyle === "long") {
      pxRect(ctx, hox, oy, px, 3.5, 3.5, 1.3, 7, hair);
      pxRect(ctx, hox, oy, px, 11.2, 3.5, 1.3, 7, hair);
    } else if (hairStyle === "bob") {
      pxRect(ctx, hox, oy, px, 3.6, 3.5, 1.2, 5, hair);
      pxRect(ctx, hox, oy, px, 11.2, 3.5, 1.2, 5, hair);
    } else if (hairStyle === "curly") {
      pxRect(ctx, hox, oy, px, 3.2, 1.8, 9.6, 2.8, hair);
      pxRect(ctx, hox, oy, px, 3.2, 4, 1.4, 3, hair);
      pxRect(ctx, hox, oy, px, 11.4, 4, 1.4, 3, hair);
    } else if (hairStyle === "spiky") {
      pxRect(ctx, hox, oy, px, 4.5, 1, 1.5, 1.5, hair);
      pxRect(ctx, hox, oy, px, 7.2, 0.6, 1.6, 1.8, hair);
      pxRect(ctx, hox, oy, px, 10, 1.1, 1.5, 1.4, hair);
      pxRect(ctx, hox, oy, px, 4, 3.5, 0.9, 2.2, hair);
      pxRect(ctx, hox, oy, px, 11.1, 3.5, 0.9, 2.2, hair);
    } else if (hairStyle === "bun") {
      pxRect(ctx, hox, oy, px, 6.2, 0.6, 3.6, 1.8, hair);
      pxRect(ctx, hox, oy, px, 4, 3.5, 0.9, 2.4, hair);
      pxRect(ctx, hox, oy, px, 11.1, 3.5, 0.9, 2.4, hair);
    } else if (hairStyle === "ponytail") {
      pxRect(ctx, hox, oy, px, 11.5, 3, 2, 4.5, hair);
      pxRect(ctx, hox, oy, px, 4, 3.5, 0.9, 2.2, hair);
    } else {
      // short
      pxRect(ctx, hox, oy, px, 4, 3.5, 0.9, 2.2, hair);
      pxRect(ctx, hox, oy, px, 11.1, 3.5, 0.9, 2.2, hair);
    }
  }

  // Eyes & expression
  if (blink) {
    pxRect(ctx, hox, oy, px, 5.7, 6.4, 1.4, 0.5, "#1f2328");
    pxRect(ctx, hox, oy, px, 8.9, 6.4, 1.4, 0.5, "#1f2328");
  } else {
    pxRect(ctx, hox, oy, px, 5.9, 5.8, 1.1, 1.3, "#1f2328");
    pxRect(ctx, hox, oy, px, 9.0, 5.8, 1.1, 1.3, "#1f2328");
    // Subtle cheek blush
    pxRect(ctx, hox, oy, px, 5.1, 7.2, 0.9, 0.6, "rgba(217, 119, 119, 0.35)");
    pxRect(ctx, hox, oy, px, 10.0, 7.2, 0.9, 0.6, "rgba(217, 119, 119, 0.35)");
  }

  // Mouth
  if (normalizedState === "done") {
    pxRect(ctx, hox, oy, px, 7, 7.8, 2, 0.7, "#7c2d12");
  } else if (normalizedState === "blocked") {
    pxRect(ctx, hox, oy, px, 7.2, 7.8, 1.6, 0.9, "#7c2d12");
  } else {
    pxRect(ctx, hox, oy, px, 7.3, 8.0, 1.4, 0.5, shadeHex(skin, 0.68));
  }

  // Accessories
  const acc = (spec.accessory || "none").toLowerCase();
  if (acc === "glasses") {
    pxRect(ctx, hox, oy, px, 5.3, 5.5, 2.3, 1.8, "rgba(30, 41, 59, 0.85)");
    pxRect(ctx, hox, oy, px, 8.4, 5.5, 2.3, 1.8, "rgba(30, 41, 59, 0.85)");
    pxRect(ctx, hox, oy, px, 5.7, 5.9, 1.5, 1.0, "rgba(224, 242, 254, 0.65)");
    pxRect(ctx, hox, oy, px, 8.8, 5.9, 1.5, 1.0, "rgba(224, 242, 254, 0.65)");
    pxRect(ctx, hox, oy, px, 7.6, 6.1, 0.8, 0.5, "#1e293b");
  } else if (acc === "headphones") {
    pxRect(ctx, hox, oy, px, 3.8, 1.5, 8.4, 0.9, "#334155");
    pxRect(ctx, hox, oy, px, 3.2, 4.5, 1.2, 3, "#1e293b");
    pxRect(ctx, hox, oy, px, 11.6, 4.5, 1.2, 3, "#1e293b");
    pxRect(ctx, hox, oy, px, 3.4, 5.1, 0.7, 1.8, secondary);
    pxRect(ctx, hox, oy, px, 11.9, 5.1, 0.7, 1.8, secondary);
  } else if (acc === "beanie") {
    pxRect(ctx, hox, oy, px, 4, 1.4, 8, 2.2, secondary);
    pxRect(ctx, hox, oy, px, 3.8, 3.2, 8.4, 1, shadeHex(secondary, 0.85));
  } else if (acc === "cap") {
    pxRect(ctx, hox, oy, px, 4, 1.6, 8, 2, secondary);
    pxRect(ctx, hox, oy, px, 4, 3.2, 9.8, 0.9, shadeHex(secondary, 0.82));
  } else if (acc === "beret") {
    pxRect(ctx, hox, oy, px, 3.4, 1.4, 9, 2, "#9f1239");
    pxRect(ctx, hox, oy, px, 7.5, 0.8, 1, 0.8, "#881337");
  } else if (acc === "visor") {
    pxRect(ctx, hox, oy, px, 4.8, 5.5, 6.4, 1.6, "#0ea5e9");
    pxRect(ctx, hox, oy, px, 5.4, 5.8, 2.2, 0.6, "#bae6fd");
  } else if (acc === "scarf") {
    pxRect(ctx, x, oy, px, 4.2, 9.6, 7.6, 1.5, secondary);
    pxRect(ctx, x, oy, px, 9.5, 11, 1.6, 2.5, shadeHex(secondary, 0.9));
  } else if (acc === "bowtie") {
    pxRect(ctx, x, oy, px, 6.6, 10.2, 2.8, 1.1, "#be123c");
    pxRect(ctx, x, oy, px, 7.6, 10.4, 0.8, 0.7, "#881337");
  }

  // Hand-held prop
  const prop = (spec.prop || "none").toLowerCase();
  if (prop === "coffee") {
    pxRect(ctx, x, oy + rightArmY * px, px, 12.6, 13.5, 2.1, 2.2, "#ffffff");
    pxRect(ctx, x, oy + rightArmY * px, px, 12.8, 14.1, 1.7, 0.8, "#92400e");
    // Steam
    if (f % 6 < 3) {
      pxRect(ctx, x, oy + rightArmY * px, px, 13.2, 12.2, 0.5, 0.9, "rgba(148,163,184,0.7)");
    } else {
      pxRect(ctx, x, oy + rightArmY * px, px, 13.7, 11.9, 0.5, 0.9, "rgba(148,163,184,0.7)");
    }
  } else if (prop === "book" || prop === "clipboard") {
    pxRect(ctx, x, oy + rightArmY * px, px, 12.2, 12.8, 2.6, 3.0, "#b45309");
    pxRect(ctx, x, oy + rightArmY * px, px, 12.6, 13.2, 1.8, 2.2, "#fef3c7");
  } else if (prop === "tablet") {
    pxRect(ctx, x, oy + rightArmY * px, px, 12.2, 12.6, 2.5, 3.2, "#334155");
    pxRect(
      ctx,
      x,
      oy + rightArmY * px,
      px,
      12.5,
      13.0,
      1.9,
      2.3,
      normalizedState === "working" && f % 4 < 2 ? "#bae6fd" : "#7dd3fc"
    );
  } else if (prop === "gamepad") {
    pxRect(ctx, x, oy + rightArmY * px, px, 11.6, 13.6, 3.2, 1.8, "#1e293b");
    pxRect(ctx, x, oy + rightArmY * px, px, 12.1, 14.1, 0.6, 0.6, "#38bdf8");
    pxRect(ctx, x, oy + rightArmY * px, px, 13.9, 14.1, 0.6, 0.6, "#f43f5e");
  } else if (prop === "camera") {
    pxRect(ctx, x, oy + rightArmY * px, px, 12.0, 13.3, 3.0, 2.1, "#1f2937");
    pxRect(ctx, x, oy + rightArmY * px, px, 13.0, 13.8, 1.1, 1.1, "#38bdf8");
  } else if (prop === "magnifying-glass") {
    pxRect(ctx, x, oy + rightArmY * px, px, 12.4, 12.0, 2.2, 2.2, "#475569");
    pxRect(ctx, x, oy + rightArmY * px, px, 12.8, 12.4, 1.4, 1.4, "#e0f2fe");
    pxRect(ctx, x, oy + rightArmY * px, px, 12.1, 14.1, 0.8, 1.6, "#78350f");
  } else if (prop === "pen") {
    pxRect(ctx, x, oy + rightArmY * px, px, 12.8, 12.2, 0.7, 3.4, "#2563eb");
    pxRect(ctx, x, oy + rightArmY * px, px, 12.8, 15.2, 0.7, 0.7, "#fde047");
  } else if (prop === "laptop") {
    // Mini handheld laptop / desk laptop accent when not at desk
    pxRect(ctx, x, oy + leftArmY * px, px, 11.8, 13.6, 3.2, 2.0, "#64748b");
    pxRect(ctx, x, oy + leftArmY * px, px, 12.1, 13.9, 2.6, 1.3, "#e0f2fe");
  }

  // Floating state indicator above head
  if (showStateBadge) {
    drawStateIndicator(ctx, hox, oy - 3.2 * px, px, normalizedState, f);
  }
}

function drawStateIndicator(
  ctx: CanvasRenderingContext2D,
  ox: number,
  oy: number,
  px: number,
  state: string,
  f: number
) {
  const floatY = (Math.floor(f / 4) % 2) * 0.4 * px;
  const by = oy - floatY;

  if (state === "blocked") {
    // Red/amber alert badge with "!"
    pxRect(ctx, ox, by, px, 5.5, 0, 5, 4, "#dc2626");
    pxRect(ctx, ox, by, px, 7.6, 0.6, 0.8, 1.8, "#ffffff");
    pxRect(ctx, ox, by, px, 7.6, 2.8, 0.8, 0.7, "#ffffff");
  } else if (state === "done") {
    // Green check badge
    pxRect(ctx, ox, by, px, 5.5, 0, 5, 4, "#16a34a");
    pxRect(ctx, ox, by, px, 6.5, 2.1, 0.8, 0.8, "#ffffff");
    pxRect(ctx, ox, by, px, 7.2, 2.6, 0.8, 0.8, "#ffffff");
    pxRect(ctx, ox, by, px, 8.0, 1.7, 0.8, 1.0, "#ffffff");
    pxRect(ctx, ox, by, px, 8.7, 1.0, 0.8, 0.9, "#ffffff");
  } else if (state === "researching") {
    // Cobalt thinking dots
    pxRect(ctx, ox, by, px, 4.8, 0.5, 6.4, 3.2, "#eff6ff");
    pxRect(ctx, ox, by, px, 4.8, 0.5, 6.4, 0.4, "#93c5fd");
    pxRect(ctx, ox, by, px, 4.8, 3.3, 6.4, 0.4, "#93c5fd");
    const activeDot = Math.floor(f / 3) % 3;
    for (let i = 0; i < 3; i++) {
      pxRect(
        ctx,
        ox,
        by,
        px,
        5.8 + i * 1.8,
        1.7,
        0.9,
        0.9,
        i === activeDot ? "#2563eb" : "#93c5fd"
      );
    }
  } else if (state === "working") {
    // Subtle green activity pulse bar
    pxRect(ctx, ox, by, px, 5.5, 1, 5, 2.2, "#dcfce7");
    const barW = 1.2 + ((f % 6) / 6) * 3.2;
    pxRect(ctx, ox, by, px, 6.0, 1.6, barW, 1.0, "#247b50");
  }
}
