// node website/js/pick.test.mjs
import assert from 'node:assert/strict';
import { pickAsset, detectPlatform } from './pick.js';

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
const release = ['fander-v0.2.0-windows-x64.exe', 'fander-v0.2.0-linux-x86_64.tar.gz', 'fander-v0.2.0-macos-universal.tar.gz', 'fander-v0.2.0-android-arm64.apk'].map((name) => ({ name }));
assert.deepEqual(['windows', 'linux', 'macos', 'android'].map((p) => pickAsset(release, p).name), release.map((a) => a.name));
console.log('pick: ok');
