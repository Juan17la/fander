import { PLATFORMS, pickAsset, detectPlatform } from './pick.js';

const REPO = 'Juan17la/fander';
const NAMES = { windows: 'Windows', linux: 'Linux', macos: 'macOS', android: 'Android' };

const platform = detectPlatform(navigator.userAgent);
const hero = document.getElementById('hero-download');
if (platform) {
  hero.querySelector('[data-label]').textContent = `Download for ${NAMES[platform]}`;
  document.querySelector(`[data-platform="${platform}"]`)?.classList.add('is-yours');
}

document.getElementById('year').textContent = new Date().getFullYear();

// Point every download button at the matching file of the latest release.
// Without a release (or if GitHub is unreachable) the buttons keep their link to the Releases page.
fetch(`https://api.github.com/repos/${REPO}/releases?per_page=1`)
  .then((r) => (r.ok ? r.json() : []))
  .then(([release]) => {
    const status = document.getElementById('release-status');
    if (!release) {
      status.textContent = 'The first release is on its way. Watch the GitHub repository to hear when it lands.';
      return;
    }
    status.textContent = `Latest version: ${release.tag_name}, released ${new Date(release.published_at).toLocaleDateString(undefined, { dateStyle: 'long' })}.`;
    for (const p of PLATFORMS) {
      const asset = pickAsset(release.assets, p);
      const link = document.querySelector(`[data-platform="${p}"] a`);
      if (!asset || !link) continue;
      link.href = asset.browser_download_url;
      link.querySelector('[data-size]').textContent = `${(asset.size / 1048576).toFixed(0)} MB`;
      if (p === platform) hero.href = asset.browser_download_url;
    }
  })
  .catch(() => {});
