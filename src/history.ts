import { useState } from "react";

const KEY = "recent-repos";
const LIMIT = 8;

function load(): string[] {
  try {
    const list: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(list) ? list.filter((x): x is string => typeof x === "string").slice(0, LIMIT) : [];
  } catch {
    return [];
  }
}

export function useHistory() {
  const [items, setItems] = useState(load);
  const change = (next: (prev: string[]) => string[]) =>
    setItems((prev) => {
      const list = next(prev).slice(0, LIMIT);
      try { localStorage.setItem(KEY, JSON.stringify(list)); } catch { /* keep in memory */ }
      return list;
    });
  const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
  return {
    items,
    add: (repo: string) => change((p) => [repo, ...p.filter((x) => !same(x, repo))]),
    remove: (repo: string) => change((p) => p.filter((x) => !same(x, repo))),
    clear: () => change(() => []),
  };
}
