//! Update check: is the latest GitHub release newer than the running version?

use anyhow::{Context, Result};
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/Juan17la/fander/releases/latest";

/// `(version, release page)` of the newest release when it is newer than `current`, else `None`.
pub fn newer_release(current: &str) -> Result<Option<(String, String)>> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).build().into();
    let body = agent
        .get(LATEST)
        .header("User-Agent", "fander-update-check")
        .call()
        .context("checking for updates")?
        .body_mut()
        .read_to_string()?;
    let json: serde_json::Value = serde_json::from_str(&body)?;
    let tag = json["tag_name"].as_str().context("release has no tag")?;
    let url = json["html_url"].as_str().context("release has no page")?;
    let version = tag.trim_start_matches('v');
    Ok(is_newer(version, current).then(|| (version.to_string(), url.to_string())))
}

/// Compares dotted numeric versions; pre-release suffixes (`-beta`) are ignored.
fn is_newer(latest: &str, current: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> { v.split(['.', '-', '+']).map_while(|p| p.parse().ok()).collect() };
    parts(latest) > parts(current)
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn compares_numerically() {
        assert!(is_newer("0.10.0", "0.9.3"));
        assert!(is_newer("0.4.1", "0.4.0"));
        assert!(!is_newer("0.4.0", "0.4.0"));
        assert!(!is_newer("0.3.9", "0.4.0"));
    }
}
