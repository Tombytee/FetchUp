import { useEffect, useState } from "react";
import { api, type Asset } from "./api";

const size = (bytes: number) =>
  bytes >= 1 << 20 ? `${(bytes / (1 << 20)).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;

function CopyButton({ text, label, className }: { text: string; label: string; className: string }) {
  const [state, setState] = useState<"idle" | "done" | "failed">("idle");
  useEffect(() => {
    if (state === "idle") return;
    const t = setTimeout(() => setState("idle"), 1600);
    return () => clearTimeout(t);
  }, [state]);
  return (
    <button className={className} onClick={() => api.copyText(text).then(() => setState("done"), () => setState("failed"))}>
      {state === "done" ? "Copied ✓" : state === "failed" ? "Copy failed" : label}
    </button>
  );
}

export default function AssetRow({ asset, onOpen }: { asset: Asset; onOpen: (url: string) => void }) {
  return (
    <li className={`row ${asset.recommended ? "featured" : ""}`}>
      <div className="row-main">
        {asset.recommended && <span className="kicker">{asset.kind === "installer" ? "Installer" : "Portable"}</span>}
        <strong>{asset.name}</strong>
        <div className="mono meta">
          <span className="badge">{asset.arch ?? "any arch"}</span>
          <span>{size(asset.size)}</span>
          <span>{asset.downloads.toLocaleString()} downloads</span>
        </div>
        {asset.sha256 ? (
          <div className="mono hash">
            <span title={asset.sha256}>SHA-256 {asset.sha256.slice(0, 16)}…{asset.sha256.slice(-8)}</span>
            <CopyButton className="link" text={asset.sha256} label="Copy hash" />
          </div>
        ) : (
          <div className="mono hash">SHA-256 not published</div>
        )}
      </div>
      <div className="row-actions">
        <CopyButton className="btn ghost" text={asset.url} label="Copy link" />
        <button className={`btn ${asset.recommended ? "filled" : "ghost"}`} onClick={() => onOpen(asset.url)}>
          Download
        </button>
      </div>
    </li>
  );
}
