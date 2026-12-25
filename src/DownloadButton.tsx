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
  const label = !running ? "Download" : download.state === "paused" ? `Paused ${percent}%` : `${percent}% · View`;
  return (
    <button className={className} onClick={() => (running ? onShow() : onDownload(asset))}>
      <Icon name="download" />{label}
    </button>
  );
}
