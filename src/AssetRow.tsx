import { useEffect, useState } from "react";
import { api, type Asset } from "./api";
import Icon from "./Icon";

const size = (bytes: number) =>
  bytes >= 1 << 20 ? `${(bytes / (1 << 20)).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;

function CopyButton({ text, label, className, icon }: { text: string; label: string; className: string; icon?: "link" }) {
  const [state, setState] = useState<"idle" | "done" | "failed">("idle");
  useEffect(() => {
    if (state === "idle") return;
    const t = setTimeout(() => setState("idle"), 1600);
    return () => clearTimeout(t);
  }, [state]);
  return (
    <button className={className} onClick={() => api.copyText(text).then(() => setState("done"), () => setState("failed"))}>
      {icon && <Icon name={state === "done" ? "check" : icon} />}
      {state === "done" ? "Copied" : state === "failed" ? "Copy failed" : label}
    </button>
  );
}

export default function AssetRow({ asset, onOpen }: { asset: Asset; onOpen: (url: string) => void }) {
  const featured = asset.recommended;
  return (
    <li className="row">
      <div className="row-main">
        {featured && (
          <span className="section-label">
            <Icon name={asset.kind === "installer" ? "box" : "laptop"} />
            {asset.kind === "installer" ? "Installer" : "Portable"}
          </span>
        )}
        <strong>{asset.name}</strong>
        <div className="mono meta">
          <span className="badge">{asset.arch ?? "any"}</span>
          <span>{size(asset.size)}</span>
          <span className="dot">{asset.downloads.toLocaleString()} downloads</span>
          {asset.sha256 ? (
            <>
              <span className="dot" title={asset.sha256}>SHA-256: {asset.sha256.slice(0, 16)}...{asset.sha256.slice(-8)}</span>
              <CopyButton className="link copy-hash" text={asset.sha256} label="Copy hash" />
            </>
          ) : (
            <span className="dot">SHA-256 not published</span>
          )}
        </div>
      </div>
      <div className="row-actions">
        <CopyButton className="btn ghost" text={asset.url} label="Copy link" icon="link" />
        <button className={`btn ${featured ? "filled" : "ghost"}`} onClick={() => onOpen(asset.url)}>
          <Icon name="download" />Download
        </button>
      </div>
    </li>
  );
}
