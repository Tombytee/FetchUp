// Turns a report into a pre-filled GitHub issue. No token or server: the user submits it themselves.
import { REPO_URL } from "./developer";

export const KINDS = {
  bug: {
    label: "Bug report", tag: "[Bug]", heading: "What happened",
    title: "Short summary of the problem", details: "What did you do, what happened, and what did you expect?",
  },
  feature: {
    label: "Feature request", tag: "[Feature]", heading: "What I'd like",
    title: "Short name for the idea", details: "What should FetchUp do, and why would it help?",
  },
  general: {
    label: "Feedback", tag: "[Feedback]", heading: "Feedback",
    title: "What is it about?", details: "Tell us what works well and what could be better.",
  },
} as const;

export type Kind = keyof typeof KINDS;
export interface Draft { kind: Kind; title: string; details: string; steps: string }

export function buildReport({ kind, title, details, steps }: Draft, environment: string[]) {
  const { tag, heading } = KINDS[kind];
  const body = [`### ${heading}`, details.trim()];
  if (kind === "bug" && steps.trim()) body.push("", "### Steps to reproduce", steps.trim());
  if (environment.length) body.push("", "### Environment", ...environment.map((line) => `- ${line}`));
  return { title: `${tag} ${title.trim()}`, body: body.join("\n") };
}

/** Windows and browsers cut off very long addresses, so anything bigger goes by clipboard. */
export const MAX_URL = 2000;

export const issueUrl = (title: string, body: string) =>
  `${REPO_URL}/issues/new?title=${encodeURIComponent(title)}&body=${encodeURIComponent(body)}`;

export const PASTE_HERE = "Your report was too long for a link. It is on your clipboard: delete this line and paste it here (Ctrl+V).";
