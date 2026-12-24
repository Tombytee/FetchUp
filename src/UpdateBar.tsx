import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type ApiError, type UpdateStatus } from "./api";

export default function UpdateBar({ version }: { version: string }) {
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [installing, setInstalling] = useState(false);

  useEffect(() => {
    let alive = true;
    const unlisten = listen<UpdateStatus>("update-status", (e) => setStatus(e.payload));
    unlisten.then(() => api.updateStatus()).then((s) => alive && setStatus(s));
    api.updateOutcome().then((o) => {
      if (o) setToast(o.ok ? `You are updated to v${o.version} 🎉` : "The update didn't finish. You can try again.");
    });
    return () => { alive = false; unlisten.then((f) => f()); };
  }, []);

  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(null), 7000);
    return () => clearTimeout(t);
  }, [toast]);

  const install = () => {
    setInstalling(true);
    setError(null);
    api.installUpdate().catch((e: ApiError) => { setError(e.message); setInstalling(false); });
  };

  const busy = status?.state === "checking" || status?.state === "downloading";

  return (
    <>
      {status?.state === "downloading" && (
        <div className="banner" role="status">
          <span>Downloading v{status.version} · {status.percent}%</span>
          <progress max={100} value={status.percent} />
        </div>
      )}
      {status?.state === "ready" && (
        <div className="banner ready" role="status">
          <span>{error ?? `Version ${status.version} is ready.`}</span>
          <button className="btn filled" onClick={install} disabled={installing}>
            {installing ? "Installing…" : "Install Update"}
          </button>
        </div>
      )}
      <footer>
        <span>FetchUp v{version}</span>
        {status?.state === "current" && <span>· Up to date</span>}
        {status?.state === "error" && <span>· {status.message}</span>}
        <button className="link" disabled={busy} onClick={() => api.checkUpdate()}>
          {status?.state === "checking" ? "Checking…" : "Check for updates"}
        </button>
      </footer>
      {toast && <div className="toast" role="alert">{toast}</div>}
    </>
  );
}
