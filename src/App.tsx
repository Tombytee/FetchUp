import { FormEvent, useEffect, useLayoutEffect, useRef, useState } from "react";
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
import FetchIce from "./FetchIce";
import DownloadsView from "./DownloadsView";
import AboutView from "./AboutView";
import { useDownloads } from "./useDownloads";
import { useSnow } from "./useSnow";
import { repoLink } from "./repoLink";

type View = "fetch" | "downloads" | "about";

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
  const downloads = useDownloads();
  const [view, setView] = useState<View>("fetch");
  const [aboutSeen, setAboutSeen] = useState(false); // keeps a half-written report while you browse
  const scroller = useRef<HTMLDivElement>(null);
  const scrolled = useRef<Partial<Record<View, number>>>({});
  const [cracks, setCracks] = useState(0);
  const [pasted, setPasted] = useState(""); // the link filled in from the clipboard at launch
  const active = downloads.items.filter((d) => d.state === "downloading").length;
  const go = (next: View) => {
    scrolled.current[view] = scroller.current?.scrollTop ?? 0;
    if (next === "about") setAboutSeen(true);
    setView(next);
  };
  const showDownloads = () => go("downloads");
  // Each view keeps its own scroll position.
  useLayoutEffect(() => { scroller.current!.scrollTop = scrolled.current[view] ?? 0; }, [view]);

  useEffect(() => { api.appInfo().then(setInfo); }, []);

  useEffect(() => {
    api.ready().catch(() => {}); // the page has drawn: show the window
    api.getSettings()
      .then((s) => (s.auto_paste ? api.readClipboard() : ""))
      .then((text) => {
        const link = repoLink(text);
        if (!link || field.current?.value) return; // never overwrite what's being typed
        setInput(link);
        setPasted(link);
      })
      .catch(() => {}); // an empty or non-text clipboard is normal
  }, []);
  // Selected, so typing something else simply replaces it.
  useEffect(() => { if (pasted) field.current?.select(); }, [pasted]);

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
    setCracks((n) => n + 1);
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
      <TitleBar />
      <div className="body">
        <aside className="panel sidebar">
          <div className="brand">
            <img src={logo} alt="" />
            <div><strong>FetchUp</strong><small>Release fetcher</small></div>
          </div>

          <div className="pc">
            <small>This PC</small>
            <strong>{os ? os.replace(/ \(.*/, "") : "Detecting…"}</strong>
            {info && <span className="mono">{os?.match(/\((.*)\)/)?.[1]}<span className="dot">{info[1].arch}</span></span>}
          </div>

          <nav className="tabs" aria-label="Views">
            <button aria-current={view === "fetch" ? "page" : undefined} onClick={() => go("fetch")}>
              <Icon name="repo" />Fetch
            </button>
            <button aria-current={view === "downloads" ? "page" : undefined} onClick={showDownloads}>
              <Icon name="download" />Downloads
              {active > 0 && <span className="count">{active}</span>}
            </button>
            <button aria-current={view === "about" ? "page" : undefined} onClick={() => go("about")}>
              <Icon name="user" />About
            </button>
          </nav>

          <nav className="recent" aria-label="Recent repositories">
            <div className="recent-head">
              <small>Recent</small>
              {history.items.length > 0 && <button className="link" onClick={history.clear}>Clear history</button>}
            </div>
            {history.items.length === 0 && <p>Repos you fetch show up here.</p>}
            {history.items.map((repo) => (
              <span className={`repo ${result?.repo === repo ? "active" : ""}`} key={repo}>
                <button title={repo} onClick={() => { go("fetch"); setInput(repo); search(repo, prereleases); }}>
                  <Icon name="repo" /><span>{repo}</span>
                </button>
                <button className="remove" aria-label={`Remove ${repo}`} onClick={() => history.remove(repo)}>×</button>
              </span>
            ))}
          </nav>

          {info && <UpdateBar version={info[0]} updater={updater} />}
          <button className="btn ghost settings" onClick={() => setSettingsOpen(true)}><Icon name="gear" />Settings</button>
        </aside>

        <div className="main">
        <button
          className="winter" aria-pressed={snow} aria-label="Winter effects"
          title={snow ? "Turn off snow and ice" : "Turn on snow and ice"}
          onClick={() => { setCracks(0); setSnow(!snow); }}
        >
          <Icon name="snow" />
        </button>
        <div className="scroll" ref={scroller}>
          {view === "downloads" && <DownloadsView downloads={downloads} onOpenLink={open} linkError={error?.message ?? null} />}
          {aboutSeen && info && (
            <AboutView
              hidden={view !== "about"}
              environment={[`FetchUp ${info[0]}`, os ?? info[1].os, `CPU ${info[1].arch}`]}
            />
          )}
          <div className="page" hidden={view !== "fetch"}>
            <div className="hero">
              <h1>Fetch a release</h1>
              <p>Public GitHub repositories, matched to this PC.</p>
            </div>
          <form onSubmit={submit} className="search panel">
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
            <button className={`btn filled fetch${snow ? " iced" : ""}`} disabled={loading}>
              {snow && <FetchIce strike={cracks} />}
              {loading ? "Fetching…" : "Fetch"}<Icon name="arrow" />
            </button>
          </form>

          <div className="options">
            <label className="check">
              <input type="checkbox" className="toggle" checked={prereleases} onChange={(e) => togglePrereleases(e.target.checked)} />
              Include pre-releases
            </label>
            <span className="hint">{pasted && input === pasted ? "Copied link pasted · " : ""}Press Enter to fetch</span>
          </div>

          <main aria-live="polite">
            {loading && <div className="loader" aria-label="Loading" />}
            {error && <div className="notice panel error">{error.message}</div>}
            {downloads.error && <div className="notice panel error">{downloads.error}</div>}
            {!loading && !result && !error && (
              <div className="empty panel">
                <img src={logo} alt="" />
                <strong>Grab the latest Windows build</strong>
                <span>Paste a repository link and press Enter.</span>
              </div>
            )}

            {!loading && release && result && (
              <section key={result.repo + release.tag}>
                <div className="release-head panel">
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

                {release.assets.length === 0 && <div className="notice panel">This release has no downloadable files.</div>}
                {release.assets.length > 0 && top.length === 0 && (
                  <div className="notice panel">No Windows build matched your PC. All files are listed below.</div>
                )}
                {top.length > 0 && <div className="builds">{top.map((a, i) => <AssetCard key={a.url} asset={a} primary={i === 0} download={downloads.find(a.url)} onDownload={downloads.start} onShowDownloads={showDownloads} onOpen={open} />)}</div>}
                {rest.length > 0 && (
                  <details className="panel" open={top.length === 0}>
                    <summary>Other assets ({rest.length})</summary>
                    <ul>{rest.map((a) => <AssetRow key={a.url} asset={a} download={downloads.find(a.url)} onDownload={downloads.start} onShowDownloads={showDownloads} onOpen={open} />)}</ul>
                  </details>
                )}
              </section>
            )}
          </main>
          </div>
        </div>
        </div>
      </div>

      <SettingsDialog
        open={settingsOpen} onClose={() => setSettingsOpen(false)} theme={theme} setTheme={setTheme} updater={updater}
      />
    </div>
  );
}
