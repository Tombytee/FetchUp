import { useEffect, useState } from "react";
import { api, type Download } from "./api";
import type { Downloads } from "./useDownloads";

const bytes = (n: number) =>
  n >= 1 << 30 ? `${(n / (1 << 30)).toFixed(2)} GB`
  : n >= 1 << 20 ? `${(n / (1 << 20)).toFixed(1)} MB`
  : `${Math.round(n / 1024)} KB`;

const GROUPS = [
  ["Active", ["downloading", "paused"]],
  ["Failed and cancelled", ["failed", "cancelled"]],
  ["Completed", ["completed"]],
] as const;

const OPEN_LABEL = { install: "Install", run: "Run", open: "Open", none: null } as const;

function status(d: Download) {
  const progress = `${bytes(d.received)} of ${bytes(d.size)}`;
  switch (d.state) {
    case "downloading":
      if (d.size > 0 && d.received >= d.size) return "Verifying…";
      return `${progress} · ${d.speed ? `${bytes(d.speed)}/s` : "connecting…"}`;
    case "paused": return `Paused · ${progress}`;
    case "cancelled": return "Cancelled";
    case "failed": return d.error;
    case "completed":
      if (d.missing) return "File moved or deleted";
      return d.verified ? bytes(d.size) : `${bytes(d.size)} · No published checksum`;
  }
}

function Item({ d, downloads, onOpenLink }: { d: Download; downloads: Downloads; onOpenLink: (url: string) => void }) {
  const button = (label: string, action: Parameters<Downloads["act"]>[1], style = "ghost") => (
    <button className={`btn ${style}`} onClick={() => downloads.act(d.id, action)}>{label}</button>
  );
  const open = OPEN_LABEL[d.action];
  const unfinished = d.state !== "completed";
  return (
    <div className="panel dl">
      <div className="dl-top">
        <strong className="dl-name" title={d.path}>{d.name}</strong>
        <div className="dl-actions">
          {d.state === "downloading" && button("Pause", "pause")}
          {d.state === "paused" && button("Resume", "resume", "filled")}
          {(d.state === "failed" || d.state === "cancelled") && button("Retry", "resume", "filled")}
          {(d.state === "downloading" || d.state === "paused") && button("Cancel", "cancel")}
          {!unfinished && !d.missing && open && button(open, "open", "filled")}
          {!unfinished && !d.missing && button("Show in folder", "reveal")}
          {(d.state === "failed" || d.state === "cancelled") && (
            <button className="btn ghost" onClick={() => onOpenLink(d.url)}>Browser</button>
          )}
          {d.state !== "downloading" && button("Remove", "remove")}
        </div>
      </div>
      {unfinished && d.state !== "cancelled" && <progress max={d.size || 1} value={d.received} />}
      <div className="dl-status">
        {d.state === "completed" && d.verified && !d.missing && (
          <span className="status-badge" title="Matches the published SHA-256">Verified ✓</span>
        )}
        {d.state === "failed" && d.mismatch && <span className="status-badge warn">⚠ SHA-256 mismatch</span>}
        <span className={`mono ${d.state === "failed" || d.missing ? "bad-text" : ""}`}>{status(d)}</span>
      </div>
    </div>
  );
}

interface Props { downloads: Downloads; onOpenLink: (url: string) => void; linkError: string | null }

export default function DownloadsView({ downloads, onOpenLink, linkError }: Props) {
  const { items, error, refresh } = downloads;
  const [folder, setFolder] = useState("");
  useEffect(() => { refresh(); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { api.downloadFolder().then(setFolder).catch(() => {}); }, []);

  return (
    <div className="page">
      <div className="page-head">
        <div className="hero">
          <h1>Downloads</h1>
          <p className="saved-to">New files are saved to {folder || "your Downloads folder"}</p>
        </div>
        <button className="btn ghost" disabled={!items.some((d) => d.state === "completed")} onClick={downloads.clearCompleted}>
          Clear completed
        </button>
      </div>
      {(error ?? linkError) && <div className="notice panel error">{error ?? linkError}</div>}
      {items.length === 0 && <div className="empty panel"><strong>No downloads yet</strong><span>Files you download from a release appear here.</span></div>}
      {GROUPS.map(([title, states]) => {
        const group = items.filter((d) => (states as readonly string[]).includes(d.state));
        return group.length > 0 && (
          <section className="group" key={title}>
            <small>{title}</small>
            {group.map((d) => <Item key={d.id} d={d} downloads={downloads} onOpenLink={onOpenLink} />)}
          </section>
        );
      })}
    </div>
  );
}
