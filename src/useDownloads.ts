import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type ApiError, type Asset, type Download, type DownloadAction } from "./api";

export function useDownloads() {
  const [items, setItems] = useState<Download[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    const unlisten = listen<Download[]>("downloads", (e) => setItems(e.payload));
    unlisten.then(() => api.listDownloads()).then((list) => alive && setItems(list));
    // Files can be deleted while the app is in the background.
    const recheck = () => api.listDownloads().then((list) => alive && setItems(list));
    window.addEventListener("focus", recheck);
    return () => { alive = false; window.removeEventListener("focus", recheck); unlisten.then((f) => f()); };
  }, []);

  const run = (job: Promise<void>) => {
    setError(null);
    job.catch((e: ApiError) => setError(e.message));
  };

  return {
    items,
    error,
    /** Newest entry for a file (the list is newest first). */
    find: (url: string) => items.find((d) => d.url === url),
    start: (asset: Asset) => run(api.startDownload(asset)),
    act: (id: number, action: DownloadAction) => run(api.downloadAction(id, action)),
    clearCompleted: () => run(api.clearCompleted()),
    /** Picks up files that were moved or deleted outside the app. */
    refresh: () => api.listDownloads().then(setItems),
  };
}
export type Downloads = ReturnType<typeof useDownloads>;
