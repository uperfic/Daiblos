//! Canonical project identity and repository locations.
//!
//! Keep GitHub owner/repository and release URLs here so updater, source clients, and
//! diagnostics all refer to the independent Daiblos repository rather than any fork parent.

/// Product and executable base name.
pub const NAME: &str = "daiblos";

/// GitHub repository owner for official releases and update checks.
pub const GITHUB_OWNER: &str = "uperfic";

/// GitHub repository name for official releases and update checks.
pub const GITHUB_REPO: &str = "daiblos";

/// Canonical repository URL.
pub const REPOSITORY_URL: &str = "https://github.com/uperfic/Daiblos";

/// Current compiled application version (`Cargo.toml`).
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// User-Agent sent to external wallpaper providers and GitHub APIs.
pub const USER_AGENT: &str = concat!(
    "daiblos/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/uperfic/Daiblos)"
);

/// Public releases page URL for the official repository.
#[must_use]
pub fn releases_url() -> String {
    format!("https://github.com/{GITHUB_OWNER}/{GITHUB_REPO}/releases")
}

/// GitHub Releases API path for the latest non-draft release.
#[must_use]
pub fn latest_release_api_path() -> String {
    format!("/repos/{GITHUB_OWNER}/{GITHUB_REPO}/releases/latest")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_metadata_points_at_independent_repository() {
        assert!(REPOSITORY_URL.ends_with("/Daiblos"));
        assert_eq!(
            releases_url(),
            format!("https://github.com/{GITHUB_OWNER}/{GITHUB_REPO}/releases")
        );
        assert_eq!(
            latest_release_api_path(),
            format!("/repos/{GITHUB_OWNER}/{GITHUB_REPO}/releases/latest")
        );
        assert!(USER_AGENT.starts_with("daiblos/"));
        assert!(USER_AGENT.contains(REPOSITORY_URL));
    }
}
