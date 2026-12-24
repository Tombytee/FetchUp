import { FormEvent, useEffect, useRef, useState } from "react";
import { api, type ApiError, type Result, type SystemInfo } from "./api";
import { useTheme } from "./useTheme";
import { useHistory } from "./history";
import { useUpdater } from "./useUpdater";
import AssetRow from "./AssetRow";
import SettingsDialog from "./SettingsDialog";
import UpdateBar from "./UpdateBar";

export default function App() {
  const [theme, setTheme] = useTheme();
  const [info, setInfo] = useState<[string, SystemInfo] | null>(null);
  const [input, setInput] = useState("");
  const [prereleases, setPrereleases] = useState(false);
  const [result, setResult] = useState<Result | null>(null);
  const [error, setError] = useState<ApiError | null>(null);
  const [loading, setLoading] = useState(false);
  const request = useRef(0);
  const field = useRef<HTMLInputElement>(null);
  const history = useHistory();
  const updater = useUpdater();
  const [settingsOpen, setSettingsOpen] = useState(false);

  useEffect(() => { api.appInfo().then(setInfo); }, []);

  const search = async (query: string, pre: boolean) => {
    if (!query.trim()) return;
    const id = ++request.current; // ignore stale responses
    setLoading(true);
    setError(null);
    try {
      const next = await api.lookup(query, pre);
      if (id === request.current) { setResult(next); history.add(next.repo); }
    } catch (e) {
      if (id === request.current) { setError(e as ApiError); setResult(null); }
    } finally {
      if (id === request.current) setLoading(false);
    }
  };

  const submit = (e: FormEvent) => { e.preventDefault(); search(input, prereleases); };
  const open = (url: string) => api.openLink(url).catch((e: ApiError) => setError(e));

  const paste = async () => {
    try {
      const text = (await api.readClipboard()).trim();
      setInput(text);
      setError(null);
      field.current?.focus();
    } catch (e) {
      setError(e as ApiError);
    }
  };

  const clear = () => {
    request.current++; // drop any request still in flight
    setInput("");
    setResult(null);
    setError(null);
    setLoading(false);
    field.current?.focus();
  };

  const release = result?.release;
  const top = release?.assets.filter((a) => a.recommended) ?? [];
  const rest = release?.assets.filter((a) => !a.recommended) ?? [];

  return (
    <div className="shell">
      <header>
        <div>
          <h1>FetchUp<i>.</i></h1>
          <p className="mono">{info ? `${info[1].os} · ${info[1].arch}` : "Detecting your PC…"}</p>
        </div>
        <button className="btn ghost" onClick={() => setSettingsOpen(true)}>Settings</button>
      </header>

      <form onSubmit={submit} className="search">
        <input
          ref={field}
          autoFocus
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder="owner/repo or GitHub link"
          aria-label="GitHub repository"
          spellCheck={false}
          enterKeyHint="search"
        />
        <button type="button" className="btn ghost" onClick={paste}>Paste</button>
        <button type="button" className="btn ghost" onClick={clear} disabled={!input && !result && !error}>Clear</button>
        <button className="btn filled" disabled={loading || !input.trim()}>Fetch</button>
      </form>

      <div className="options">
        <label className="check">
          <input
            type="checkbox"
            className="toggle"
            checked={prereleases}
            onChange={(e) => { setPrereleases(e.target.checked); if (result || loading) search(input, e.target.checked); }}
          />
          Include pre-releases
        </label>
        <span className="mono hint">Enter ↵ to fetch</span>
      </div>

      {history.items.length > 0 && (
        <nav className="recent" aria-label="Recent repositories">
          <span className="kicker">Recent</span>
          {history.items.map((repo) => (
            <span className="pill mono" key={repo}>
              <button onClick={() => { setInput(repo); search(repo, prereleases); }}>{repo}</button>
              <button aria-label={`Remove ${repo}`} onClick={() => history.remove(repo)}>×</button>
            </span>
          ))}
          <button className="link" onClick={history.clear}>Clear history</button>
        </nav>
      )}

      <main aria-live="polite">
        {loading && <div className="loader" aria-label="Loading" />}
        {error && <div className="notice error">{error.message}</div>}
        {!loading && !result && !error && <div className="empty">Paste a repository to grab its latest Windows build.</div>}

        {!loading && release && result && (
          <section key={result.repo + release.tag}>
            <div className="release-head">
              <div>
                <span className="kicker">
                  {release.prerelease ? "Pre-release" : "Latest release"}
                </span>
                <h2>{release.title}</h2>
                <p className="mono">
                  {result.repo} · {release.tag}
                  {release.published && ` · ${new Date(release.published).toLocaleDateString()}`}
                </p>
              </div>
              <button className="btn ghost" onClick={() => open(release.page)}>View release</button>
            </div>

            {release.assets.length === 0 && <div className="notice">This release has no downloadable files.</div>}
            {release.assets.length > 0 && top.length === 0 && (
              <div className="notice">No Windows build matched your PC. All files are listed below.</div>
            )}
            <ul>{top.map((a) => <AssetRow key={a.url} asset={a} onOpen={open} />)}</ul>
            {rest.length > 0 && (
              <details open={top.length === 0}>
                <summary>Other assets ({rest.length})</summary>
                <ul>{rest.map((a) => <AssetRow key={a.url} asset={a} onOpen={open} />)}</ul>
              </details>
            )}
          </section>
        )}
      </main>

      {info && <UpdateBar version={info[0]} updater={updater} />}
      <SettingsDialog open={settingsOpen} onClose={() => setSettingsOpen(false)} theme={theme} setTheme={setTheme} updater={updater} />
    </div>
  );
}
