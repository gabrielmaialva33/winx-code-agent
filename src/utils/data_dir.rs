//! One override for every directory Winx persists user data in.
//!
//! The defaults differ for historical reasons (bash state is shared with wcgw,
//! only some stores honor `XDG_DATA_HOME`) and stay as they are, so existing
//! sessions keep resolving. Setting [`DATA_DIR_ENV`] moves all of them together,
//! which is what keeps `cargo test` and development servers out of real data.

use std::path::PathBuf;

/// Absolute directory replacing every default persistence root.
pub const DATA_DIR_ENV: &str = "WINX_DATA_DIR";

/// Store `name` under the override, or `None` to use that store's default.
pub(crate) fn overridden(name: &str) -> Option<PathBuf> {
    resolve(std::env::var_os(DATA_DIR_ENV).map(PathBuf::from), name)
}

/// Durable execution history, or `None` when no home directory is known.
/// Unit tests use a private temporary catalog, so only Linux helper release
/// still reads this path there.
#[cfg(any(not(test), target_os = "linux"))]
pub(crate) fn executions() -> Option<PathBuf> {
    overridden("executions")
        .or_else(|| home::home_dir().map(|home| home.join(".local/share/winx/executions")))
}

/// A relative override would follow each process's working directory and split
/// the adapter's data from the daemon's, so only absolute paths are accepted.
fn resolve(root: Option<PathBuf>, name: &str) -> Option<PathBuf> {
    root.filter(|root| root.is_absolute()).map(|root| root.join(name))
}

#[cfg(test)]
mod tests {
    use super::resolve;
    use std::path::PathBuf;

    #[test]
    fn only_an_absolute_override_replaces_the_default() {
        let root = std::env::temp_dir().join("winx-data");
        assert_eq!(resolve(Some(root.clone()), "memory"), Some(root.join("memory")));
        assert_eq!(resolve(Some(PathBuf::from("relative/data")), "memory"), None);
        assert_eq!(resolve(Some(PathBuf::new()), "memory"), None);
        assert_eq!(resolve(None, "memory"), None);
    }
}
