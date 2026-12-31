// Which clipboard text counts as "a copied repository link", worth pasting when the app opens.
// Only real GitHub links: a bare "a/b" could be anything.
const LINK = /^(?:(?:https?:\/\/)?(?:www\.)?github\.com\/|git@github\.com:)([\w-]+)\/[\w.-]+(?:[/?#]\S*)?$/i;

/** github.com/<these>/... are GitHub's own pages, not repositories. */
const NOT_OWNERS = new Set([
  "about", "apps", "collections", "events", "explore", "features", "login", "marketplace",
  "notifications", "orgs", "pricing", "search", "settings", "sponsors", "topics", "trending", "users",
]);

export function repoLink(text: string): string | null {
  const link = text.trim();
  const owner = link.length <= 500 ? LINK.exec(link)?.[1] : undefined;
  return owner && !NOT_OWNERS.has(owner.toLowerCase()) ? link : null;
}
