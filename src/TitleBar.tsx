import { getCurrentWindow } from "@tauri-apps/api/window";
import Icon from "./Icon";

export default function TitleBar() {
  const win = () => getCurrentWindow();
  return (
    <div className="titlebar" data-tauri-drag-region>
      <span className="app-icon" data-tauri-drag-region><Icon name="download" /></span>
      <span data-tauri-drag-region>FetchUp</span>
      <div className="window-controls">
        <button aria-label="Minimize" onClick={() => win().minimize()}>
          <svg viewBox="0 0 10 10"><path d="M0 5h10" /></svg>
        </button>
        <button aria-label="Maximize" onClick={() => win().toggleMaximize()}>
          <svg viewBox="0 0 10 10"><rect x=".5" y=".5" width="9" height="9" rx="1" /></svg>
        </button>
        <button className="close" aria-label="Close" onClick={() => win().close()}>
          <svg viewBox="0 0 10 10"><path d="M0 0l10 10M10 0 0 10" /></svg>
        </button>
      </div>
    </div>
  );
}
