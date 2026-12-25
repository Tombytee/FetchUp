import { useEffect, useRef } from "react";
import type { Theme } from "./useTheme";
import type { Updater } from "./useUpdater";

const THEMES: Theme[] = ["light", "system", "dark"];
const FREQUENCIES = [[0, "Off"], [1, "Hourly"], [6, "Every 6 hours"], [24, "Daily"]] as const;

interface Props {
  open: boolean;
  onClose: () => void;
  theme: Theme;
  setTheme: (t: Theme) => void;
  updater: Updater;
  snow: boolean;
  setSnow: (on: boolean) => void;
}

export default function SettingsDialog({ open, onClose, theme, setTheme, updater, snow, setSnow }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const { settings, status, busy } = updater;

  useEffect(() => {
    const d = ref.current!;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open]);

  const summary =
    status?.state === "checking" ? "Checking…"
    : status?.state === "downloading" ? `Downloading v${status.version} · ${status.percent}%`
    : status?.state === "ready" ? `v${status.version} ready to install`
    : status?.state === "error" ? status.message
    : status?.state === "current" ? "Up to date" : "Not checked this session";

  return (
    <dialog ref={ref} onClose={onClose} onClick={(e) => e.target === ref.current && onClose()} aria-label="Settings">
      <div className="sheet">
        <div className="setting">
          <h2>Settings</h2>
          <button className="btn ghost" onClick={onClose}>Done</button>
        </div>

        <div className="setting">
          <span>Theme</span>
          <div className="segmented" role="radiogroup" aria-label="Theme">
            {THEMES.map((t) => (
              <button key={t} role="radio" aria-checked={theme === t} onClick={() => setTheme(t)}>
                {t[0].toUpperCase() + t.slice(1)}
              </button>
            ))}
          </div>
        </div>

        <label className="setting">
          <div>
            <span>Winter effects</span>
            <small>
              {window.matchMedia("(prefers-reduced-motion: reduce)").matches
                ? "Paused: Windows animation effects are turned off"
                : "Snow that drifts away from your cursor. Click for a flurry."}
            </small>
          </div>
          <input type="checkbox" className="toggle" checked={snow} onChange={(e) => setSnow(e.target.checked)} />
        </label>

        {settings && (
          <>
            <label className="setting">
              <span>Check on startup</span>
              <input type="checkbox" className="toggle" checked={settings.auto_check}
                onChange={(e) => updater.save(e.target.checked, settings.interval_hours)} />
            </label>
            <label className="setting">
              <span>Check while open</span>
              <select value={settings.interval_hours}
                onChange={(e) => updater.save(settings.auto_check, Number(e.target.value))}>
                {FREQUENCIES.map(([value, label]) => <option key={value} value={value}>{label}</option>)}
              </select>
            </label>
          </>
        )}

        <div className="setting">
          <div>
            <span>{summary}</span>
            <small>
              Last checked: {settings?.last_checked ? new Date(settings.last_checked * 1000).toLocaleString() : "never"}
            </small>
          </div>
          {status?.state === "ready" ? (
            <button className="btn filled" onClick={updater.install} disabled={updater.installing}>Install Update</button>
          ) : (
            <button className="btn filled" onClick={updater.check} disabled={busy}>Check now</button>
          )}
        </div>
        {updater.error && <div className="setting error-text">{updater.error}</div>}
      </div>
    </dialog>
  );
}
