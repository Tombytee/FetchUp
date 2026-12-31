import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type ApiError, type Settings, type UpdateStatus } from "./api";

/** One source of truth for the update banner, footer and settings panel. */
export function useUpdater() {
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [installing, setInstalling] = useState(false);

  useEffect(() => {
    let alive = true;
    const unlisten = listen<UpdateStatus>("update-status", (e) => setStatus(e.payload));
    unlisten.then(() => api.updateStatus()).then((s) => alive && setStatus(s));
    return () => { alive = false; unlisten.then((f) => f()); };
  }, []);

  // "Last checked" changes whenever a check finishes.
  useEffect(() => { api.getSettings().then(setSettings).catch(() => {}); }, [status?.state]);

  return {
    status,
    settings,
    /** For settings saved outside the updater, so every view stays in step. */
    apply: setSettings,
    error,
    installing,
    busy: status?.state === "checking" || status?.state === "downloading",
    check: () => api.checkUpdate().then(() => api.getSettings()).then(setSettings),
    save: (autoCheck: boolean, hours: number) =>
      api.saveSettings(autoCheck, hours).then(setSettings, (e: ApiError) => setError(e.message)),
    install: () => {
      setInstalling(true);
      setError(null);
      api.installUpdate().catch((e: ApiError) => { setError(e.message); setInstalling(false); });
    },
  };
}
export type Updater = ReturnType<typeof useUpdater>;
