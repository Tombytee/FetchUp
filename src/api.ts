import { invoke } from "@tauri-apps/api/core";

export type Kind = "installer" | "portable" | "other";
export interface Asset {
  name: string; size: number; downloads: number; url: string;
  sha256: string | null;
  kind: Kind; arch: "x64" | "x86" | "arm64" | null; recommended: boolean;
}
export interface Result {
  repo: string;
  has_prerelease: boolean;
  release: { tag: string; title: string; prerelease: boolean; published: string | null; page: string; assets: Asset[] };
}
export interface SystemInfo { os: string; arch: string }
export interface ApiError { kind: string; message: string }
export interface UpdateStatus {
  state: "idle" | "checking" | "downloading" | "ready" | "current" | "error";
  version: string | null; percent: number; message: string | null;
}

export interface Settings {
  auto_check: boolean; interval_hours: number; last_checked: number | null;
  auto_paste: boolean; download_dir: string | null;
}

export interface Download {
  id: number; name: string; url: string; size: number; received: number; speed: number;
  state: "downloading" | "paused" | "completed" | "failed" | "cancelled";
  error: string | null; path: string; mismatch: boolean; verified: boolean; missing: boolean;
  action: "install" | "run" | "open" | "none";
}
export type DownloadAction = "pause" | "resume" | "cancel" | "remove" | "open" | "reveal";

export const api = {
  startDownload: (a: Asset) => invoke<void>("download_start", { url: a.url, name: a.name, size: a.size, sha256: a.sha256 }),
  listDownloads: () => invoke<Download[]>("download_list"),
  downloadAction: (id: number, action: DownloadAction) => invoke<void>("download_action", { id, action }),
  clearCompleted: () => invoke<void>("download_clear_completed"),
  readClipboard: () => invoke<string>("read_clipboard"),
  copyText: (text: string) => invoke<void>("copy_text", { text }),
  getSettings: () => invoke<Settings>("get_settings"),
  setAutoPaste: (on: boolean) => invoke<Settings>("set_auto_paste", { on }),
  downloadFolder: () => invoke<string>("download_folder"),
  chooseDownloadFolder: () => invoke<Settings | null>("choose_download_folder"),
  resetDownloadFolder: () => invoke<Settings>("reset_download_folder"),
  ready: () => invoke<void>("ready"),
  saveSettings: (autoCheck: boolean, intervalHours: number) =>
    invoke<Settings>("save_settings", { autoCheck, intervalHours }),
  appInfo: () => invoke<[string, SystemInfo]>("app_info"),
  lookup: (input: string, prereleases: boolean) => invoke<Result>("lookup", { input, prereleases }),
  openLink: (url: string) => invoke<void>("open_link", { url }),
  updateStatus: () => invoke<UpdateStatus>("update_status"),
  checkUpdate: () => invoke<void>("check_update"),
  installUpdate: () => invoke<void>("install_update"),
  updateOutcome: () => invoke<{ ok: boolean; version: string } | null>("update_outcome"),
};
