import { FormEvent, useEffect, useRef, useState } from "react";
import { api, type ApiError, type Asset, type Result, type SystemInfo } from "./api";
import { useTheme, type Theme } from "./useTheme";
import UpdateBar from "./UpdateBar";

const THEMES: Theme[] = ["light", "system", "dark"];

const size = (bytes: number) =>
  bytes >= 1 << 20 ? `${(bytes / (1 << 20)).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;

function AssetCard({ asset, onOpen }: { asset: Asset; onOpen: (url: string) => void }) {
  return (
    <li className={`card ${asset.recommended ? asset.kind : "compact"}`}>
      <div className="meta">
        {asset.recommended && <span className="chip">{asset.kind === "installer" ? "Installer" : "Portable"}</span>}
        <strong>{asset.name}</strong>
        <small>
          {size(asset.size)}
          {asset.arch && ` · ${asset.arch}`} · {asset.downloads.toLocaleString()} downloads
        </small>
      </div>
      <button className={`btn ${asset.recommended ? "filled" : "tonal"}`} onClick={() => onOpen(asset.url)}>
        Download
      </button>
    </li>
  );
}

export default function App() {
  const [theme, setTheme] = useTheme();
  const [info, setInfo] = useState<[string, SystemInfo] | null>(null);
  const [input, setInput] = useState("");
  const [prereleases, setPrereleases] = useState(false);
  const [result, setResult] = useState<Result | null>(null);
  const [error, setError] = useState<ApiError | null>(null);
  const [loading, setLoading] = useState(false);
  const request = useRef(0);

  useEffect(() => { api.appInfo().then(setInfo); }, []);

  const search = async (query: string, pre: boolean) => {
    if (!query.trim()) return;
    const id = ++request.current; // ignore stale responses
    setLoading(true);
    setError(null);
    try {
      const next = await api.lookup(query, pre);
      if (id === request.current) setResult(next);
    } catch (e) {
      if (id === request.current) { setError(e as ApiError); setResult(null); }
    } finally {
      if (id === request.current) setLoading(false);
    }
  };

  const submit = (e: FormEvent) => { e.preventDefault(); search(input, prereleases); };
  const open = (url: string) => api.openLink(url).catch((e: ApiError) => setError(e));

  const release = result?.release;
  const top = release?.assets.filter((a) => a.recommended) ?? [];
  const rest = release?.assets.filter((a) => !a.recommended) ?? [];

  return (
    <div className="shell">
      <header>
        <div>
          <h1>FetchUp</h1>
          <p>{info ? `${info[1].os} · ${info[1].arch}` : "Detecting your PC…"}</p>
        </div>
        <div className="segmented" role="radiogroup" aria-label="Theme" style={{ "--i": THEMES.indexOf(theme) } as React.CSSProperties}>
          {THEMES.map((t) => (
            <button key={t} role="radio" aria-checked={theme === t} onClick={() => setTheme(t)}>
              {t[0].toUpperCase() + t.slice(1)}
            </button>
          ))}
        </div>
      </header>

      <form onSubmit={submit} className="search">
        <input
          autoFocus
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder="owner/repo or GitHub link"
          aria-label="GitHub repository"
          spellCheck={false}
        />
        <button className="btn filled" disabled={loading || !input.trim()}>Fetch</button>
      </form>
      <label className="switch">
        <input
          type="checkbox"
          checked={prereleases}
          onChange={(e) => { setPrereleases(e.target.checked); search(input, e.target.checked); }}
        />
        <span /> Include pre-releases
      </label>

      <main aria-live="polite">
        {loading && <div className="loader" aria-label="Loading" />}
        {error && <div className="notice error">{error.message}</div>}
        {!loading && !result && !error && <div className="empty">Paste a repository to grab its latest Windows build.</div>}

        {!loading && release && result && (
          <section key={result.repo + release.tag}>
            <div className="release-head">
              <div>
                <h2>{release.title}</h2>
                <p>
                  {result.repo} · {release.tag}
                  {release.published && ` · ${new Date(release.published).toLocaleDateString()}`}
                </p>
              </div>
              {release.prerelease && <span className="chip warn">Pre-release</span>}
              <button className="btn tonal" onClick={() => open(release.page)}>View release</button>
            </div>

            {release.assets.length === 0 && <div className="notice">This release has no downloadable files.</div>}
            {release.assets.length > 0 && top.length === 0 && (
              <div className="notice">No Windows build matched your PC. All files are listed below.</div>
            )}
            <ul>{top.map((a) => <AssetCard key={a.url} asset={a} onOpen={open} />)}</ul>
            {rest.length > 0 && (
              <details open={top.length === 0}>
                <summary>Other assets ({rest.length})</summary>
                <ul>{rest.map((a) => <AssetCard key={a.url} asset={a} onOpen={open} />)}</ul>
              </details>
            )}
          </section>
        )}
      </main>

      {info && <UpdateBar version={info[0]} />}
    </div>
  );
}
