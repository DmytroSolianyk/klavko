//! Updates on Windows, the logic part: reading GitHub's release list (for a
//! copy run from the zip) and wording the answers. The requests are in
//! `win::updates`: when the user asks, or once a day if they turned that on.
//! An installed copy is updated by Velopack; a copy from the zip can only be
//! pointed at the download page.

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

/// What Klavko can do with a newer version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Install {
    /// Installed with Setup.exe: download, install and restart.
    Itself,
    /// Run from the zip: open the download page.
    Page,
}

/// The message to show: its text, and whether to ask yes or no.
pub fn message(outcome: &Outcome, current: &str, install: Install) -> (String, bool) {
    match outcome {
        Outcome::UpToDate => (
            format!("You have the latest version, Klavko {current}."),
            false,
        ),
        Outcome::Available(r) => {
            let question = match install {
                Install::Itself => "Install it now? Klavko will restart.",
                Install::Page => "Open the download page?",
            };
            (
                format!(
                    "Klavko {} is available. You have {current}.\n\n{question}",
                    r.version
                ),
                true,
            )
        }
        Outcome::Failed(why) => (
            format!("Could not check for updates. {why}\n\nYou have Klavko {current}."),
            false,
        ),
    }
}

/// Whether a daily check is due: on, and a day since the last one (or none yet).
pub fn due(on: bool, since_last: Option<std::time::Duration>) -> bool {
    on && since_last.is_none_or(|d| d >= DAY)
}

pub const DAY: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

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
        let (text, ask) = message(&o, "0.2.1", Install::Page);
        assert!(ask);
        assert!(text.contains("0.2.2") && text.contains("0.2.1") && text.contains("download page"));
        let (text, _) = message(&o, "0.2.1", Install::Itself);
        assert!(text.contains("restart"));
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
        let (text, ask) = message(&failed, "0.2.1", Install::Itself);
        assert!(!ask);
        assert!(text.contains("0.2.1"));
        assert!(message(&Outcome::UpToDate, "0.2.1", Install::Page)
            .0
            .contains("latest"));
    }

    #[test]
    fn daily_checks() {
        use std::time::Duration;
        assert!(!due(false, None), "off");
        assert!(due(true, None), "never checked");
        assert!(!due(true, Some(Duration::from_secs(3600))));
        assert!(due(true, Some(DAY)));
    }
}
