import { useEffect, useState } from "react";
import { api } from "../api";
import { CommunityManifests, PresetManifest } from "../types";

interface PresetSwitcherModalProps {
  activePresetId: string;
  onSelectPreset: (presetId: string) => Promise<void>;
  onClose: () => void;
}

export function PresetSwitcherModal({
  activePresetId,
  onSelectPreset,
  onClose,
}: PresetSwitcherModalProps) {
  const [manifests, setManifests] = useState<CommunityManifests | null>(null);
  const [loading, setLoading] = useState(true);
  const [savingId, setSavingId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let mounted = true;
    api
      .listCommunityManifests()
      .then((data) => {
        if (mounted) {
          setManifests(data);
          setLoading(false);
        }
      })
      .catch((err) => {
        if (mounted) {
          setError(String(err));
          setLoading(false);
        }
      });
    return () => {
      mounted = false;
    };
  }, []);

  async function handleChoose(preset: PresetManifest) {
    if (preset.id === activePresetId) return;
    setSavingId(preset.id);
    setError(null);
    try {
      await onSelectPreset(preset.id);
    } catch (err) {
      setError(String(err));
    } finally {
      setSavingId(null);
    }
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal modal-wide"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Workspace Presets"
      >
        <div className="modal-head-row">
          <div>
            <h2>Workspace Presets & Themes</h2>
            <p className="feed-sub">
              Swap the entire visual skin from{" "}
              <span className="mono-path">presets/*/manifest.json</span> and{" "}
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

        {error && <div className="error-banner">{error}</div>}

        {loading ? (
          <p className="page-sub">Loading presets…</p>
        ) : (
          <div className="preset-list">
            {(manifests?.presets ?? []).map((preset) => {
              const isActive = preset.id === activePresetId;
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
                        <span className="actor-tag">v{preset.version}</span>
                        {isActive && (
                          <span className="feed-badge">Active</span>
                        )}
                      </div>
                      <p className="card-desc">{preset.description}</p>
                    </div>
                    <button
                      type="button"
                      className={`btn btn-sm ${
                        isActive ? "btn-ghost" : "btn-primary"
                      }`}
                      disabled={isActive || savingId !== null}
                      onClick={() => void handleChoose(preset)}
                    >
                      {isActive
                        ? "Selected"
                        : savingId === preset.id
                          ? "Switching…"
                          : "Use preset"}
                    </button>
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

            {manifests &&
              (manifests.skills.length > 0 || manifests.themes.length > 0) && (
                <div className="community-summary">
                  <span className="section-meta">
                    Community packs detected: {manifests.skills.length} skill
                    {manifests.skills.length === 1 ? "" : "s"},{" "}
                    {manifests.themes.length} theme
                    {manifests.themes.length === 1 ? "" : "s"}
                  </span>
                </div>
              )}
          </div>
        )}
      </div>
    </div>
  );
}
