import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";

export type Theme = "light" | "system" | "dark";

function saved(): Theme {
  try {
    const v = localStorage.getItem("theme");
    if (v === "light" || v === "dark") return v;
  } catch { /* storage unavailable */ }
  return "system";
}

export function useTheme() {
  const [theme, setTheme] = useState<Theme>(saved);
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      document.documentElement.dataset.theme =
        theme === "system" ? (media.matches ? "dark" : "light") : theme;
    };
    apply();
    // Keeps the native Windows title bar in step (null follows the system).
    getCurrentWindow().setTheme(theme === "system" ? null : theme).catch(() => {});
    try { localStorage.setItem("theme", theme); } catch { /* ignore */ }
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [theme]);
  return [theme, setTheme] as const;
}
