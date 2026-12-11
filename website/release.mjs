// Writes the latest GitHub release into index.html: direct download links, sizes, version, date
// and what is new. Run by .github/workflows/pages.yml after every release, or by hand:
//   node website/release.mjs
// The page itself never calls GitHub, so its buttons work without JavaScript and have no rate limit.
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { PLATFORMS, pickAsset } from './js/pick.js';

const API = 'https://api.github.com/repos/Juan17la/fander/releases/latest';
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');

// First sentence only, starting with a capital: the full notes are on GitHub.
const first = (s) => {
  const line = s.replace(/\*\*/g, '').split(/(?<=[.!?])\s/)[0];
  return line.charAt(0).toUpperCase() + line.slice(1);
};

/** The "- **Title**: text" lines under "### New" in the release notes. */
export function news(body) {
  const section = body.replace(/\r/g, '').split(/^### /m).find((s) => s.startsWith('New\n')) ?? '';
  return [...section.matchAll(/^- \*\*(.+?)\*\*[:,]?\s*(.*)$/gm)].map(([, title, text]) => ({ title, text: first(text) }));
}

/** index.html with every data-* slot filled from `release`. Throws rather than publish a dead button. */
export function fill(html, release) {
  const slot = (attr, set) => {
    const before = html;
    let hits = 0;
    html = html.replace(new RegExp(`(<(\\w+)\\b[^>]*\\b${attr}(?=[\\s>])[^>]*>)([\\s\\S]*?)(</\\2>)`, 'g'), (...m) => (hits++, set(...m)));
    if (!hits) throw new Error(`index.html has no ${attr}`);
    return before;
  };
  const text = (value) => (_, open, tag, old, close) => open + value + close;

  for (const p of PLATFORMS) {
    const asset = pickAsset(release.assets, p);
    if (!asset) throw new Error(`release ${release.tag_name} has no ${p} file`);
    slot(`data-download="${p}"`, (_, open, tag, inner, close) => open.replace(/href="[^"]*"/, `href="${esc(asset.browser_download_url)}"`) + inner + close);
    slot(`data-size="${p}"`, text(`${Math.round(asset.size / 1048576)} MB`));
  }
  slot('data-version', text(esc(release.tag_name.replace(/^v/, ''))));
  const day = release.published_at.slice(0, 10);
  slot('data-released', (_, open, tag, old, close) =>
    open.replace(/datetime="[^"]*"/, `datetime="${day}"`) + new Date(day).toLocaleDateString('en-US', { dateStyle: 'long', timeZone: 'UTC' }) + close);
  const items = news(release.body ?? '');
  // A release with only fixes keeps the last list of new things.
  if (items.length) slot('data-news', text(items.map((n) => `<li><h3>${esc(n.title)}</h3><p>${esc(n.text)}</p></li>`).join('\n')));
  return html;
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const token = process.env.GH_TOKEN;
  const r = await fetch(API, { headers: token ? { authorization: `Bearer ${token}` } : {} });
  if (!r.ok) throw new Error(`GitHub answered ${r.status}`);
  const release = await r.json();
  const page = new URL('index.html', import.meta.url);
  writeFileSync(page, fill(readFileSync(page, 'utf8'), release));
  console.log(`index.html now points at ${release.tag_name}`);
}
