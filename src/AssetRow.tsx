import { useEffect, useState } from "react";
import { api, type Asset, type Download } from "./api";
import DownloadButton from "./DownloadButton";
import Icon from "./Icon";

export const size = (bytes: number) =>
  bytes >= 1 << 20 ? `${(bytes / (1 << 20)).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;

export function CopyButton({ text, label, className, icon }: { text: string; label: string; className: string; icon?: "link" }) {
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

interface Props {
  asset: Asset;
  download?: Download;
  onDownload: (asset: Asset) => void;
  onShowDownloads: () => void;
  onOpen: (url: string) => void;
}

export default function AssetRow({ asset, download, onDownload, onShowDownloads, onOpen }: Props) {
  return (
    <li className="row">
      <div className="row-main">
        <strong>{asset.name}</strong>
        <div className="mono">
          {asset.arch ?? "any arch"}<span className="dot">{size(asset.size)}</span>
          <span className="dot">{asset.downloads.toLocaleString()} downloads</span>
        </div>
        <div className="mono hash">
          {asset.sha256 ? (
            <>
              <span title={asset.sha256}>SHA-256 {asset.sha256.slice(0, 16)}…{asset.sha256.slice(-8)}</span>
              <CopyButton className="link" text={asset.sha256} label="Copy hash" />
            </>
          ) : (
            <span>SHA-256 not published</span>
          )}
        </div>
      </div>
      <div className="row-actions">
        <CopyButton className="btn ghost" text={asset.url} label="Copy link" icon="link" />
        <button className="btn ghost" onClick={() => onOpen(asset.url)}>Browser</button>
        <DownloadButton className="btn soft" asset={asset} download={download} onDownload={onDownload} onShow={onShowDownloads} />
      </div>
    </li>
  );
}
