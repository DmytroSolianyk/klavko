//! "Check for Updates" on Windows, the logic part: reading GitHub's release
//! list and wording the answer. The request itself is in `win::updates` and
//! runs only when the user clicks the menu item or the button.

use klavko_core::updates::{self, Release};
use serde::Deserialize;

/// The running version.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// `https://host/path` → (`host`, `/path`).
pub fn host_and_path(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let slash = rest.find('/').unwrap_or(rest.len());
    let (host, path) = rest.split_at(slash);
    (!host.is_empty()).then_some((host, if path.is_empty() { "/" } else { path }))
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
}

/// What the check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The running version is the newest one.
    UpToDate,
    Available(Release),
    /// No answer, or one that could not be read.
    Failed(String),
}

/// Reads the GitHub API response (a JSON array of releases).
pub fn outcome(json: &str, current: &str) -> Outcome {
    let list: Vec<ApiRelease> = match serde_json::from_str(json) {
        Ok(list) => list,
        Err(_) => return Outcome::Failed("GitHub sent an answer Klavko could not read.".into()),
    };
    let newest = updates::newest(
        list.iter()
            .map(|r| (r.tag_name.as_str(), r.html_url.as_str(), r.draft)),
    );
    match newest {
        Some(r) if updates::is_newer(&r.version, current) => Outcome::Available(r),
        _ => Outcome::UpToDate,
    }
}

/// The message to show: its text, and whether to offer opening the page.
pub fn message(outcome: &Outcome, current: &str) -> (String, bool) {
    match outcome {
        Outcome::UpToDate => (
            format!("You have the latest version, Klavko {current}."),
            false,
        ),
        Outcome::Available(r) => (
            format!(
                "Klavko {} is available. You have {current}.\n\n\
                 Open the download page?",
                r.version
            ),
            true,
        ),
        Outcome::Failed(why) => (
            format!("Could not check for updates. {why}\n\nYou have Klavko {current}."),
            false,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"[
        {"tag_name": "v0.3.0", "html_url": "https://github.com/x/releases/tag/v0.3.0", "draft": true},
        {"tag_name": "v0.2.2", "html_url": "https://github.com/x/releases/tag/v0.2.2", "draft": false,
         "prerelease": true, "assets": []},
        {"tag_name": "v0.2.1", "html_url": "https://github.com/x/releases/tag/v0.2.1"}
    ]"#;

    #[test]
    fn splits_the_api_url() {
        assert_eq!(
            host_and_path(updates::RELEASES_API),
            Some((
                "api.github.com",
                "/repos/DmytroSolianyk/klavko/releases?per_page=20"
            ))
        );
        assert_eq!(
            host_and_path("https://example.com"),
            Some(("example.com", "/"))
        );
        assert_eq!(host_and_path("http://example.com/x"), None, "HTTPS only");
        assert_eq!(host_and_path("https:///x"), None);
    }

    #[test]
    fn finds_a_newer_release() {
        let o = outcome(JSON, "0.2.1");
        assert_eq!(
            o,
            Outcome::Available(Release {
                version: "0.2.2".into(),
                url: "https://github.com/x/releases/tag/v0.2.2".into()
            }),
            "drafts are skipped"
        );
        let (text, offer) = message(&o, "0.2.1");
        assert!(offer);
        assert!(text.contains("0.2.2") && text.contains("0.2.1"));
    }

    #[test]
    fn up_to_date_and_failures() {
        assert_eq!(outcome(JSON, "0.2.2"), Outcome::UpToDate);
        assert_eq!(
            outcome(JSON, "0.4.0"),
            Outcome::UpToDate,
            "newer than GitHub"
        );
        assert_eq!(outcome("[]", "0.2.1"), Outcome::UpToDate);
        let failed = outcome("{\"message\": \"rate limited\"}", "0.2.1");
        assert!(matches!(failed, Outcome::Failed(_)));
        let (text, offer) = message(&failed, "0.2.1");
        assert!(!offer);
        assert!(text.contains("0.2.1"));
        assert!(message(&Outcome::UpToDate, "0.2.1").0.contains("latest"));
    }
}
