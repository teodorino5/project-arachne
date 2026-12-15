import { useEffect, useState } from "react";
import { api } from "../api";
import {
  ArachneConfig,
  CommunityManifests,
  PresetManifest,
} from "../types";

interface PresetSwitcherModalProps {
  activePresetId: string;
  config: ArachneConfig | null;
  onSelectPreset: (presetId: string) => Promise<void>;
  onWorkspaceChanged: () => Promise<void>;
  onClose: () => void;
}

type ModalTab = "themes" | "builder" | "preferences";

const BUILTIN_IDS = new Set([
  "pixel-office",
  "mission-control",
  "flat-editorial",
]);

function slugifyId(name: string): string {
  return name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 48);
}

export function PresetSwitcherModal({
  activePresetId,
  config,
  onSelectPreset,
  onWorkspaceChanged,
  onClose,
}: PresetSwitcherModalProps) {
  const [tab, setTab] = useState<ModalTab>("themes");
  const [manifests, setManifests] = useState<CommunityManifests | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  // Tab 2: Create / Edit Theme state
  const [themeId, setThemeId] = useState("");
  const [themeName, setThemeName] = useState("My Custom Studio");
  const [themeDesc, setThemeDesc] = useState(
    "Custom studio theme saved to themes/<slug>/manifest.json"
  );
  const [agentRenderer, setAgentRenderer] = useState("avatar-chip");
  const [roomRenderer, setRoomRenderer] = useState("mission-control");
  const [spiderwebStyle, setSpiderwebStyle] = useState("orbital-core");
  const [groundColor, setGroundColor] = useState("#0e1116");
  const [surfaceColor, setSurfaceColor] = useState("#161b22");
  const [borderColor, setBorderColor] = useState("#2d3748");
  const [textColor, setTextColor] = useState("#f0f6fc");
  const [accentColor, setAccentColor] = useState("#2dd4bf");
  const [secondaryColor, setSecondaryColor] = useState("#f59e0b");

  // Tab 3: Workspace Preferences state
  const [workspaceName, setWorkspaceName] = useState(
    config?.workspaceName ?? "Arachne"
  );
  const [density, setDensity] = useState<string>(
    config?.density ?? "comfortable"
  );
  const [staleDays, setStaleDays] = useState<number>(config?.staleDays ?? 7);
  const [accentOverride, setAccentOverride] = useState<string>(
    config?.accentOverride ?? ""
  );

  async function reloadManifests() {
    setLoading(true);
    try {
      const data = await api.listCommunityManifests();
      setManifests(data);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void reloadManifests();
  }, []);

  useEffect(() => {
    if (config) {
      setWorkspaceName(config.workspaceName);
      setDensity(config.density ?? "comfortable");
      setStaleDays(config.staleDays ?? 7);
      setAccentOverride(config.accentOverride ?? "");
    }
  }, [config]);

  async function handleChoose(preset: PresetManifest) {
    if (preset.id === activePresetId) return;
    setBusy(true);
    setError(null);
    try {
      await onSelectPreset(preset.id);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  function openInBuilder(preset: PresetManifest, duplicate: boolean) {
    const tokens = preset.uiTokens ?? {};
    setThemeId(duplicate ? "" : preset.id);
    setThemeName(duplicate ? `${preset.name} Copy` : preset.name);
    setThemeDesc(preset.description);
    setAgentRenderer(preset.agentRenderer ?? "pixel-character");
    setRoomRenderer(preset.roomRenderer ?? "pixel-office");
    setSpiderwebStyle(preset.spiderwebStyle ?? "classic");
    setGroundColor(
      tokens["--ground"] || tokens["--bg"] || preset.palette.wall || "#0e1116"
    );
    setSurfaceColor(
      tokens["--surface"]?.startsWith("#")
        ? tokens["--surface"]
        : preset.palette.floorLight || "#161b22"
    );
    setBorderColor(
      tokens["--border"]?.startsWith("#")
        ? tokens["--border"]
        : preset.palette.trim || "#2d3748"
    );
    setTextColor(tokens["--text"] || tokens["--ink"] || "#f0f6fc");
    setAccentColor(
      tokens["--primary"] || tokens["--accent"] || preset.palette.accent || "#2dd4bf"
    );
    setSecondaryColor(tokens["--accent-amber"] || "#f59e0b");
    setTab("builder");
  }

  async function handleSaveCustomTheme(e: React.FormEvent) {
    e.preventDefault();
    const cleanName = themeName.trim();
    if (!cleanName) return;
    const computedId =
      themeId && !BUILTIN_IDS.has(themeId) ? themeId : slugifyId(cleanName);
    if (!computedId || BUILTIN_IDS.has(computedId)) {
      setError(
        "Choose a unique custom theme name (built-in IDs pixel-office, mission-control, flat-editorial are reserved)."
      );
      return;
    }

    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const manifest: PresetManifest = {
        id: computedId,
        name: cleanName,
        version: 1,
        description: themeDesc.trim() || "Custom user theme",
        author: "You",
        frameMs: 96,
        palette: {
          floorLight: surfaceColor,
          floorDark: groundColor,
          wall: groundColor,
          trim: borderColor,
          desk: borderColor,
          deskTop: secondaryColor,
          accent: accentColor,
        },
        roomStyles: [
          "pixel-office",
          "desk-loft",
          "research-lab",
          "war-room",
          "atelier",
          "screening-room",
        ],
        agentRenderer,
        roomRenderer,
        spiderwebStyle,
        sourceDir: "themes",
        uiTokens: {
          "--ground": groundColor,
          "--surface": surfaceColor,
          "--raised": surfaceColor,
          "--border": borderColor,
          "--control": borderColor,
          "--text": textColor,
          "--primary": accentColor,
          "--accent": accentColor,
          "--accent-amber": secondaryColor,
        },
      };
      const saved = await api.saveCustomPreset(manifest);
      await onSelectPreset(saved.id);
      await reloadManifests();
      setNotice(`Saved themes/${saved.id}/manifest.json and activated.`);
      setTab("themes");
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleDeleteCustomTheme(presetId: string) {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await api.deleteCustomPreset(presetId);
      await onWorkspaceChanged();
      await reloadManifests();
      setNotice(`Deleted custom theme ${presetId}.`);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleSavePreferences(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await api.updateWorkspacePreferences({
        workspaceName: workspaceName.trim() || "Arachne",
        density,
        staleDays: Math.max(1, Math.min(90, Number(staleDays) || 7)),
        accentOverride: accentOverride.trim() || "",
      });
      await onWorkspaceChanged();
      setNotice("Workspace preferences saved to arachne.json.");
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal modal-customizer"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Themes and Customization"
      >
        <div className="modal-head-row">
          <div>
            <h2>Themes & Customize</h2>
            <p className="feed-sub">
              Open JSON presets in{" "}
              <span className="mono-path">presets/*/manifest.json</span> &{" "}
              <span className="mono-path">themes/*/manifest.json</span>
            </p>
          </div>
          <button
            type="button"
            className="btn btn-sm btn-ghost"
            onClick={onClose}
          >
            Close
          </button>
        </div>

        <div className="segmented" style={{ marginBottom: 14 }}>
          <button
            type="button"
            className={`seg-btn ${tab === "themes" ? "active" : ""}`}
            onClick={() => setTab("themes")}
          >
            Themes & Presets
          </button>
          <button
            type="button"
            className={`seg-btn ${tab === "builder" ? "active" : ""}`}
            onClick={() => setTab("builder")}
          >
            Create / Edit Theme
          </button>
          <button
            type="button"
            className={`seg-btn ${tab === "preferences" ? "active" : ""}`}
            onClick={() => setTab("preferences")}
          >
            Workspace Preferences
          </button>
        </div>

        {error && (
          <div className="error-banner" style={{ marginBottom: 12 }}>
            {error}
          </div>
        )}
        {notice && (
          <div className="notice-banner" style={{ marginBottom: 12 }}>
            <span>{notice}</span>
          </div>
        )}

        {tab === "themes" && (
          <>
            {loading ? (
              <p className="page-sub">Loading themes…</p>
            ) : (
              <div className="preset-list">
                {(manifests?.presets ?? []).map((preset) => {
                  const isActive = preset.id === activePresetId;
                  const isBuiltin = BUILTIN_IDS.has(preset.id);
                  const swatches = [
                    preset.palette.wall,
                    preset.palette.floorLight,
                    preset.palette.floorDark,
                    preset.palette.desk,
                    preset.palette.accent,
                  ];
                  return (
                    <div
                      key={preset.id}
                      className={`preset-card ${isActive ? "active" : ""}`}
                    >
                      <div className="preset-card-top">
                        <div>
                          <div className="card-title-row">
                            <span>{preset.name}</span>
                            <span className="actor-tag">
                              {isBuiltin ? "Built-in" : "Custom"}
                            </span>
                            {isActive && (
                              <span className="feed-badge">Active</span>
                            )}
                          </div>
                          <p className="card-desc">{preset.description}</p>
                        </div>
                        <div className="row-actions">
                          <button
                            type="button"
                            className="btn btn-sm btn-ghost"
                            disabled={busy}
                            onClick={() => openInBuilder(preset, isBuiltin)}
                          >
                            {isBuiltin ? "Duplicate" : "Edit"}
                          </button>
                          {!isBuiltin && (
                            <button
                              type="button"
                              className="btn btn-sm btn-danger"
                              disabled={busy}
                              onClick={() =>
                                void handleDeleteCustomTheme(preset.id)
                              }
                            >
                              Delete
                            </button>
                          )}
                          <button
                            type="button"
                            className={`btn btn-sm ${
                              isActive ? "btn-ghost" : "btn-primary"
                            }`}
                            disabled={isActive || busy}
                            onClick={() => void handleChoose(preset)}
                          >
                            {isActive ? "Selected" : "Use"}
                          </button>
                        </div>
                      </div>

                      <div className="preset-card-meta">
                        <div className="swatch-row" aria-label="Palette swatches">
                          {swatches.map((hex, idx) => (
                            <span
                              key={`${preset.id}-${idx}`}
                              className="swatch-dot"
                              style={{ backgroundColor: hex }}
                              title={hex}
                            />
                          ))}
                        </div>
                        <span className="mono-path">
                          {preset.sourceDir ?? "presets"}/{preset.id} ·{" "}
                          {preset.agentRenderer ?? "pixel-character"} ·{" "}
                          {preset.spiderwebStyle ?? "classic"}
                        </span>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </>
        )}

        {tab === "builder" && (
          <form onSubmit={(e) => void handleSaveCustomTheme(e)}>
            <div
              className="theme-live-preview"
              style={{
                backgroundColor: groundColor,
                borderColor: borderColor,
                color: textColor,
              }}
            >
              <div
                className="theme-live-card"
                style={{
                  backgroundColor: surfaceColor,
                  borderColor: borderColor,
                }}
              >
                <div className="card-title-row">
                  <span
                    className="studio-dot"
                    style={{ backgroundColor: accentColor }}
                  />
                  <span>{themeName || "Custom Theme"}</span>
                  <span
                    className="actor-tag"
                    style={{
                      backgroundColor: secondaryColor,
                      color: "#09090b",
                    }}
                  >
                    {agentRenderer}
                  </span>
                </div>
                <p style={{ margin: "6px 0 0", fontSize: 12, opacity: 0.8 }}>
                  {roomRenderer} · {spiderwebStyle} ·{" "}
                  <span className="mono-path">
                    themes/{slugifyId(themeName) || "custom"}/manifest.json
                  </span>
                </p>
              </div>
            </div>

            <div className="visual-form-grid">
              <div className="field">
                <label>Theme name</label>
                <input
                  type="text"
                  value={themeName}
                  onChange={(e) => setThemeName(e.target.value)}
                  required
                />
              </div>
              <div className="field">
                <label>Description</label>
                <input
                  type="text"
                  value={themeDesc}
                  onChange={(e) => setThemeDesc(e.target.value)}
                />
              </div>
            </div>

            <div className="theme-renderers-grid">
              <div className="field">
                <label>Agent Renderer</label>
                <select
                  value={agentRenderer}
                  onChange={(e) => setAgentRenderer(e.target.value)}
                >
                  <option value="pixel-character">pixel-character</option>
                  <option value="avatar-chip">avatar-chip</option>
                  <option value="minimal-badge">minimal-badge</option>
                </select>
              </div>
              <div className="field">
                <label>Room Renderer</label>
                <select
                  value={roomRenderer}
                  onChange={(e) => setRoomRenderer(e.target.value)}
                >
                  <option value="pixel-office">pixel-office</option>
                  <option value="mission-control">mission-control</option>
                  <option value="flat-editorial">flat-editorial</option>
                </select>
              </div>
              <div className="field">
                <label>Spiderweb Style</label>
                <select
                  value={spiderwebStyle}
                  onChange={(e) => setSpiderwebStyle(e.target.value)}
                >
                  <option value="classic">classic</option>
                  <option value="orbital-core">orbital-core</option>
                  <option value="minimal-graph">minimal-graph</option>
                </select>
              </div>
            </div>

            <div className="theme-colors-grid">
              {(
                [
                  ["Ground", groundColor, setGroundColor],
                  ["Surface", surfaceColor, setSurfaceColor],
                  ["Border", borderColor, setBorderColor],
                  ["Text", textColor, setTextColor],
                  ["Accent", accentColor, setAccentColor],
                  ["Secondary", secondaryColor, setSecondaryColor],
                ] as const
              ).map(([label, val, setter]) => (
                <label key={label} className="theme-color-picker-row">
                  <span>{label}</span>
                  <div className="row-actions">
                    <input
                      type="color"
                      className="color-picker-mini"
                      value={val.startsWith("#") ? val : "#2dd4bf"}
                      onChange={(e) => setter(e.target.value)}
                    />
                    <span className="mono-path">{val}</span>
                  </div>
                </label>
              ))}
            </div>

            <div className="modal-actions">
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => setTab("themes")}
              >
                Back
              </button>
              <button
                type="submit"
                className="btn btn-primary"
                disabled={busy || !themeName.trim()}
              >
                {busy ? "Saving…" : "Save to themes/<slug>/manifest.json"}
              </button>
            </div>
          </form>
        )}

        {tab === "preferences" && (
          <form onSubmit={(e) => void handleSavePreferences(e)}>
            <div className="visual-form-grid">
              <div className="field">
                <label>Workspace Name</label>
                <input
                  type="text"
                  value={workspaceName}
                  onChange={(e) => setWorkspaceName(e.target.value)}
                />
              </div>

              <div className="field">
                <label>UI Density</label>
                <select
                  value={density}
                  onChange={(e) => setDensity(e.target.value)}
                >
                  <option value="compact">Compact</option>
                  <option value="comfortable">Comfortable (default)</option>
                  <option value="spacious">Spacious</option>
                </select>
              </div>

              <div className="field">
                <label>CEO Stale Threshold (days)</label>
                <input
                  type="number"
                  min={1}
                  max={90}
                  value={staleDays}
                  onChange={(e) => setStaleDays(Number(e.target.value))}
                />
              </div>

              <div className="field">
                <label>Global Accent Override</label>
                <div className="row-actions">
                  <input
                    type="color"
                    className="color-picker-mini"
                    value={accentOverride || "#2dd4bf"}
                    onChange={(e) => setAccentOverride(e.target.value)}
                  />
                  <input
                    type="text"
                    value={accentOverride}
                    onChange={(e) => setAccentOverride(e.target.value)}
                    placeholder="Theme default"
                    style={{ flex: 1 }}
                  />
                  {accentOverride && (
                    <button
                      type="button"
                      className="btn btn-sm btn-ghost"
                      onClick={() => setAccentOverride("")}
                    >
                      Reset
                    </button>
                  )}
                </div>
              </div>
            </div>

            <div className="modal-actions">
              <button
                type="submit"
                className="btn btn-primary"
                disabled={busy}
              >
                {busy ? "Saving…" : "Save preferences"}
              </button>
            </div>
          </form>
        )}
      </div>
    </div>
  );
}
