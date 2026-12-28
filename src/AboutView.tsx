import { useRef, useState } from "react";
import { api, type ApiError } from "./api";
import { DEVELOPER, REPO_URL, SOCIALS } from "./developer";
import FeedbackForm from "./FeedbackForm";
import { CopyButton } from "./AssetRow";
import Icon from "./Icon";

/** Drawn as SVG because Windows shows flag emoji as two letters. */
function IndiaFlag() {
  return (
    <svg className="flag" viewBox="0 0 30 20" role="img" aria-label="India">
      <path fill="#ff9933" d="M0 0h30v7H0z" />
      <path fill="#fff" d="M0 6.67h30v6.67H0z" />
      <path fill="#138808" d="M0 13.33h30V20H0z" />
      <g stroke="#000080" fill="none">
        <circle cx="15" cy="10" r="2.6" strokeWidth=".55" />
        {Array.from({ length: 12 }, (_, i) => (
          <path key={i} strokeWidth=".25" d="M12.4 10h5.2" transform={`rotate(${i * 15} 15 10)`} />
        ))}
      </g>
    </svg>
  );
}

export default function AboutView({ hidden, environment }: { hidden: boolean; environment: string[] }) {
  const [noPhoto, setNoPhoto] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const titleField = useRef<HTMLInputElement>(null);
  const feedback = useRef<HTMLElement>(null);

  const open = (url: string) => {
    setError(null);
    api.openLink(url).catch((e: ApiError) => setError(e.message));
  };

  const report = () => {
    feedback.current?.scrollIntoView({ block: "start" });
    titleField.current?.focus({ preventScroll: true });
  };

  return (
    <div className="page" hidden={hidden}>
      <div className="page-head">
        <div className="hero">
          <h1>About</h1>
          <p>Who builds FetchUp, and how to reach them.</p>
        </div>
        <button className="btn ghost" onClick={report}><Icon name="alert" />Report a bug</button>
      </div>
      {error && <div className="notice panel error" role="alert">{error}</div>}

      <section aria-label="About the developer">
        <h2 className="section-title">About the developer</h2>
        <div className="panel card">
          <div className="developer">
            {noPhoto
              ? <span className="avatar" aria-hidden="true">SK</span>
              : <img className="avatar" src={DEVELOPER.avatar} alt={DEVELOPER.name} referrerPolicy="no-referrer" onError={() => setNoPhoto(true)} />}
            <div>
              <strong>{DEVELOPER.name} ({DEVELOPER.handle}) <IndiaFlag /></strong>
              <p className="muted">{DEVELOPER.role}</p>
            </div>
          </div>
          <div className="socials">
            {SOCIALS.map((s) => (
              <button key={s.label} className="btn ghost social" title={s.url} onClick={() => open(s.url)}>
                <Icon name={s.icon} />
                <span><strong>{s.label}</strong><small>{s.handle}</small></span>
              </button>
            ))}
          </div>
        </div>
      </section>

      <section aria-label="Source code">
        <h2 className="section-title">Source code</h2>
        <div className="panel card">
          <p className="muted">FetchUp's source code is public on GitHub.</p>
          <p className="mono repo-url">{REPO_URL}</p>
          <div className="card-actions">
            <button className="btn soft" onClick={() => open(REPO_URL)}><Icon name="repo" />View repository</button>
            <button className="btn ghost" onClick={() => open(`${REPO_URL}/releases`)}>Releases</button>
            <CopyButton className="btn ghost" text={REPO_URL} label="Copy link" icon="link" />
          </div>
        </div>
      </section>

      <section aria-label="Bug report and feedback" ref={feedback}>
        <h2 className="section-title">Bug report &amp; feedback</h2>
        <FeedbackForm ref={titleField} environment={environment} />
      </section>
    </div>
  );
}
