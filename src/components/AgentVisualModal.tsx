import { useState } from "react";
import { Agent, CharacterVisualSpec } from "../types";
import { PixelAvatar } from "./PixelAvatar";
import { AgentAvatarChip } from "./AgentAvatarChip";

interface AgentVisualModalProps {
  agent: Agent;
  onSave: (agentId: string, spec: CharacterVisualSpec) => Promise<void>;
  onClose: () => void;
}

const BODIES = [
  "hoodie",
  "blazer",
  "jacket",
  "sweater",
  "labcoat",
  "kimono",
  "tshirt",
];

const HAIR_STYLES = [
  "short",
  "long",
  "bob",
  "curly",
  "spiky",
  "bun",
  "ponytail",
  "bald",
];

const ACCESSORIES = [
  "none",
  "glasses",
  "headphones",
  "beanie",
  "cap",
  "beret",
  "visor",
  "scarf",
  "bowtie",
];

const PROPS = [
  "laptop",
  "coffee",
  "book",
  "tablet",
  "gamepad",
  "camera",
  "pen",
  "magnifying-glass",
  "clipboard",
  "none",
];

const PRIMARY_SWATCHES = [
  "#247b50",
  "#2dd4bf",
  "#2563eb",
  "#b45309",
  "#f59e0b",
  "#be123c",
  "#7c3aed",
  "#475569",
];

const SKIN_SWATCHES = [
  "#fde4c8",
  "#f1c27d",
  "#e0ac69",
  "#c68642",
  "#8d5524",
  "#5c3a21",
];

const HAIR_SWATCHES = [
  "#18181b",
  "#2c221e",
  "#6b4423",
  "#b45309",
  "#d97706",
  "#9f1239",
  "#e4e4e7",
  "#2563eb",
];

export function AgentVisualModal({
  agent,
  onSave,
  onClose,
}: AgentVisualModalProps) {
  const [spec, setSpec] = useState<CharacterVisualSpec>({
    ...agent.visualSpec,
  });
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const previewAgent: Agent = {
    ...agent,
    visualSpec: spec,
  };

  function update<K extends keyof CharacterVisualSpec>(
    key: K,
    value: CharacterVisualSpec[K]
  ) {
    setSpec((prev) => ({ ...prev, [key]: value }));
  }

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSave(agent.id, spec);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal modal-wide"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label={`Customize ${agent.name} visual`}
      >
        <div className="modal-head-row">
          <div>
            <h2>Customize Agent Visual · {agent.name}</h2>
            <p className="feed-sub">
              Saved as plain JSON in{" "}
              <span className="mono-path">agents/{agent.id}.json</span>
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

        <div className="visual-preview-strip">
          <div className="visual-preview-box">
            <span className="section-meta">Pixel Office</span>
            <PixelAvatar spec={spec} state={agent.state} size={72} />
          </div>
          <div className="visual-preview-box visual-preview-chip-box">
            <span className="section-meta">Mission Control</span>
            <AgentAvatarChip agent={previewAgent} />
          </div>
        </div>

        <form onSubmit={(e) => void handleSubmit(e)}>
          <div className="visual-form-grid">
            <div className="field">
              <label>Body / Outfit</label>
              <select
                value={spec.body}
                onChange={(e) => update("body", e.target.value)}
              >
                {BODIES.map((b) => (
                  <option key={b} value={b}>
                    {b}
                  </option>
                ))}
              </select>
            </div>

            <div className="field">
              <label>Hair style</label>
              <select
                value={spec.hairStyle}
                onChange={(e) => update("hairStyle", e.target.value)}
              >
                {HAIR_STYLES.map((h) => (
                  <option key={h} value={h}>
                    {h}
                  </option>
                ))}
              </select>
            </div>

            <div className="field">
              <label>Accessory</label>
              <select
                value={spec.accessory}
                onChange={(e) => update("accessory", e.target.value)}
              >
                {ACCESSORIES.map((a) => (
                  <option key={a} value={a}>
                    {a}
                  </option>
                ))}
              </select>
            </div>

            <div className="field">
              <label>Prop</label>
              <select
                value={spec.prop}
                onChange={(e) => update("prop", e.target.value)}
              >
                {PROPS.map((p) => (
                  <option key={p} value={p}>
                    {p}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div className="visual-form-grid">
            <div className="field">
              <label>Primary colour</label>
              <div className="colour-row">
                {PRIMARY_SWATCHES.map((hex) => (
                  <button
                    key={hex}
                    type="button"
                    className={`colour-chip ${
                      spec.primaryColour.toLowerCase() === hex ? "selected" : ""
                    }`}
                    style={{ backgroundColor: hex }}
                    onClick={() => update("primaryColour", hex)}
                    title={hex}
                  />
                ))}
                <input
                  type="color"
                  className="color-picker-mini"
                  value={spec.primaryColour}
                  onChange={(e) => update("primaryColour", e.target.value)}
                  aria-label="Custom primary colour"
                />
              </div>
            </div>

            <div className="field">
              <label>Secondary colour</label>
              <div className="colour-row">
                {PRIMARY_SWATCHES.map((hex) => (
                  <button
                    key={hex}
                    type="button"
                    className={`colour-chip ${
                      spec.secondaryColour.toLowerCase() === hex
                        ? "selected"
                        : ""
                    }`}
                    style={{ backgroundColor: hex }}
                    onClick={() => update("secondaryColour", hex)}
                    title={hex}
                  />
                ))}
                <input
                  type="color"
                  className="color-picker-mini"
                  value={spec.secondaryColour}
                  onChange={(e) => update("secondaryColour", e.target.value)}
                  aria-label="Custom secondary colour"
                />
              </div>
            </div>

            <div className="field">
              <label>Skin tone</label>
              <div className="colour-row">
                {SKIN_SWATCHES.map((hex) => (
                  <button
                    key={hex}
                    type="button"
                    className={`colour-chip ${
                      spec.skinTone.toLowerCase() === hex ? "selected" : ""
                    }`}
                    style={{ backgroundColor: hex }}
                    onClick={() => update("skinTone", hex)}
                    title={hex}
                  />
                ))}
              </div>
            </div>

            <div className="field">
              <label>Hair colour</label>
              <div className="colour-row">
                {HAIR_SWATCHES.map((hex) => (
                  <button
                    key={hex}
                    type="button"
                    className={`colour-chip ${
                      spec.hairColour.toLowerCase() === hex ? "selected" : ""
                    }`}
                    style={{ backgroundColor: hex }}
                    onClick={() => update("hairColour", hex)}
                    title={hex}
                  />
                ))}
              </div>
            </div>
          </div>

          <div className="modal-actions">
            <button
              type="button"
              className="btn btn-ghost"
              onClick={onClose}
              disabled={saving}
            >
              Cancel
            </button>
            <button
              type="submit"
              className="btn btn-primary"
              disabled={saving}
            >
              {saving ? "Saving…" : "Save visual"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
