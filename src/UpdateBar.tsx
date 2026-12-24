import { useEffect, useState } from "react";
import { api } from "./api";
import Icon from "./Icon";
import type { Updater } from "./useUpdater";

export default function UpdateBar({ version, updater, loading }: { version: string; updater: Updater; loading: boolean }) {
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
  const message =
    error ? error
    : ready ? `Version ${status.version} is ready to install.`
    : status?.state === "downloading" ? `Downloading v${status.version} · ${status.percent}%`
    : status?.state === "error" ? status.message
    : loading ? "Fetching..."
    : "Ready to fetch...";

  return (
    <>
      <footer>
        <span className={`dot-status ${error || status?.state === "error" ? "bad" : ""}`}>
          <Icon name={error || status?.state === "error" ? "alert" : "check"} />
        </span>
        <span className="footer-message" role="status">{message}</span>
        <span className="vr" />
        <button className="field-btn" disabled={busy} onClick={updater.check}>
          <Icon name="refresh" />{status?.state === "checking" ? "Checking..." : "Check for updates"}
        </button>
        <span className="vr" />
        <button className="btn filled install" onClick={updater.install} disabled={!ready || installing}
          title={ready ? undefined : "No update waiting"}>
          <Icon name="download" />{installing ? "Installing..." : "Install Update"}
        </button>
        <span className="version">v{version}</span>
      </footer>
      {toast && <div className="toast" role="alert">{toast}</div>}
    </>
  );
}
