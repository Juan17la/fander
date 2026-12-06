// Which release file belongs to which platform, by file name.
const RULES = {
  android: /\.apk$/i,
  windows: /windows|win64|\.exe$|\.msi$/i,
  macos: /mac|darwin|\.dmg$/i,
  linux: /linux|\.appimage$|\.deb$|\.rpm$/i,
};

export const PLATFORMS = Object.keys(RULES);

/** First asset of a GitHub release whose name fits the platform, or undefined. */
export function pickAsset(assets, platform) {
  return assets.find((a) => RULES[platform].test(a.name) && !(platform !== 'android' && /\.apk$/i.test(a.name)));
}

/** The visitor's platform from a user-agent string. Android before Linux: its UA contains both. */
export function detectPlatform(ua) {
  if (/android/i.test(ua)) return 'android';
  if (/windows/i.test(ua)) return 'windows';
  if (/iphone|ipad/i.test(ua)) return null;
  if (/mac/i.test(ua)) return 'macos';
  if (/linux|x11|cros/i.test(ua)) return 'linux';
  return null;
}
