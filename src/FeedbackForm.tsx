import { FormEvent, forwardRef, useState } from "react";
import { api, type ApiError } from "./api";
import { REPO_URL } from "./developer";
import { buildReport, issueUrl, KINDS, MAX_URL, PASTE_HERE, type Draft, type Kind } from "./feedback";
import Icon from "./Icon";

const EMPTY: Draft = { kind: "bug", title: "", details: "", steps: "" };
type Note = { text: string; bad?: boolean };

const FeedbackForm = forwardRef<HTMLInputElement, { environment: string[] }>(({ environment }, titleField) => {
  const [draft, setDraft] = useState(EMPTY);
  const [attach, setAttach] = useState(true);
  const [note, setNote] = useState<Note | null>(null);
  const kind = KINDS[draft.kind];

  const edit = (change: Partial<Draft>) => {
    setDraft((d) => ({ ...d, ...change }));
    setNote(null);
  };

  const prepare = () => {
    if (!draft.title.trim() || !draft.details.trim()) {
      setNote({ text: "Add a title and a description first.", bad: true });
      return null;
    }
    return buildReport(draft, attach ? environment : []);
  };

  const fail = (e: ApiError) => setNote({ text: e.message, bad: true });

  const send = async (e: FormEvent) => {
    e.preventDefault();
    const report = prepare();
    if (!report) return;
    try {
      let url = issueUrl(report.title, report.body);
      const long = url.length > MAX_URL;
      if (long) {
        await api.copyText(report.body);
        url = issueUrl(report.title, PASTE_HERE);
      }
      await api.openLink(url);
      setNote({
        text: long
          ? "Your report is long, so it was copied. Paste it into the issue that just opened, then submit it."
          : "Opened in your browser. Submit the issue on GitHub to send it.",
      });
    } catch (error) {
      fail(error as ApiError);
    }
  };

  const copy = () => {
    const report = prepare();
    if (report) api.copyText(`${report.title}\n\n${report.body}`).then(() => setNote({ text: "Report copied." }), fail);
  };

  return (
    <form className="panel card feedback" onSubmit={send} noValidate>
      <div className="segmented kinds" role="radiogroup" aria-label="Report type">
        {(Object.keys(KINDS) as Kind[]).map((k) => (
          <button type="button" key={k} role="radio" aria-checked={draft.kind === k} onClick={() => edit({ kind: k })}>
            {KINDS[k].label}
          </button>
        ))}
      </div>

      <label className="entry">
        <span>Title</span>
        <input ref={titleField} value={draft.title} maxLength={120} placeholder={kind.title}
          onChange={(e) => edit({ title: e.target.value })} />
      </label>
      <label className="entry">
        <span>Description</span>
        <textarea rows={4} value={draft.details} maxLength={4000} placeholder={kind.details}
          onChange={(e) => edit({ details: e.target.value })} />
      </label>
      {draft.kind === "bug" && (
        <label className="entry">
          <span>Steps to reproduce <small>optional</small></span>
          <textarea rows={3} value={draft.steps} maxLength={2000} placeholder={"1. Open…\n2. Click…"}
            onChange={(e) => edit({ steps: e.target.value })} />
        </label>
      )}

      <label className="check">
        <input type="checkbox" className="toggle" checked={attach} onChange={(e) => { setAttach(e.target.checked); setNote(null); }} />
        Include app and Windows details
      </label>
      {attach && <p className="mono env">{environment.join(" · ")}</p>}

      <div className="card-actions">
        <button className="btn filled">Open on GitHub<Icon name="arrow" /></button>
        <button type="button" className="btn ghost" onClick={copy}><Icon name="clipboard" />Copy report</button>
        <button type="button" className="link" onClick={() => api.openLink(`${REPO_URL}/issues`).catch(fail)}>View existing issues</button>
      </div>
      <p className={note?.bad ? "bad-text" : "muted"} role="status">{note?.text}</p>
      <small>Issues are public and need a GitHub account. Don't include passwords or personal details.</small>
    </form>
  );
});

export default FeedbackForm;
