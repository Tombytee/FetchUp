import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { api } from "./api";
import Icon from "./Icon";
import type { Updater } from "./useUpdater";

export default function UpdateBar({ version, updater }: { version: string; updater: Updater }) {
  const { status, error, installing, busy } = updater;
  const [toast, setToast] = useState<string | null>(null);

  useEffect(() => {
    api.updateOutcome().then((o) => {
      if (o) setToast(o.ok ? `You are updated to v${o.version} 🎉` : "The update didn't finish. You can try again.");
    });
  }, []);

  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(null), 7000);
    return () => clearTimeout(t);
  }, [toast]);

  const ready = status?.state === "ready";
  const bad = Boolean(error) || status?.state === "error";
  const message =
    error ? error
    : ready ? `v${status.version} is ready to install`
    : status?.state === "downloading" ? `Downloading v${status.version} · ${status.percent}%`
    : status?.state === "error" ? status.message
    : status?.state === "checking" ? "Checking for updates…"
    : status?.state === "current" ? "You're up to date"
    : "Update check pending";

  return (
    <>
      <div className={`update ${ready ? "ready" : ""} ${bad ? "bad" : ""}`}>
        <small>FetchUp v{version}</small>
        <span role="status">{message}</span>
        {status?.state === "downloading" && <progress max={100} value={status.percent} />}
        {ready ? (
          <button className="btn filled" onClick={updater.install} disabled={installing}>
            <Icon name="download" />{installing ? "Installing…" : "Install Update"}
          </button>
        ) : (
          <button className="link" disabled={busy} onClick={updater.check}>Check for updates</button>
        )}
      </div>
      {toast && createPortal(<div className="toast panel" role="alert">{toast}</div>, document.body)}
    </>
  );
}
