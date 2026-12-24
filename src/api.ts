import { invoke } from "@tauri-apps/api/core";

export type Kind = "installer" | "portable" | "other";
export interface Asset {
  name: string; size: number; downloads: number; url: string;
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

export const api = {
  appInfo: () => invoke<[string, SystemInfo]>("app_info"),
  lookup: (input: string, prereleases: boolean) => invoke<Result>("lookup", { input, prereleases }),
  openLink: (url: string) => invoke<void>("open_link", { url }),
  updateStatus: () => invoke<UpdateStatus>("update_status"),
  checkUpdate: () => invoke<void>("check_update"),
  installUpdate: () => invoke<void>("install_update"),
  updateOutcome: () => invoke<{ ok: boolean; version: string } | null>("update_outcome"),
};
