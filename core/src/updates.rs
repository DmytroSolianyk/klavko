//! "Check for Updates": which GitHub release is the newest and whether it is
//! newer than the running version. The shells fetch the release list (only
//! when the user asks) and pass the tags here.

/// The public GitHub API listing Klavko's releases, newest first. Pre-releases
/// are included: every 0.x release is one, so `/releases/latest` would miss them.
pub const RELEASES_API: &str =
    "https://api.github.com/repos/DmytroSolianyk/klavko/releases?per_page=20";

/// Where to send the user when no release page is known.
pub const RELEASES_PAGE: &str = "https://github.com/DmytroSolianyk/klavko/releases";

/// The `User-Agent` sent with the request (GitHub requires one): the app name
/// and version, nothing about the user.
pub fn user_agent(version: &str) -> String {
    format!("Klavko/{version}")
}

/// `vX.Y.Z` or `X.Y.Z`, optionally with `-pre`; build metadata is ignored.
fn parse(version: &str) -> Option<(u64, u64, u64, Option<&str>)> {
    let v = version.trim().trim_start_matches('v');
    let v = v.split('+').next()?;
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    let (major, minor, patch) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch, pre))
}

/// Whether `candidate` is a later version than `current`. `1.0.0-rc.1` comes
/// before `1.0.0`; anything that does not parse is never newer.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (Some(a), Some(b)) = (parse(candidate), parse(current)) else {
        return false;
    };
    let rank = |pre: Option<&str>| (pre.is_none(), pre.map(str::to_string));
    ((a.0, a.1, a.2), rank(a.3)) > ((b.0, b.1, b.2), rank(b.3))
}

/// A published release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// The version without the leading `v`.
    pub version: String,
    /// Its page on GitHub.
    pub url: String,
}

/// The newest of `(tag, page url, is_draft)` releases, skipping drafts and
/// tags that are not versions.
pub fn newest<'a>(releases: impl IntoIterator<Item = (&'a str, &'a str, bool)>) -> Option<Release> {
    releases
        .into_iter()
        .filter(|(tag, _, draft)| !draft && parse(tag).is_some())
        .fold(None::<(&str, &str)>, |best, (tag, url, _)| match best {
            Some((b, _)) if !is_newer(tag, b) => best,
            _ => Some((tag, url)),
        })
        .map(|(tag, url)| Release {
            version: tag.trim().trim_start_matches('v').to_string(),
            url: url.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("v0.2.2", "0.2.1"));
        assert!(is_newer("0.3.0", "0.2.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(is_newer("0.10.0", "0.9.0"), "numbers, not text");
        assert!(!is_newer("v0.2.1", "0.2.1"));
        assert!(!is_newer("0.2.0", "0.2.1"));
        assert!(is_newer("1.0.0", "1.0.0-rc.1"));
        assert!(!is_newer("1.0.0-rc.1", "1.0.0"));
        assert!(is_newer("1.0.0-rc.2", "1.0.0-rc.1"));
        assert!(!is_newer("1.0.0+build5", "1.0.0"), "metadata ignored");
        assert!(!is_newer("nightly", "0.1.0"));
        assert!(!is_newer("1.2", "0.1.0"));
        assert!(!is_newer("1.2.3.4", "0.1.0"));
        assert!(!is_newer("0.3.0", "garbage"));
    }

    #[test]
    fn picks_the_newest_release() {
        let list = [
            ("v0.2.1", "https://x/0.2.1", false),
            ("v0.3.0", "https://x/0.3.0", true), // draft
            ("v0.2.10", "https://x/0.2.10", false),
            ("latest-docs", "https://x/docs", false),
            ("v0.1.0", "https://x/0.1.0", false),
        ];
        assert_eq!(
            newest(list),
            Some(Release {
                version: "0.2.10".into(),
                url: "https://x/0.2.10".into()
            })
        );
        assert_eq!(newest([]), None);
        assert_eq!(newest([("v1.0.0", "u", true)]), None);
    }

    #[test]
    fn request_details() {
        assert_eq!(user_agent("0.2.1"), "Klavko/0.2.1");
        assert!(RELEASES_API.starts_with("https://api.github.com/"));
    }
}
