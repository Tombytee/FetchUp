import { FormEvent, useEffect, useRef, useState } from "react";
import { api, type ApiError, type Result, type SystemInfo } from "./api";
import { useTheme } from "./useTheme";
import { useHistory } from "./history";
import { useUpdater } from "./useUpdater";
import AssetRow from "./AssetRow";
import AssetCard from "./AssetCard";
import SettingsDialog from "./SettingsDialog";
import UpdateBar from "./UpdateBar";
import TitleBar from "./TitleBar";
import logo from "./assets/logo.svg";
import Icon from "./Icon";
import Snow from "./Snow";
import { useSnow } from "./useSnow";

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
  const [snow, setSnow] = useSnow();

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
      {snow && <Snow />}
      <div className="aurora" aria-hidden="true"><i /><i /><i /></div>
      <TitleBar />
      <div className="body">
        <aside className="glass sidebar">
          <div className="brand">
            <img src={logo} alt="" />
            <div><strong>FetchUp</strong><small>Release fetcher</small></div>
          </div>

          <div className="pc">
            <small>This PC</small>
            <strong>{os ? os.replace(/ \(.*/, "") : "Detecting…"}</strong>
            {info && <span className="mono">{os?.match(/\((.*)\)/)?.[1]}<span className="dot">{info[1].arch}</span></span>}
          </div>

          <nav className="recent" aria-label="Recent repositories">
            <div className="recent-head">
              <small>Recent</small>
              {history.items.length > 0 && <button className="link" onClick={history.clear}>Clear history</button>}
            </div>
            {history.items.length === 0 && <p>Repos you fetch show up here.</p>}
            {history.items.map((repo) => (
              <span className={`repo ${result?.repo === repo ? "active" : ""}`} key={repo}>
                <button title={repo} onClick={() => { setInput(repo); search(repo, prereleases); }}>
                  <Icon name="repo" /><span>{repo}</span>
                </button>
                <button className="remove" aria-label={`Remove ${repo}`} onClick={() => history.remove(repo)}>×</button>
              </span>
            ))}
          </nav>

          {info && <UpdateBar version={info[0]} updater={updater} />}
          <button className="btn ghost settings" onClick={() => setSettingsOpen(true)}><Icon name="gear" />Settings</button>
        </aside>

        <div className="scroll">
          <div className="page">
            <div className="hero">
              <h1>Grab the <em>right build.</em></h1>
              <p>Paste any public GitHub repo and get the Windows download made for this PC.</p>
            </div>
          <form onSubmit={submit} className="search glass">
            <div className="field">
              <Icon name="repo" />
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
              <button type="button" className="tool" title="Paste" onClick={paste}><Icon name="clipboard" />Paste</button>
              <button type="button" className="tool" title="Clear" onClick={clear}><Icon name="close" />Clear</button>
            </div>
            <button className="btn filled fetch" disabled={loading}>{loading ? "Fetching…" : "Fetch"}<Icon name="arrow" /></button>
          </form>

          <div className="options">
            <label className="check">
              <input type="checkbox" className="toggle" checked={prereleases} onChange={(e) => togglePrereleases(e.target.checked)} />
              Include pre-releases
            </label>
            <span className="hint">Press Enter to fetch</span>
          </div>

          <main aria-live="polite">
            {loading && <div className="loader" aria-label="Loading" />}
            {error && <div className="notice glass error">{error.message}</div>}
            {!loading && !result && !error && (
              <div className="empty glass">
                <img src={logo} alt="" />
                <strong>Grab the latest Windows build</strong>
                <span>Paste a repository link and press Enter.</span>
              </div>
            )}

            {!loading && release && result && (
              <section key={result.repo + release.tag}>
                <div className="release-head glass">
                  <div>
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
                    View release<Icon name="arrow" />
                  </button>
                </div>

                {release.assets.length === 0 && <div className="notice glass">This release has no downloadable files.</div>}
                {release.assets.length > 0 && top.length === 0 && (
                  <div className="notice glass">No Windows build matched your PC. All files are listed below.</div>
                )}
                {top.length > 0 && <div className="builds">{top.map((a, i) => <AssetCard key={a.url} asset={a} primary={i === 0} onOpen={open} />)}</div>}
                {rest.length > 0 && (
                  <details className="glass" open={top.length === 0}>
                    <summary>Other assets ({rest.length})</summary>
                    <ul>{rest.map((a) => <AssetRow key={a.url} asset={a} onOpen={open} />)}</ul>
                  </details>
                )}
              </section>
            )}
          </main>
          </div>
        </div>
      </div>

      <SettingsDialog
        open={settingsOpen} onClose={() => setSettingsOpen(false)} theme={theme} setTheme={setTheme} updater={updater}
        snow={snow} setSnow={setSnow}
      />
    </div>
  );
}
