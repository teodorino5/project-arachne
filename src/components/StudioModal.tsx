import { FormEvent, useState } from "react";
import { STUDIO_COLOURS, STUDIO_ICONS, Studio } from "../types";

interface StudioModalProps {
  initial?: Studio;
  onClose: () => void;
  onSave: (name: string, icon: string, colour: string) => Promise<void>;
}

export function StudioModal({ initial, onClose, onSave }: StudioModalProps) {
  const [name, setName] = useState(initial?.name ?? "");
  const [icon, setIcon] = useState(initial?.icon ?? STUDIO_ICONS[0]);
  const [colour, setColour] = useState(
    initial?.colour ?? STUDIO_COLOURS[0].value
  );
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    if (!name.trim()) {
      setError("Please enter a studio name.");
      return;
    }
    setSaving(true);
    setError(null);
    try {
      await onSave(name.trim(), icon, colour);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h2>{initial ? "Edit studio" : "New studio"}</h2>
        <form onSubmit={handleSubmit}>
          {error && <div className="error-banner">{error}</div>}

          <div className="field">
            <label htmlFor="studio-name">Name</label>
            <input
              id="studio-name"
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. KDP, Roblox Studio, Research"
              autoFocus
            />
          </div>

          <div className="field">
            <label>Colour</label>
            <div className="colour-row">
              {STUDIO_COLOURS.map((c) => (
                <button
                  key={c.value}
                  type="button"
                  aria-label={c.label}
                  className={`colour-chip ${colour === c.value ? "selected" : ""}`}
                  style={{ backgroundColor: c.value }}
                  onClick={() => setColour(c.value)}
                />
              ))}
            </div>
          </div>

          <div className="field">
            <label>Tag</label>
            <div className="colour-row">
              {STUDIO_ICONS.map((ic) => (
                <button
                  key={ic}
                  type="button"
                  className={`btn btn-sm ${icon === ic ? "btn-primary" : ""}`}
                  onClick={() => setIcon(ic)}
                >
                  {ic}
                </button>
              ))}
            </div>
          </div>

          <div className="modal-actions">
            <button type="button" className="btn" onClick={onClose}>
              Cancel
            </button>
            <button
              type="submit"
              className="btn btn-primary"
              disabled={saving}
            >
              {saving ? "Saving…" : initial ? "Save changes" : "Create studio"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
