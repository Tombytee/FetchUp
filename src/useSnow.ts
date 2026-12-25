import { useState } from "react";

const KEY = "winter-effects";

export function useSnow() {
  const [on, setOn] = useState(() => {
    try { return localStorage.getItem(KEY) !== "off"; } catch { return true; }
  });
  const set = (next: boolean) => {
    setOn(next);
    try { localStorage.setItem(KEY, next ? "on" : "off"); } catch { /* this session only */ }
  };
  return [on, set] as const;
}
