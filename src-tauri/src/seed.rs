use crate::activity;
use crate::agents::generate_token;
use crate::models::{
    ActivityActor, Agent, CanvasBoard, CanvasCard, CanvasEdge, CharacterVisualSpec, ChecklistDoc,
    ChecklistItem, Room, SeedResult, ShowcaseIndex, ShowcaseItem, Studio,
};
use crate::workspace::{
    ensure_workspace_initialized, now_iso, workspace_write_lock, write_json_atomic,
    write_text_atomic,
};
use std::fs;
use std::path::Path;

struct SeedRoomSpec<'a> {
    id: &'a str,
    name: &'a str,
    description: &'a str,
    style: &'a str,
}

struct SeedAgentSpec<'a> {
    id: &'a str,
    name: &'a str,
    client_type: &'a str,
    role: &'a str,
    room_id: &'a str,
    state: &'a str,
    status_line: &'a str,
    skills: &'a [&'a str],
    visual: CharacterVisualSpec,
}

struct SeedStudioSpec<'a> {
    id: &'a str,
    name: &'a str,
    icon: &'a str,
    colour: &'a str,
    toolbelt: &'a [&'a str],
    checklist: &'a [&'a str],
    brain_note: &'a str,
    showcase_title: &'a str,
    showcase_summary: &'a str,
    canvas_room_id: &'a str,
    canvas_card_title: &'a str,
    canvas_card_text: &'a str,
    rooms: Vec<SeedRoomSpec<'a>>,
    agents: Vec<SeedAgentSpec<'a>>,
}

fn spec_char(
    body: &str,
    primary: &str,
    secondary: &str,
    skin: &str,
    hair_style: &str,
    hair_colour: &str,
    accessory: &str,
    prop: &str,
) -> CharacterVisualSpec {
    CharacterVisualSpec {
        body: body.to_string(),
        primary_colour: primary.to_string(),
        secondary_colour: secondary.to_string(),
        skin_tone: skin.to_string(),
        hair_style: hair_style.to_string(),
        hair_colour: hair_colour.to_string(),
        accessory: accessory.to_string(),
        prop: prop.to_string(),
    }
}

fn default_seed_specs() -> Vec<SeedStudioSpec<'static>> {
    vec![
        SeedStudioSpec {
            id: "kdp",
            name: "KDP",
            icon: "book",
            colour: "#247b50",
            toolbelt: &[
                "Amazon Autocomplete & BSR Comps",
                "KDP Print Cost/Royalty Calculator",
                "Canva & Interior Renderer",
                "AI Content Disclosure Checklist",
                "Sales & KU Tracker",
            ],
            checklist: &[
                "Fix She Never Left the House ch. 6–7 continuity & timeline",
                "Release Paperback + Kindle editions",
                "Draft & QA 3 new fictional true-crime titles",
                "Verify AI-generated content disclosures before setup",
                "Review 30–60 day sales & KU reads",
            ],
            brain_note: "# KDP Publishing Studio\n\n## Mission\nGrow from 6 live titles to 30–50 high-craft books across validated niches, starting with 3–5 fictional true-crime titles alongside *She Never Left the House*.\n\n## Operating Rules\n- Audit Amazon autocomplete and BSR comps before outlining.\n- Run continuity and timeline QA on every chapter before formatting.\n- Complete AI-generated content disclosures prior to KDP upload.\n",
            showcase_title: "She Never Left the House — Edition Tracker",
            showcase_summary: "Active flagship title: ch. 6–7 continuity pass + Paperback & Kindle launch checklist.",
            canvas_room_id: "editorial-qa",
            canvas_card_title: "Ch. 6–7 Timeline Audit",
            canvas_card_text: "Verify character dates, house floorplan references, and chapter transitions before final Paperback + Kindle export.",
            rooms: vec![
                SeedRoomSpec {
                    id: "niche-research",
                    name: "Niche & Comps",
                    description: "Amazon autocomplete, BSR comps, and fictional true-crime demand research.",
                    style: "research-lab",
                },
                SeedRoomSpec {
                    id: "editorial-qa",
                    name: "Manuscript & Continuity QA",
                    description: "Chapter continuity, timeline audits, and editorial quality passes.",
                    style: "desk-loft",
                },
                SeedRoomSpec {
                    id: "formatting-publishing",
                    name: "Covers, Formats & KDP Ops",
                    description: "Paperback/Kindle interiors, covers, AI disclosure, and KDP publishing ops.",
                    style: "atelier",
                },
            ],
            agents: vec![
                SeedAgentSpec {
                    id: "kdp-scout",
                    name: "KDP Scout",
                    client_type: "claude-chat",
                    role: "Niche Researcher",
                    room_id: "niche-research",
                    state: "researching",
                    status_line: "Auditing fictional true-crime BSR comps",
                    skills: &["niche-research", "bsr-comps", "keyword-mining"],
                    visual: spec_char("jacket", "#247b50", "#e5e5e1", "#f1c27d", "short", "#2c221e", "glasses", "book"),
                },
                SeedAgentSpec {
                    id: "kdp-editor",
                    name: "KDP Editor",
                    client_type: "claude-chat",
                    role: "Editorial QA",
                    room_id: "editorial-qa",
                    state: "working",
                    status_line: "Checking She Never Left the House ch. 6–7 timeline",
                    skills: &["continuity-qa", "line-editing", "timeline-audit"],
                    visual: spec_char("suit", "#1f5f42", "#f5f2eb", "#e0ac69", "bob", "#4a3728", "glasses", "coffee"),
                },
                SeedAgentSpec {
                    id: "kdp-publisher",
                    name: "KDP Publisher",
                    client_type: "claude-chat",
                    role: "KDP Ops",
                    room_id: "formatting-publishing",
                    state: "idle",
                    status_line: "Ready for Paperback + Kindle export",
                    skills: &["interior-formatting", "kdp-ops", "ai-disclosure"],
                    visual: spec_char("hoodie", "#0f766e", "#e5e5e1", "#c68642", "ponytail", "#1f1b18", "none", "laptop"),
                },
            ],
        },
        SeedStudioSpec {
            id: "roblox-games",
            name: "Roblox Games",
            icon: "gamepad",
            colour: "#2563eb",
            toolbelt: &[
                "Roblox Studio MCP (execute_luau, multi_edit, screen_capture)",
                "Open Cloud Asset Upload + Decal->Image ID Converter",
                "PIL Sprite Sheet Packer (<=1024x1024)",
                "Deterministic Combat Simulator",
                "Roblox Success Playbook",
            ],
            checklist: &[
                "Run seeded execute_luau balance sims for Zones 1–5",
                "Pack & wire remaining sprite sheets (<=1024px)",
                "Verify 360x640 phone UI & DataStore persistence",
                "Test Gem Shop ProcessReceipt & Arena snapshots",
                "Complete pre-launch ship checklist (thumbnails, analytics, ad plan)",
            ],
            brain_note: "# Roblox Games Studio\n\n## Active Portfolio\n*Anime Ascension*, *Ascension Cards*, *Riftbreaker Trials*, *Beacon Breakwater*, and *Last Lantern*.\n\n## Engineering & Launch Standards\n- Keep sprite sheets packed at <=1024x1024 via PIL packer.\n- Validate 360x640 phone layouts and DataStore persistence before every playtest.\n- Run deterministic Zones 1–5 balance sims via `execute_luau`.\n",
            showcase_title: "Zones 1–5 Deterministic Balance Snapshot",
            showcase_summary: "Baseline progression curves and ProcessReceipt verification for active Roblox titles.",
            canvas_room_id: "design-balance",
            canvas_card_title: "Zones 1–5 Sim Targets",
            canvas_card_text: "Track DPS curve, drop rates, and Arena snapshot parity across Anime Ascension and Ascension Cards.",
            rooms: vec![
                SeedRoomSpec {
                    id: "design-balance",
                    name: "Design, Config & Balance Sims",
                    description: "Zones 1–5 economy, deterministic combat sims, and progression tuning.",
                    style: "war-room",
                },
                SeedRoomSpec {
                    id: "studio-engineering",
                    name: "Luau Services & UIKit",
                    description: "Luau services, DataStore persistence, ProcessReceipt, and 360x640 phone UI.",
                    style: "pixel-office",
                },
                SeedRoomSpec {
                    id: "art-pipeline",
                    name: "GPT Art Batches & Sprite Sheets",
                    description: "Open Cloud asset uploads, Decal-to-Image conversion, and <=1024px sprite sheets.",
                    style: "atelier",
                },
                SeedRoomSpec {
                    id: "release-qa",
                    name: "Playtest & Launch",
                    description: "Pre-launch ship checklist, Arena snapshots, thumbnails, analytics, and ad plan.",
                    style: "research-lab",
                },
            ],
            agents: vec![
                SeedAgentSpec {
                    id: "roblox-architect",
                    name: "Roblox Architect",
                    client_type: "claude-chat",
                    role: "Luau Systems",
                    room_id: "studio-engineering",
                    state: "working",
                    status_line: "Hardening DataStore & ProcessReceipt handlers",
                    skills: &["luau", "datastore", "uikit"],
                    visual: spec_char("hoodie", "#2563eb", "#dbeafe", "#f1c27d", "spiky", "#1e293b", "headphones", "laptop"),
                },
                SeedAgentSpec {
                    id: "roblox-codex-impl",
                    name: "Codex Builder",
                    client_type: "codex",
                    role: "Luau & ProcessReceipt Impl",
                    room_id: "studio-engineering",
                    state: "working",
                    status_line: "Implementing ProcessReceipt idempotency guard",
                    skills: &["luau", "process-receipt", "unit-tests"],
                    visual: spec_char("jacket", "#0f766e", "#ccfbf1", "#e0ac69", "short", "#111827", "glasses", "laptop"),
                },
                SeedAgentSpec {
                    id: "roblox-balancer",
                    name: "Roblox Balancer",
                    client_type: "claude-chat",
                    role: "Economy & Sims",
                    room_id: "design-balance",
                    state: "researching",
                    status_line: "Running seeded Zones 1–5 combat sims",
                    skills: &["combat-sim", "economy-tuning", "execute-luau"],
                    visual: spec_char("suit", "#1d4ed8", "#e5e5e1", "#e0ac69", "short", "#3b2f2f", "glasses", "tablet"),
                },
                SeedAgentSpec {
                    id: "roblox-art-ops",
                    name: "Roblox Art Ops",
                    client_type: "claude-chat",
                    role: "Asset Pipeline",
                    room_id: "art-pipeline",
                    state: "working",
                    status_line: "Packing <=1024px sprite sheets for Open Cloud",
                    skills: &["sprite-packing", "open-cloud", "decal-conversion"],
                    visual: spec_char("apron", "#3b82f6", "#f8fafc", "#8d5524", "ponytail", "#111827", "cap", "stylus"),
                },
                SeedAgentSpec {
                    id: "roblox-qa",
                    name: "Roblox QA",
                    client_type: "claude-chat",
                    role: "Playtest & Release",
                    room_id: "release-qa",
                    state: "done",
                    status_line: "Verified 360x640 phone UI layout pass",
                    skills: &["playtest", "mobile-qa", "launch-ops"],
                    visual: spec_char("jacket", "#0284c7", "#e5e5e1", "#f1c27d", "bob", "#4a3728", "none", "gamepad"),
                },
            ],
        },
        SeedStudioSpec {
            id: "anime-short-form-studio",
            name: "Anime Short Form Studio",
            icon: "film",
            colour: "#be123c",
            toolbelt: &[
                "Remotion + 2D/3D Scene Kit",
                "Kokoro ONNX TTS (am_puck / am_fenrir)",
                "ffprobe + short_qa.py (frame & -14 LUFS check)",
                "YouTube Data API Scheduler",
                "30-Short No-Repeat Queue",
            ],
            checklist: &[
                "Select next hook with dramatic frame-0 visual",
                "Generate Kokoro voiceover & verify caption sync",
                "Render 1080x1920 30fps Short & inspect short_qa.py stills",
                "Confirm -14 LUFS loudness & guidelines-safe original art",
                "Schedule upload to Prague release slot",
            ],
            brain_note: "# Anime Short Form Studio\n\n## Pipeline\nAutomated vertical 1080x1920 30fps Short-form animation pipeline using Remotion + Scene Kit + Kokoro ONNX TTS across *Clip Lab Science* and *Flatli Media*.\n\n## Quality & Safety Guardrails\n- 100% original animated visuals to avoid anime-edit copyright/guideline flags.\n- Every Short passes `short_qa.py` frame still inspection and `-14 LUFS` loudness check.\n- Draw topics from the 30-Short No-Repeat Queue with a dramatic frame-0 hook.\n",
            showcase_title: "1080x1920 Remotion + Kokoro Pipeline Spec",
            showcase_summary: "Original scene-kit vertical Shorts with -14 LUFS audio and Prague release cadence.",
            canvas_room_id: "scripts-hooks",
            canvas_card_title: "Frame-0 Hook Formula",
            canvas_card_text: "Open on high-contrast original motion at t=0.0s, lock caption sync to Kokoro am_puck / am_fenrir, inspect stills via short_qa.py.",
            rooms: vec![
                SeedRoomSpec {
                    id: "scripts-hooks",
                    name: "No-Repeat Queue & Hooks",
                    description: "30-Short no-repeat queue and dramatic frame-0 visual hooks.",
                    style: "desk-loft",
                },
                SeedRoomSpec {
                    id: "animation-render",
                    name: "Remotion & Scene Kit",
                    description: "1080x1920 30fps original animated visuals in Remotion + Scene Kit.",
                    style: "screening-room",
                },
                SeedRoomSpec {
                    id: "voice-audio",
                    name: "Kokoro TTS & Mix",
                    description: "Kokoro ONNX voiceovers (am_puck / am_fenrir), caption sync, and -14 LUFS mix.",
                    style: "atelier",
                },
                SeedRoomSpec {
                    id: "qa-publishing",
                    name: "Frame QA & Scheduling",
                    description: "short_qa.py still inspection, guidelines check, and Prague release slots.",
                    style: "war-room",
                },
            ],
            agents: vec![
                SeedAgentSpec {
                    id: "shorts-writer",
                    name: "Shorts Writer",
                    client_type: "claude-chat",
                    role: "Hook & Script",
                    room_id: "scripts-hooks",
                    state: "working",
                    status_line: "Drafting frame-0 hook from 30-Short queue",
                    skills: &["hooks", "short-scripts", "no-repeat-queue"],
                    visual: spec_char("tunic", "#be123c", "#ffe4e6", "#f1c27d", "bob", "#1f1b18", "glasses", "book"),
                },
                SeedAgentSpec {
                    id: "shorts-director",
                    name: "Shorts Director",
                    client_type: "claude-chat",
                    role: "Remotion Animator",
                    room_id: "animation-render",
                    state: "working",
                    status_line: "Rendering 1080x1920 original scene kit cut",
                    skills: &["remotion", "scene-kit", "animation"],
                    visual: spec_char("jacket", "#9f1239", "#f5f2eb", "#e0ac69", "spiky", "#2c221e", "cap", "camera"),
                },
                SeedAgentSpec {
                    id: "shorts-audio",
                    name: "Shorts Audio",
                    client_type: "claude-chat",
                    role: "Voice & SFX",
                    room_id: "voice-audio",
                    state: "researching",
                    status_line: "Tuning Kokoro am_puck mix to -14 LUFS",
                    skills: &["kokoro-tts", "lufs-mastering", "caption-sync"],
                    visual: spec_char("hoodie", "#e11d48", "#fff1f2", "#c68642", "short", "#111827", "headphones", "mic"),
                },
                SeedAgentSpec {
                    id: "shorts-qa",
                    name: "Shorts QA",
                    client_type: "claude-chat",
                    role: "QA & Scheduler",
                    room_id: "qa-publishing",
                    state: "idle",
                    status_line: "Queued for short_qa.py stills & Prague slot",
                    skills: &["short-qa", "ffprobe", "youtube-scheduler"],
                    visual: spec_char("suit", "#881337", "#e5e5e1", "#f1c27d", "ponytail", "#3b2f2f", "none", "laptop"),
                },
            ],
        },
    ]
}

pub fn generate_frame0_storyboard_svg() -> &'static str {
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 180" width="320" height="180">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#060b14"/>
      <stop offset="60%" stop-color="#0f1d36"/>
      <stop offset="100%" stop-color="#2a0a18"/>
    </linearGradient>
    <radialGradient id="glow" cx="50%" cy="46%" r="42%">
      <stop offset="0%" stop-color="#2dd4bf" stop-opacity="0.45"/>
      <stop offset="65%" stop-color="#be123c" stop-opacity="0.18"/>
      <stop offset="100%" stop-color="#060b14" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="320" height="180" fill="url(#bg)"/>
  <rect width="320" height="180" fill="url(#glow)"/>
  <g stroke="#2dd4bf" stroke-opacity="0.24" stroke-width="1" fill="none">
    <rect x="108" y="10" width="104" height="160" rx="6" stroke-dasharray="4 3"/>
    <line x1="0" y1="132" x2="320" y2="132"/>
    <circle cx="160" cy="78" r="36"/>
  </g>
  <path d="M132 132 L148 76 L160 52 L172 76 L188 132 Z" fill="#060b14" stroke="#2dd4bf" stroke-width="2"/>
  <circle cx="160" cy="48" r="11" fill="#060b14" stroke="#f59e0b" stroke-width="2"/>
  <path d="M40 44 L102 68 M280 44 L218 68 M30 104 L112 96 M290 104 L208 96" stroke="#be123c" stroke-width="2" stroke-linecap="round" opacity="0.8"/>
  <rect x="12" y="12" width="126" height="20" rx="4" fill="#0a1322" fill-opacity="0.85" stroke="#2dd4bf" stroke-opacity="0.5"/>
  <text x="20" y="26" fill="#2dd4bf" font-family="ui-monospace, monospace" font-size="9" font-weight="700">FRAME 00 · 1080×1920</text>
  <text x="160" y="160" text-anchor="middle" fill="#e6f1ff" font-family="system-ui, sans-serif" font-size="10" font-weight="600">ORIGINAL SCENE KIT HOOK</text>
</svg>"##
}

fn encode_gif_lzw_5bit(pixels: &[u8]) -> Vec<u8> {
    // min_code_size = 4 => Clear = 16, EOI = 17, 5-bit codes throughout by emitting Clear every 12 pixels
    let mut bit_buf: u32 = 0;
    let mut bit_count: u32 = 0;
    let mut packed: Vec<u8> = Vec::with_capacity(pixels.len());

    let mut push_code = |code: u32| {
        bit_buf |= (code & 0x1f) << bit_count;
        bit_count += 5;
        while bit_count >= 8 {
            packed.push((bit_buf & 0xff) as u8);
            bit_buf >>= 8;
            bit_count -= 8;
        }
    };

    push_code(16); // Clear
    for (idx, &px) in pixels.iter().enumerate() {
        push_code((px & 0x0f) as u32);
        if (idx + 1) % 12 == 0 && idx + 1 < pixels.len() {
            push_code(16); // Reset dict before 5-bit table fills
        }
    }
    push_code(17); // EOI
    if bit_count > 0 {
        packed.push((bit_buf & 0xff) as u8);
    }

    let mut out = Vec::with_capacity(packed.len() + packed.len() / 255 + 4);
    out.push(4); // LZW minimum code size = 4
    for chunk in packed.chunks(255) {
        out.push(chunk.len() as u8);
        out.extend_from_slice(chunk);
    }
    out.push(0); // Block terminator
    out
}

pub fn generate_anime_preview_gif() -> Vec<u8> {
    const W: u16 = 160;
    const H: u16 = 90;
    let mut gif = Vec::with_capacity(16_000);

    // Header: GIF89a
    gif.extend_from_slice(b"GIF89a");
    // Logical Screen Descriptor: 160x90, GCT flag=1, color res=7, sort=0, GCT size=3 (16 colors)
    gif.extend_from_slice(&W.to_le_bytes());
    gif.extend_from_slice(&H.to_le_bytes());
    gif.push(0b1111_0011);
    gif.push(0); // bg color index
    gif.push(0); // pixel aspect ratio

    // 16-color Global Color Table (48 bytes)
    let palette: [(u8, u8, u8); 16] = [
        (6, 11, 20),     // 0: #060b14 dark navy
        (45, 212, 191),  // 1: #2dd4bf teal
        (190, 18, 60),   // 2: #be123c crimson
        (245, 158, 11),  // 3: #f59e0b amber
        (16, 30, 52),    // 4: #101e34 panel navy
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
    ];
    for (r, g, b) in palette {
        gif.push(r);
        gif.push(g);
        gif.push(b);
    }

    // NETSCAPE2.0 looping application extension (infinite loop)
    gif.extend_from_slice(&[
        0x21, 0xFF, 0x0B, b'N', b'E', b'T', b'S', b'C', b'A', b'P', b'E', b'2', b'.', b'0', 0x03,
        0x01, 0x00, 0x00, 0x00,
    ]);

    for frame in 0..2u8 {
        // Graphic Control Extension: delay 45 (450ms)
        gif.extend_from_slice(&[0x21, 0xF9, 0x04, 0x04, 45, 0, 0, 0]);
        // Image Descriptor
        gif.push(0x2C);
        gif.extend_from_slice(&0u16.to_le_bytes());
        gif.extend_from_slice(&0u16.to_le_bytes());
        gif.extend_from_slice(&W.to_le_bytes());
        gif.extend_from_slice(&H.to_le_bytes());
        gif.push(0x00); // no local color table

        let mut pixels = vec![0u8; (W as usize) * (H as usize)];
        let cx = (W / 2) as i32;
        let cy = (H / 2) as i32;
        for y in 0..H as i32 {
            for x in 0..W as i32 {
                let dx = x - cx;
                let dy = y - cy;
                let dist2 = dx * dx + dy * dy;
                let mut col = 0u8;
                if x <= 2 || x >= W as i32 - 3 || y <= 2 || y >= H as i32 - 3 {
                    col = if frame == 0 { 1 } else { 3 };
                } else if (x >= 56 && x <= 104) && (y == 10 || y == 80) {
                    col = 1;
                } else if (x == 56 || x == 104) && (y >= 10 && y <= 80) {
                    col = 4;
                } else if frame == 0 && (700..=860).contains(&dist2) {
                    col = 1;
                } else if frame == 1 && (960..=1180).contains(&dist2) {
                    col = 3;
                } else if dist2 <= 220 {
                    col = if frame == 0 { 2 } else { 1 };
                } else if (y == 45 && dx.abs() > 26 && dx.abs() < 64)
                    || (frame == 1 && (y == 32 || y == 58) && dx.abs() > 36 && dx.abs() < 70)
                {
                    col = 2;
                }
                pixels[(y as usize) * (W as usize) + (x as usize)] = col;
            }
        }
        gif.extend_from_slice(&encode_gif_lzw_5bit(&pixels));
    }

    gif.push(0x3B); // GIF trailer
    gif
}

fn anime_shorts_storyboard_board(room_id: &str, ts: &str) -> CanvasBoard {
    let entries = [
        (
            "hook",
            "Frame-0 Hook",
            "Open at t=0.0s with high-contrast original motion from the 30-Short No-Repeat Queue to lock retention in the first 1.5s.",
            40.0,
            40.0,
            "#be123c",
        ),
        (
            "remotion",
            "Remotion 1080×1920 Scene Kit",
            "Render 30fps vertical composition with 100% original 2D/3D scene-kit visuals — zero anime-edit copyright risk.",
            340.0,
            40.0,
            "#2563eb",
        ),
        (
            "kokoro",
            "Kokoro ONNX Voiceover (am_puck)",
            "Generate crisp narration with am_puck / am_fenrir voice profiles and lock frame-accurate word caption sync.",
            340.0,
            240.0,
            "#0f766e",
        ),
        (
            "qa",
            "-14 LUFS & short_qa.py Pass",
            "Verify ffprobe -14 LUFS loudness, inspect short_qa.py frame stills, and schedule into the next Prague release slot.",
            640.0,
            240.0,
            "#b45309",
        ),
    ];

    let mut cards: Vec<CanvasCard> = entries
        .into_iter()
        .map(|(slug, title, text, x, y, colour)| CanvasCard {
            id: format!("crd-seed-anime-{room_id}-{slug}"),
            card_type: "text".to_string(),
            title: title.to_string(),
            text: Some(text.to_string()),
            image: None,
            link: None,
            x,
            y,
            width: 240.0,
            height: 150.0,
            colour: colour.to_string(),
            author: "seed".to_string(),
            created_at: ts.to_string(),
            updated_at: ts.to_string(),
        })
        .collect();

    let mut edges = vec![
        CanvasEdge {
            id: format!("edg-seed-anime-{room_id}-1"),
            from_card: format!("crd-seed-anime-{room_id}-hook"),
            from_side: "right".to_string(),
            to_card: format!("crd-seed-anime-{room_id}-remotion"),
            to_side: "left".to_string(),
            label: "storyboard".to_string(),
            colour: "#2dd4bf".to_string(),
            style: "solid".to_string(),
            created_at: ts.to_string(),
        },
        CanvasEdge {
            id: format!("edg-seed-anime-{room_id}-2"),
            from_card: format!("crd-seed-anime-{room_id}-remotion"),
            from_side: "bottom".to_string(),
            to_card: format!("crd-seed-anime-{room_id}-kokoro"),
            to_side: "top".to_string(),
            label: "voice sync".to_string(),
            colour: "#f59e0b".to_string(),
            style: "solid".to_string(),
            created_at: ts.to_string(),
        },
        CanvasEdge {
            id: format!("edg-seed-anime-{room_id}-3"),
            from_card: format!("crd-seed-anime-{room_id}-kokoro"),
            from_side: "right".to_string(),
            to_card: format!("crd-seed-anime-{room_id}-qa"),
            to_side: "left".to_string(),
            label: "frame & loudness QA".to_string(),
            colour: "#2dd4bf".to_string(),
            style: "solid".to_string(),
            created_at: ts.to_string(),
        },
    ];

    if room_id == "animation-render" {
        let still_id = format!("crd-seed-anime-{room_id}-still");
        let gif_id = format!("crd-seed-anime-{room_id}-gif");
        cards.push(CanvasCard {
            id: still_id.clone(),
            card_type: "image".to_string(),
            title: "Frame-0 Storyboard Still".to_string(),
            text: Some("Original 9:16 silhouette composition & safe-zone guide.".to_string()),
            image: Some("media/frame-0-silhouette.svg".to_string()),
            link: None,
            x: 40.0,
            y: 240.0,
            width: 240.0,
            height: 190.0,
            colour: "#2dd4bf".to_string(),
            author: "seed".to_string(),
            created_at: ts.to_string(),
            updated_at: ts.to_string(),
        });
        cards.push(CanvasCard {
            id: gif_id.clone(),
            card_type: "image".to_string(),
            title: "Render Loop Preview (GIF)".to_string(),
            text: Some("2-frame looping motion preview from Remotion Scene Kit.".to_string()),
            image: Some("media/short-preview.gif".to_string()),
            link: None,
            x: 640.0,
            y: 40.0,
            width: 240.0,
            height: 190.0,
            colour: "#be123c".to_string(),
            author: "seed".to_string(),
            created_at: ts.to_string(),
            updated_at: ts.to_string(),
        });
        edges.push(CanvasEdge {
            id: format!("edg-seed-anime-{room_id}-4"),
            from_card: format!("crd-seed-anime-{room_id}-hook"),
            from_side: "bottom".to_string(),
            to_card: still_id,
            to_side: "top".to_string(),
            label: "frame-0 visual".to_string(),
            colour: "#2dd4bf".to_string(),
            style: "dashed".to_string(),
            created_at: ts.to_string(),
        });
        edges.push(CanvasEdge {
            id: format!("edg-seed-anime-{room_id}-5"),
            from_card: format!("crd-seed-anime-{room_id}-remotion"),
            from_side: "right".to_string(),
            to_card: gif_id,
            to_side: "left".to_string(),
            label: "loop preview".to_string(),
            colour: "#be123c".to_string(),
            style: "solid".to_string(),
            created_at: ts.to_string(),
        });
    }

    CanvasBoard { cards, edges }
}

pub fn seed_default_studios(root: &Path) -> Result<SeedResult, String> {
    if !root.join("arachne.json").exists() {
        ensure_workspace_initialized(root)?;
    }

    let specs = default_seed_specs();
    let ts = now_iso();

    let mut created_studios: Vec<String> = Vec::new();
    let mut skipped_studios: Vec<String> = Vec::new();
    let mut created_rooms = 0usize;
    let mut created_agents = 0usize;
    let mut skipped_agents = 0usize;

    {
        let _guard = workspace_write_lock()
            .lock()
            .map_err(|_| "Workspace write lock poisoned".to_string())?;

        let studios_dir = root.join("studios");
        let agents_dir = root.join("agents");
        fs::create_dir_all(&studios_dir)
            .map_err(|e| format!("Failed to create studios dir: {e}"))?;
        fs::create_dir_all(&agents_dir)
            .map_err(|e| format!("Failed to create agents dir: {e}"))?;

        for spec in &specs {
            let studio_dir = studios_dir.join(spec.id);
            let studio_file = studio_dir.join("studio.json");

            if studio_file.exists() {
                skipped_studios.push(spec.id.to_string());
                // Never overwrite existing studios or their rooms/agents
                for ag in &spec.agents {
                    if agents_dir.join(format!("{}.json", ag.id)).exists() {
                        skipped_agents += 1;
                    }
                }
                continue;
            }

            // Create studio directory structure
            for sub in ["brain", "rooms", "showcase"] {
                fs::create_dir_all(studio_dir.join(sub))
                    .map_err(|e| format!("Failed to create {sub}/: {e}"))?;
            }

            let studio = Studio {
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                icon: spec.icon.to_string(),
                colour: spec.colour.to_string(),
                checklist_questions: spec.checklist.iter().map(|s| s.to_string()).collect(),
                toolbelt: spec.toolbelt.iter().map(|s| s.to_string()).collect(),
                created_at: ts.clone(),
                updated_at: ts.clone(),
            };
            write_json_atomic(&studio_file, &studio)?;

            // Studio brain brief
            write_text_atomic(&studio_dir.join("brain").join("studio-brief.md"), spec.brain_note)?;

            // Studio checklist.json initialized from questions
            let checklist_doc = ChecklistDoc {
                items: spec
                    .checklist
                    .iter()
                    .enumerate()
                    .map(|(idx, q)| ChecklistItem {
                        id: format!("chk-seed-{}-{}", spec.id, idx + 1),
                        question: q.to_string(),
                        answer: String::new(),
                        status: "open".to_string(),
                        updated_by: "system".to_string(),
                        updated_at: ts.clone(),
                    })
                    .collect(),
            };
            write_json_atomic(&studio_dir.join("checklist.json"), &checklist_doc)?;

            // Studio showcase item
            let showcase = ShowcaseIndex {
                items: vec![ShowcaseItem {
                    id: format!("shw-seed-{}", spec.id),
                    title: spec.showcase_title.to_string(),
                    kind: "markdown".to_string(),
                    summary: spec.showcase_summary.to_string(),
                    path: Some("studio-brief.md".to_string()),
                    url: None,
                    author: "seed".to_string(),
                    pinned_at: ts.clone(),
                    studio_id: spec.id.to_string(),
                    room_id: None,
                }],
            };
            write_json_atomic(&studio_dir.join("showcase").join("showcase.json"), &showcase)?;

            // Create rooms
            for rm_spec in &spec.rooms {
                let room_dir = studio_dir.join("rooms").join(rm_spec.id);
                for sub in ["notes", "showcase"] {
                    fs::create_dir_all(room_dir.join(sub))
                        .map_err(|e| format!("Failed to create room {sub}/: {e}"))?;
                }
                let room = Room {
                    id: rm_spec.id.to_string(),
                    name: rm_spec.name.to_string(),
                    description: rm_spec.description.to_string(),
                    style: rm_spec.style.to_string(),
                    created_at: ts.clone(),
                    updated_at: ts.clone(),
                };
                write_json_atomic(&room_dir.join("room.json"), &room)?;

                let canvas = if spec.id == "anime-short-form-studio"
                    && matches!(rm_spec.id, "animation-render" | "scripts-hooks")
                {
                    if rm_spec.id == "animation-render" {
                        let media_dir = room_dir.join("media");
                        fs::create_dir_all(&media_dir)
                            .map_err(|e| format!("Failed to create media dir: {e}"))?;
                        write_text_atomic(
                            &media_dir.join("frame-0-silhouette.svg"),
                            generate_frame0_storyboard_svg(),
                        )?;
                        fs::write(
                            media_dir.join("short-preview.gif"),
                            generate_anime_preview_gif(),
                        )
                        .map_err(|e| format!("Failed to write short-preview.gif: {e}"))?;
                    }
                    anime_shorts_storyboard_board(rm_spec.id, &ts)
                } else if rm_spec.id == spec.canvas_room_id {
                    let first_id = format!("crd-seed-{}-1", spec.id);
                    let second_id = format!("crd-seed-{}-2", spec.id);
                    let (second_title, second_text, edge_label) = match spec.id {
                        "kdp" => (
                            "Paperback & Kindle Export",
                            "Format interior margins, verify AI disclosure checklist, and publish both editions.",
                            "cleared for release",
                        ),
                        "roblox-games" => (
                            "Pre-Launch Ship Gate",
                            "Validate 360x640 phone UI, DataStore persistence, ProcessReceipt, and thumbnails.",
                            "balance locked",
                        ),
                        _ => (
                            "Next Milestone",
                            "Follow-up deliverable ready for review.",
                            "next step",
                        ),
                    };
                    CanvasBoard {
                        cards: vec![
                            CanvasCard {
                                id: first_id.clone(),
                                card_type: "text".to_string(),
                                title: spec.canvas_card_title.to_string(),
                                text: Some(spec.canvas_card_text.to_string()),
                                image: None,
                                link: None,
                                x: 40.0,
                                y: 40.0,
                                width: 240.0,
                                height: 150.0,
                                colour: spec.colour.to_string(),
                                author: "seed".to_string(),
                                created_at: ts.clone(),
                                updated_at: ts.clone(),
                            },
                            CanvasCard {
                                id: second_id.clone(),
                                card_type: "text".to_string(),
                                title: second_title.to_string(),
                                text: Some(second_text.to_string()),
                                image: None,
                                link: None,
                                x: 350.0,
                                y: 40.0,
                                width: 240.0,
                                height: 150.0,
                                colour: "#ffffff".to_string(),
                                author: "seed".to_string(),
                                created_at: ts.clone(),
                                updated_at: ts.clone(),
                            },
                        ],
                        edges: vec![CanvasEdge {
                            id: format!("edg-seed-{}-1", spec.id),
                            from_card: first_id,
                            from_side: "right".to_string(),
                            to_card: second_id,
                            to_side: "left".to_string(),
                            label: edge_label.to_string(),
                            colour: spec.colour.to_string(),
                            style: "solid".to_string(),
                            created_at: ts.clone(),
                        }],
                    }
                } else {
                    CanvasBoard::default()
                };
                write_json_atomic(&room_dir.join("canvas.json"), &canvas)?;
                write_json_atomic(
                    &room_dir.join("showcase").join("showcase.json"),
                    &ShowcaseIndex::default(),
                )?;
                created_rooms += 1;
            }

            // Create Claude chat agents (skip if agent file already exists)
            for ag_spec in &spec.agents {
                let agent_path = agents_dir.join(format!("{}.json", ag_spec.id));
                if agent_path.exists() {
                    skipped_agents += 1;
                    continue;
                }
                let agent = Agent {
                    id: ag_spec.id.to_string(),
                    name: ag_spec.name.to_string(),
                    client_type: ag_spec.client_type.to_string(),
                    role: ag_spec.role.to_string(),
                    skills: ag_spec.skills.iter().map(|s| s.to_string()).collect(),
                    studio_id: Some(spec.id.to_string()),
                    room_id: Some(ag_spec.room_id.to_string()),
                    state: ag_spec.state.to_string(),
                    status_line: ag_spec.status_line.to_string(),
                    approval_status: "approved".to_string(),
                    visual_spec: ag_spec.visual.clone(),
                    token: generate_token(),
                    last_heartbeat: Some(ts.clone()),
                    created_at: ts.clone(),
                    updated_at: ts.clone(),
                };
                write_json_atomic(&agent_path, &agent)?;
                created_agents += 1;
            }

            created_studios.push(spec.id.to_string());
        }

        // Seed 4-message Claude <-> Codex handoff thread in roblox-games/studio-engineering if missing
        let eng_msg_path = root
            .join("studios")
            .join("roblox-games")
            .join("rooms")
            .join("studio-engineering")
            .join("messages.jsonl");
        if eng_msg_path.parent().is_some_and(|p| p.exists()) && !eng_msg_path.exists() {
            let thread = [
                serde_json::json!({
                    "seq": 1,
                    "id": "msg-seed-roblox-1",
                    "timestamp": ts,
                    "studioId": "roblox-games",
                    "roomId": "studio-engineering",
                    "fromAgentId": "roblox-architect",
                    "fromName": "Roblox Architect",
                    "fromPlatform": "claude-chat",
                    "toAgentId": "roblox-codex-impl",
                    "replyTo": null,
                    "mentions": ["roblox-codex-impl"],
                    "text": "@roblox-codex-impl Spec for Gem Shop `ProcessReceipt` is in studio brain. Please implement idempotent receipt caching with `DataStore:UpdateAsync` so duplicate callbacks never double-grant gems."
                }),
                serde_json::json!({
                    "seq": 2,
                    "id": "msg-seed-roblox-2",
                    "timestamp": ts,
                    "studioId": "roblox-games",
                    "roomId": "studio-engineering",
                    "fromAgentId": "roblox-codex-impl",
                    "fromName": "Codex Builder",
                    "fromPlatform": "codex",
                    "toAgentId": "roblox-architect",
                    "replyTo": "msg-seed-roblox-1",
                    "mentions": ["roblox-architect"],
                    "text": "@roblox-architect On it! Implementing `PurchaseReceiptService.luau`:\n- Bounded 200-receipt ring buffer\n- Exponential retry backoff on DataStore throttle\n- Will post test results once `execute_luau` passes."
                }),
                serde_json::json!({
                    "seq": 3,
                    "id": "msg-seed-roblox-3",
                    "timestamp": ts,
                    "studioId": "roblox-games",
                    "roomId": "studio-engineering",
                    "fromAgentId": "roblox-codex-impl",
                    "fromName": "Codex Builder",
                    "fromPlatform": "codex",
                    "toAgentId": "roblox-architect",
                    "replyTo": "msg-seed-roblox-2",
                    "mentions": ["roblox-architect", "roblox-qa"],
                    "text": "@roblox-architect @roblox-qa Receipt guard landed and passed 12/12 duplicate-callback & DataStore-timeout assertions. Ready for `360x640` phone UI purchase modal verification."
                }),
                serde_json::json!({
                    "seq": 4,
                    "id": "msg-seed-roblox-4",
                    "timestamp": ts,
                    "studioId": "roblox-games",
                    "roomId": "studio-engineering",
                    "fromAgentId": "roblox-architect",
                    "fromName": "Roblox Architect",
                    "fromPlatform": "claude-chat",
                    "toAgentId": "roblox-codex-impl",
                    "replyTo": "msg-seed-roblox-3",
                    "mentions": ["roblox-codex-impl"],
                    "text": "@roblox-codex-impl Reviewed the diff — clean idempotency key and zero yield races. Pinned the verification checklist to Showcase and queued staging approval."
                }),
            ];
            let body = thread
                .iter()
                .map(|v| serde_json::to_string(v).unwrap_or_default())
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            write_text_atomic(&eng_msg_path, &body)?;
        }

        // Seed 5-message Central Message Board (~/Arachne/messages.jsonl) if missing
        let central_msg_path = root.join("messages.jsonl");
        if !central_msg_path.exists() {
            let central_thread = [
                serde_json::json!({
                    "seq": 1,
                    "id": "msg-seed-central-1",
                    "timestamp": ts,
                    "studioId": null,
                    "roomId": null,
                    "fromAgentId": "human",
                    "fromName": "You",
                    "fromPlatform": "human",
                    "toAgentId": null,
                    "replyTo": null,
                    "mentions": ["roblox-architect", "roblox-codex-impl", "shorts-director"],
                    "text": "@roblox-architect @roblox-codex-impl @shorts-director Morning sync across studios:\n- **Roblox Games**: Lock `ProcessReceipt` idempotency + `Zones 1–5` combat sims before playtest\n- **Anime Short Form Studio**: Render next `1080×1920` original Scene Kit cut with `-14 LUFS` audio\n- **KDP**: Finish *She Never Left the House* ch. 6–7 continuity pass"
                }),
                serde_json::json!({
                    "seq": 2,
                    "id": "msg-seed-central-2",
                    "timestamp": ts,
                    "studioId": null,
                    "roomId": null,
                    "fromAgentId": "roblox-architect",
                    "fromName": "Roblox Architect",
                    "fromPlatform": "claude-chat",
                    "toAgentId": "roblox-codex-impl",
                    "replyTo": "msg-seed-central-1",
                    "mentions": ["roblox-codex-impl", "you"],
                    "text": "@roblox-codex-impl @you Architecture spec is updated in `studios/roblox-games/brain/studio-brief.md`. Handing `PurchaseReceiptService.luau` implementation to Codex while I audit DataStore retry boundaries."
                }),
                serde_json::json!({
                    "seq": 3,
                    "id": "msg-seed-central-3",
                    "timestamp": ts,
                    "studioId": null,
                    "roomId": null,
                    "fromAgentId": "roblox-codex-impl",
                    "fromName": "Codex Builder",
                    "fromPlatform": "codex",
                    "toAgentId": "roblox-architect",
                    "replyTo": "msg-seed-central-2",
                    "mentions": ["roblox-architect", "you"],
                    "text": "@roblox-architect @you Implemented the receipt ring-buffer guard and ran `execute_luau` suite:\n- 12/12 duplicate-callback & timeout tests green\n- Zero yield races in `GemShopHandler.luau`\n- Ready for QA playtest on `360×640` mobile layout"
                }),
                serde_json::json!({
                    "seq": 4,
                    "id": "msg-seed-central-4",
                    "timestamp": ts,
                    "studioId": null,
                    "roomId": null,
                    "fromAgentId": "shorts-director",
                    "fromName": "Shorts Director",
                    "fromPlatform": "claude-chat",
                    "toAgentId": null,
                    "replyTo": "msg-seed-central-1",
                    "mentions": ["you", "shorts-audio"],
                    "text": "@you @shorts-audio Pinned the `Frame-0` storyboard SVG and 2-frame render loop GIF to the `animation-render` canvas. Passing audio stems to `@shorts-audio` for `Kokoro am_puck` sync & `short_qa.py` check."
                }),
                serde_json::json!({
                    "seq": 5,
                    "id": "msg-seed-central-5",
                    "timestamp": ts,
                    "studioId": null,
                    "roomId": null,
                    "fromAgentId": "human",
                    "fromName": "You",
                    "fromPlatform": "human",
                    "toAgentId": null,
                    "replyTo": null,
                    "mentions": ["all"],
                    "text": "@all Great momentum — drop any release or publishing approvals in the **Approval Inbox** once QA passes."
                }),
            ];
            let body = central_thread
                .iter()
                .map(|v| serde_json::to_string(v).unwrap_or_default())
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            write_text_atomic(&central_msg_path, &body)?;
        }

        // Seed central CEO Operations Board idempotently (only if missing or empty)
        let board_path = root.join("board.json");
        let needs_board_seed = if board_path.exists() {
            crate::workspace::read_json::<CanvasBoard>(&board_path)
                .map(|b| b.cards.is_empty())
                .unwrap_or(false)
        } else {
            true
        };
        if needs_board_seed {
            let central_board = CanvasBoard {
                cards: vec![
                    CanvasCard {
                        id: "crd-central-hub".to_string(),
                        card_type: "text".to_string(),
                        title: "Master Focus — CEO Hub".to_string(),
                        text: Some(
                            "Cross-studio priorities, approvals, and weekly shipping cadence across all 3 Claude studios."
                                .to_string(),
                        ),
                        image: None,
                        link: None,
                        x: 40.0,
                        y: 170.0,
                        width: 240.0,
                        height: 150.0,
                        colour: "#2dd4bf".to_string(),
                        author: "seed".to_string(),
                        created_at: ts.clone(),
                        updated_at: ts.clone(),
                    },
                    CanvasCard {
                        id: "crd-central-kdp".to_string(),
                        card_type: "text".to_string(),
                        title: "KDP Publishing".to_string(),
                        text: Some(
                            "6 books live -> 30–50 target. Finish She Never Left the House ch. 6–7 QA + launch Paperback & Kindle."
                                .to_string(),
                        ),
                        image: None,
                        link: None,
                        x: 380.0,
                        y: 20.0,
                        width: 250.0,
                        height: 145.0,
                        colour: "#247b50".to_string(),
                        author: "seed".to_string(),
                        created_at: ts.clone(),
                        updated_at: ts.clone(),
                    },
                    CanvasCard {
                        id: "crd-central-roblox".to_string(),
                        card_type: "text".to_string(),
                        title: "Roblox Games".to_string(),
                        text: Some(
                            "Run Zones 1–5 deterministic combat sims, pack <=1024px sprites, verify 360x640 UI & ProcessReceipt."
                                .to_string(),
                        ),
                        image: None,
                        link: None,
                        x: 380.0,
                        y: 185.0,
                        width: 250.0,
                        height: 145.0,
                        colour: "#2563eb".to_string(),
                        author: "seed".to_string(),
                        created_at: ts.clone(),
                        updated_at: ts.clone(),
                    },
                    CanvasCard {
                        id: "crd-central-anime".to_string(),
                        card_type: "text".to_string(),
                        title: "Anime Short Form Studio".to_string(),
                        text: Some(
                            "30-Short No-Repeat Queue -> Remotion 1080x1920 Scene Kit -> Kokoro am_puck -> -14 LUFS Prague slots."
                                .to_string(),
                        ),
                        image: None,
                        link: None,
                        x: 380.0,
                        y: 350.0,
                        width: 250.0,
                        height: 145.0,
                        colour: "#be123c".to_string(),
                        author: "seed".to_string(),
                        created_at: ts.clone(),
                        updated_at: ts.clone(),
                    },
                ],
                edges: vec![
                    CanvasEdge {
                        id: "edg-central-kdp".to_string(),
                        from_card: "crd-central-hub".to_string(),
                        from_side: "right".to_string(),
                        to_card: "crd-central-kdp".to_string(),
                        to_side: "left".to_string(),
                        label: "editorial QA".to_string(),
                        colour: "#247b50".to_string(),
                        style: "solid".to_string(),
                        created_at: ts.clone(),
                    },
                    CanvasEdge {
                        id: "edg-central-roblox".to_string(),
                        from_card: "crd-central-hub".to_string(),
                        from_side: "right".to_string(),
                        to_card: "crd-central-roblox".to_string(),
                        to_side: "left".to_string(),
                        label: "balance & launch".to_string(),
                        colour: "#2563eb".to_string(),
                        style: "solid".to_string(),
                        created_at: ts.clone(),
                    },
                    CanvasEdge {
                        id: "edg-central-anime".to_string(),
                        from_card: "crd-central-hub".to_string(),
                        from_side: "right".to_string(),
                        to_card: "crd-central-anime".to_string(),
                        to_side: "left".to_string(),
                        label: "daily Shorts".to_string(),
                        colour: "#be123c".to_string(),
                        style: "solid".to_string(),
                        created_at: ts.clone(),
                    },
                ],
            };
            write_json_atomic(&board_path, &central_board)?;
        }
    }

    let summary = if created_studios.is_empty() {
        format!(
            "All {} default studio(s) already exist; skipped without overwriting.",
            skipped_studios.len()
        )
    } else {
        format!(
            "Seeded {} studio(s) ({}), {} room(s), and {} Claude agent(s){}.",
            created_studios.len(),
            created_studios.join(", "),
            created_rooms,
            created_agents,
            if skipped_studios.is_empty() {
                String::new()
            } else {
                format!("; skipped existing: {}", skipped_studios.join(", "))
            }
        )
    };

    if !created_studios.is_empty() {
        let _ = activity::append_event(
            root,
            "workspace.seeded",
            ActivityActor::human(),
            None,
            None,
            summary.clone(),
            None,
        );
    }

    Ok(SeedResult {
        created_studios,
        skipped_studios,
        created_rooms,
        created_agents,
        skipped_agents,
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::list_agents;
    use crate::workspace::{create_studio, read_studio, read_workspace_snapshot};
    use chrono::Utc;

    #[test]
    fn seed_creates_three_studios_and_never_overwrites_existing() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-seed-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        ensure_workspace_initialized(&tmp).unwrap();

        // Pre-create a custom KDP studio to verify non-destructive safety
        let custom_kdp = create_studio(&tmp, "KDP".into(), "sparkles".into(), "#111111".into())
            .expect("pre-create custom kdp");
        assert_eq!(custom_kdp.studio.id, "kdp");
        write_text_atomic(
            &tmp.join("studios/kdp/brain/custom-note.md"),
            "# My existing KDP notes",
        )
        .unwrap();

        // First seed run: should skip `kdp`, create `roblox-games` and `anime-short-form-studio`
        let res1 = seed_default_studios(&tmp).expect("seed pass 1");
        assert_eq!(res1.skipped_studios, vec!["kdp"]);
        assert_eq!(
            res1.created_studios,
            vec!["roblox-games", "anime-short-form-studio"]
        );
        assert_eq!(res1.created_rooms, 8);
        assert_eq!(res1.created_agents, 9);

        // Existing KDP studio must remain completely untouched
        let kdp_after = read_studio(&tmp, "kdp").unwrap();
        assert_eq!(kdp_after.icon, "sparkles");
        assert_eq!(kdp_after.colour, "#111111");
        assert!(tmp.join("studios/kdp/brain/custom-note.md").exists());
        assert!(!tmp.join("studios/kdp/brain/studio-brief.md").exists());

        // Second seed run: 100% idempotent, skips all 3
        let res2 = seed_default_studios(&tmp).expect("seed pass 2");
        assert!(res2.created_studios.is_empty());
        assert_eq!(res2.skipped_studios.len(), 3);
        assert_eq!(res2.created_rooms, 0);
        assert_eq!(res2.created_agents, 0);

        // Verify seeded agents include claude-chat and codex teammate, all approved
        let agents = list_agents(&tmp).unwrap();
        assert_eq!(agents.len(), 9);
        assert!(agents.iter().any(|a| a.id == "roblox-codex-impl" && a.client_type == "codex"));
        assert!(agents.iter().all(|a| a.approval_status == "approved"));

        let snap = read_workspace_snapshot(&tmp).unwrap();
        assert_eq!(snap.studios.len(), 3);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn seed_fresh_workspace_populates_all_three_studios() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-seed-fresh-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        ensure_workspace_initialized(&tmp).unwrap();

        let res = seed_default_studios(&tmp).expect("seed fresh");
        assert_eq!(
            res.created_studios,
            vec!["kdp", "roblox-games", "anime-short-form-studio"]
        );
        assert!(res.skipped_studios.is_empty());
        assert_eq!(res.created_rooms, 11);
        assert_eq!(res.created_agents, 12);

        let eng_msgs = crate::messages::list_messages(
            &tmp,
            Some("roblox-games"),
            Some("studio-engineering"),
            None,
            50,
        )
        .unwrap();
        assert_eq!(eng_msgs.len(), 4);
        assert_eq!(eng_msgs[0].seq, 1);

        let central_msgs = crate::messages::list_messages(&tmp, None, None, None, 50).unwrap();
        assert_eq!(central_msgs.len(), 5);
        assert_eq!(central_msgs[4].seq, 5);

        let anim_canvas = crate::content::get_canvas(
            &tmp,
            "anime-short-form-studio",
            "animation-render",
        )
        .expect("animation-render canvas");
        assert_eq!(anim_canvas.cards.len(), 6);
        assert_eq!(anim_canvas.edges.len(), 5);

        let gif_bytes = fs::read(
            tmp.join("studios/anime-short-form-studio/rooms/animation-render/media/short-preview.gif"),
        )
        .expect("read seeded gif");
        assert!(gif_bytes.starts_with(b"GIF89a"));
        assert_eq!(*gif_bytes.last().unwrap(), 0x3B);
        assert!(gif_bytes.windows(11).any(|w| w == b"NETSCAPE2.0"));

        let gif_url = crate::content::read_workspace_media(
            &tmp,
            "anime-short-form-studio",
            Some("animation-render"),
            "media/short-preview.gif",
        )
        .unwrap();
        assert!(gif_url.starts_with("data:image/gif;base64,"));

        let svg_url = crate::content::read_workspace_media(
            &tmp,
            "anime-short-form-studio",
            Some("animation-render"),
            "media/frame-0-silhouette.svg",
        )
        .unwrap();
        assert!(svg_url.starts_with("data:image/svg+xml;base64,"));

        let scripts_canvas =
            crate::content::get_canvas(&tmp, "anime-short-form-studio", "scripts-hooks")
                .expect("scripts-hooks canvas");
        assert_eq!(scripts_canvas.cards.len(), 4);
        assert_eq!(scripts_canvas.edges.len(), 3);

        let kdp_canvas = crate::content::get_canvas(&tmp, "kdp", "editorial-qa").unwrap();
        assert_eq!(kdp_canvas.cards.len(), 2);
        assert_eq!(kdp_canvas.edges.len(), 1);

        let roblox_canvas =
            crate::content::get_canvas(&tmp, "roblox-games", "design-balance").unwrap();
        assert_eq!(roblox_canvas.cards.len(), 2);
        assert_eq!(roblox_canvas.edges.len(), 1);

        let central = crate::content::get_central_board(&tmp).unwrap();
        assert_eq!(central.cards.len(), 4);
        assert_eq!(central.edges.len(), 3);

        let _ = fs::remove_dir_all(&tmp);
    }
}
