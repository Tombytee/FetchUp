import { useEffect, useState } from "react";
import { api } from "./api";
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

  return (
    <>
      {status?.state === "downloading" && (
        <div className="banner" role="status">
          <span className="mono">Downloading v{status.version} · {status.percent}%</span>
          <progress max={100} value={status.percent} />
        </div>
      )}
      {status?.state === "ready" && (
        <div className="banner" role="status">
          <span>{error ?? `Version ${status.version} is ready.`}</span>
          <button className="btn filled" onClick={updater.install} disabled={installing}>
            {installing ? "Installing…" : "Install Update"}
          </button>
        </div>
      )}
      <footer className="mono">
        <span>FetchUp v{version}</span>
        {status?.state === "current" && <span>· up to date</span>}
        {status?.state === "error" && <span>· {status.message}</span>}
        <button className="link" disabled={busy} onClick={updater.check}>
          {status?.state === "checking" ? "Checking…" : "Check for updates"}
        </button>
      </footer>
      {toast && <div className="toast" role="alert">{toast}</div>}
    </>
  );
}
