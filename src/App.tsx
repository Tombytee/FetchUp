import { FormEvent, useEffect, useRef, useState } from "react";
import { api, type ApiError, type Result, type SystemInfo } from "./api";
import { useTheme } from "./useTheme";
import { useHistory } from "./history";
import { useUpdater } from "./useUpdater";
import AssetRow from "./AssetRow";
import SettingsDialog from "./SettingsDialog";
import UpdateBar from "./UpdateBar";
import TitleBar from "./TitleBar";
import Icon from "./Icon";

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

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!input.trim()) field.current?.focus();
    search(input, prereleases);
  };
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

  const togglePrereleases = (on: boolean) => {
    setPrereleases(on);
    if (result || loading) search(input, on);
  };
  const os = info?.[1].os.replace("(build", "(Build");

  return (
    <div className="app">
      <TitleBar />
      <div className="scroll">
        <header>
          <div>
            <h1>FetchUp<i /></h1>
            <p className="mono">{info ? <>{os}<span className="dot">{info[1].arch}</span></> : "Detecting your PC…"}</p>
          </div>
          <button className="btn ghost settings" onClick={() => setSettingsOpen(true)}>
            <Icon name="gear" />Settings
          </button>
        </header>

        <form onSubmit={submit} className="search">
          <div className="field">
            <Icon name="repo" />
            <input
              ref={field}
              autoFocus
              value={input}
              onChange={(e) => setInput(e.target.value)}
              placeholder="Enter GitHub repo URL or owner/repo..."
              aria-label="GitHub repository"
              spellCheck={false}
              enterKeyHint="search"
            />
            <button type="button" className="field-btn paste" onClick={paste}><Icon name="clipboard" />Paste</button>
            <span className="vr" />
            <button type="button" className="field-btn" onClick={clear}><Icon name="close" />Clear</button>
          </div>
          <button className="btn filled fetch" disabled={loading}><Icon name="play" />Fetch</button>
        </form>

        <div className="recent">
          {history.items.length > 0 && (
            <nav aria-label="Recent repositories">
              <span className="recent-label"><Icon name="clock" />Recent:</span>
              {history.items.map((repo) => (
                <span className="chip" key={repo}>
                  <button onClick={() => { setInput(repo); search(repo, prereleases); }}><Icon name="clock" />{repo}</button>
                  <button className="remove" aria-label={`Remove ${repo}`} onClick={() => history.remove(repo)}>×</button>
                </span>
              ))}
            </nav>
          )}
          <span className="hint">Enter ↵ to fetch</span>
        </div>

        <main aria-live="polite">
          {loading && <div className="loader" aria-label="Loading" />}
          {error && <div className="notice error">{error.message}</div>}
          {!loading && !result && !error && <div className="empty">Paste a repository to grab its latest Windows build.</div>}

          {!loading && release && result && (
            <section key={result.repo + release.tag}>
              <div className="release-head">
                <div>
                  <span className="section-label big">
                    <Icon name="bolt" />{release.prerelease ? "Pre-release" : "Latest Release"}
                  </span>
                  <div className="title-line">
                    <h2>{release.title}</h2>
                    <span className={`status-badge ${release.prerelease ? "pre" : ""}`}>
                      {release.prerelease ? "Pre-release" : "Latest"}
                    </span>
                  </div>
                  <p className="mono">
                    {result.repo}<span className="dot">{release.tag}</span>
                    {release.published && <span className="dot">{new Date(release.published).toLocaleDateString()}</span>}
                  </p>
                </div>
                <button className="btn ghost" onClick={() => open(release.page)}>
                  <Icon name="eye" />View release<Icon name="arrow" />
                </button>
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
      </div>

      {info && <UpdateBar version={info[0]} updater={updater} loading={loading} />}
      <SettingsDialog
        open={settingsOpen} onClose={() => setSettingsOpen(false)} theme={theme} setTheme={setTheme} updater={updater}
        prereleases={prereleases} setPrereleases={togglePrereleases}
        hasHistory={history.items.length > 0} clearHistory={history.clear}
      />
    </div>
  );
}
