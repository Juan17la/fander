// node website/js/pick.test.mjs
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { pickAsset, detectPlatform } from './pick.js';
import { fill } from '../release.mjs';

const assets = ['fander-0.2.0-android.apk', 'fander-0.2.0-linux-x86_64', 'fander-0.2.0-macos-arm64', 'fander-0.2.0-windows-x64.exe'].map((name) => ({ name }));
assert.equal(pickAsset(assets, 'android').name, 'fander-0.2.0-android.apk');
assert.equal(pickAsset(assets, 'linux').name, 'fander-0.2.0-linux-x86_64');
assert.equal(pickAsset(assets, 'macos').name, 'fander-0.2.0-macos-arm64');
assert.equal(pickAsset(assets, 'windows').name, 'fander-0.2.0-windows-x64.exe');
assert.equal(pickAsset([{ name: 'app-linux-release.apk' }], 'linux'), undefined);
assert.equal(pickAsset([], 'windows'), undefined);

assert.equal(detectPlatform('Mozilla/5.0 (Linux; Android 14; SM-S931B)'), 'android');
assert.equal(detectPlatform('Mozilla/5.0 (Windows NT 10.0; Win64; x64)'), 'windows');
assert.equal(detectPlatform('Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5)'), 'macos');
assert.equal(detectPlatform('Mozilla/5.0 (X11; Fedora; Linux x86_64)'), 'linux');
assert.equal(detectPlatform('Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)'), null);
// The names release.yml publishes.
const release = ['fander-v0.2.0-windows-x64.exe', 'fander-v0.2.0-linux-x86_64.AppImage', 'fander-v0.2.0-macos-universal.dmg', 'fander-v0.2.0-android-arm64.apk'].map((name) => ({ name }));
assert.deepEqual(['windows', 'linux', 'macos', 'android'].map((p) => pickAsset(release, p).name), release.map((a) => a.name));
console.log('pick: ok');

// release.mjs writes a release into the real page.
const page = readFileSync(new URL('../index.html', import.meta.url), 'utf8');
const files = release.map((a) => ({ ...a, size: 5 * 1048576, browser_download_url: `https://example.test/${a.name}` }));
const body = '### New\n- **Faster & better**: now "quick". More text.\n\n### Fixed\n- **Not new**: x';
const filled = fill(page, { tag_name: 'v9.8.7', published_at: '2030-01-02T23:00:00Z', assets: files, body });
for (const f of files) assert.ok(filled.includes(`href="${f.browser_download_url}"`), f.name);
assert.equal(filled.match(/<span data-version>9\.8\.7</g).length, page.match(/data-version/g).length);
assert.match(filled, /datetime="2030-01-02">January 2, 2030</);
assert.ok(filled.includes('<li><h3>Faster &amp; better</h3><p>Now &quot;quick&quot;.</p></li></ul>'));
assert.equal(fill(filled, { tag_name: 'v9.8.7', published_at: '2030-01-02T23:00:00Z', assets: files, body }), filled, 'running twice changes nothing');
// A release without one of the files must stop the deploy, not break a button.
assert.throws(() => fill(page, { tag_name: 'v1', published_at: '2030-01-02', assets: files.slice(1), body }), /no windows file/);
console.log('release: ok');
