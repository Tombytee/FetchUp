import type { Asset, Download } from "./api";
import Icon from "./Icon";

interface Props {
  asset: Asset;
  download?: Download;
  className: string;
  onDownload: (asset: Asset) => void;
  onShow: () => void;
}

export default function DownloadButton({ asset, download, className, onDownload, onShow }: Props) {
  const running = download?.state === "downloading" || download?.state === "paused";
  const percent = download && download.size > 0 ? Math.floor((download.received / download.size) * 100) : 0;
  const done = download?.state === "completed" && !download.missing;
  const failed = download?.state === "failed";
  const label =
    running ? (download.state === "paused" ? `Paused ${percent}%` : `${percent}% · View`)
    : done ? "Downloaded ✓"
    : failed ? "Failed · View"
    : "Download";
  // Anything already in the list opens it, so a second click can't fetch the file twice.
  const show = running || done || failed;
  return (
    <button
      className={`${className}${done ? " done" : ""}${failed ? " failed" : ""}`}
      title={show ? "Open the Downloads tab" : undefined}
      onClick={() => (show ? onShow() : onDownload(asset))}
    >
      {!done && <Icon name="download" />}{label}
    </button>
  );
}
