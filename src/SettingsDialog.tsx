import { useEffect, useRef, useState } from "react";
import { api, type ApiError, type Settings } from "./api";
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
}

export default function SettingsDialog({ open, onClose, theme, setTheme, updater }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const { settings, status, busy } = updater;
  const [folder, setFolder] = useState("");
  const [picking, setPicking] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setProblem(null);
    api.downloadFolder().then(setFolder).catch(() => {});
  }, [open, settings?.download_dir]);

  const change = (job: Promise<Settings | null>) => {
    setProblem(null);
    return job.then((s) => s && updater.apply(s), (e: ApiError) => setProblem(e.message));
  };
  const chooseFolder = () => {
    setPicking(true);
    change(api.chooseDownloadFolder()).finally(() => setPicking(false));
  };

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

        {settings && (
          <>
            <label className="setting">
              <div>
                <span>Auto-paste copied link</span>
                <small>Fills in a copied GitHub link when FetchUp opens</small>
              </div>
              <input type="checkbox" className="toggle" checked={settings.auto_paste}
                onChange={(e) => change(api.setAutoPaste(e.target.checked))} />
            </label>
            <div className="setting">
              <div className="folder">
                <span>Save downloads to</span>
                <small title={folder}>{folder}</small>
              </div>
              <div className="folder-actions">
                {settings.download_dir && (
                  <button className="link" onClick={() => change(api.resetDownloadFolder())}>Use default</button>
                )}
                <button className="btn ghost" onClick={chooseFolder} disabled={picking}>Change…</button>
              </div>
            </div>
            {problem && <div className="setting error-text" role="alert">{problem}</div>}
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
