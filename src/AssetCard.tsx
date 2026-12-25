import type { CSSProperties, PointerEvent } from "react";
import type { Asset } from "./api";
import { CopyButton, size } from "./AssetRow";
import Icon from "./Icon";

/** Moves the soft spotlight to wherever the cursor is. */
const glow = (e: PointerEvent<HTMLElement>) => {
  const box = e.currentTarget.getBoundingClientRect();
  e.currentTarget.style.setProperty("--x", `${e.clientX - box.left}px`);
  e.currentTarget.style.setProperty("--y", `${e.clientY - box.top}px`);
};

interface Props { asset: Asset; primary: boolean; onOpen: (url: string) => void }

export default function AssetCard({ asset, primary, onOpen }: Props) {
  const installer = asset.kind === "installer";
  return (
    <article className={`build glass ${asset.kind}`} onPointerMove={glow} style={{ "--x": "50%", "--y": "0%" } as CSSProperties}>
      <div className="build-top">
        <span className="build-icon"><Icon name={installer ? "box" : "laptop"} /></span>
        <div>
          <h3>{installer ? "Installer" : "Portable"}</h3>
          <small>{installer ? "Installs on this PC" : "Runs without installing"}</small>
        </div>
      </div>

      <strong className="file">{asset.name}</strong>
      <div className="facts mono">
        <span>{asset.arch ?? "any arch"}</span>
        <span>{size(asset.size)}</span>
        <span>{asset.downloads.toLocaleString()} downloads</span>
      </div>
      <div className="hash mono">
        {asset.sha256 ? (
          <>
            <span title={asset.sha256}>SHA-256 {asset.sha256.slice(0, 10)}…{asset.sha256.slice(-6)}</span>
            <CopyButton className="link" text={asset.sha256} label="Copy hash" />
          </>
        ) : (
          <span>SHA-256 not published</span>
        )}
      </div>

      <div className="build-actions">
        <button className={`btn ${primary ? "filled" : "soft"}`} onClick={() => onOpen(asset.url)}><Icon name="download" />Download</button>
        <CopyButton className="btn ghost" text={asset.url} label="Copy link" icon="link" />
      </div>
    </article>
  );
}
