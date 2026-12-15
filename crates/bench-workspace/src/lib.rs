//! Read-only view of a Bench workspace.
//!
//! Behaviour follows Bench v5.31.1 (`bench/utils/__init__.py`) and Frappe
//! 16.66.0 (`frappe/utils/bench_helper.py`) at the commits in `baseline.json`.

use serde_json::{Map, Value};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

mod site;
pub use site::{select_sites, SiteSelection, SiteSource};

/// A directory is a workspace when all of these exist (`paths_in_bench`).
pub const PATHS_IN_BENCH: [&str; 5] = ["apps", "sites", "config", "logs", "config/pids"];

#[derive(Debug)]
pub enum Error {
    NotInWorkspace { start: PathBuf },
    Io { path: PathBuf, source: io::Error },
    Config { path: PathBuf, message: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotInWorkspace { start } => write!(
                f,
                "{} is not inside a bench workspace (need {} in it or a parent directory)",
                start.display(),
                PATHS_IN_BENCH.join(", ")
            ),
            Error::Io { path, source } => write!(f, "{}: {}", path.display(), source),
            Error::Config { path, message } => write!(f, "{}: {}", path.display(), message),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

pub fn is_bench_directory(dir: &Path) -> bool {
    PATHS_IN_BENCH.iter().all(|p| dir.join(p).exists())
}

/// Walk up from `start` until a workspace is found. Like the reference, the
/// search does not continue above `home` or the filesystem root.
pub fn find_parent_bench(start: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let mut dir = start;
    loop {
        if is_bench_directory(dir) {
            return Some(dir.to_path_buf());
        }
        if Some(dir) == home {
            return None;
        }
        dir = dir.parent()?;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    root: PathBuf,
}

impl Workspace {
    /// Resolve the workspace that contains `start` (CLI-01).
    pub fn discover(start: &Path) -> Result<Self, Error> {
        let start = fs::canonicalize(start).map_err(|source| Error::Io {
            path: start.to_path_buf(),
            source,
        })?;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        match find_parent_bench(&start, home.as_deref()) {
            Some(root) => Ok(Self { root }),
            None => Err(Error::NotInWorkspace { start }),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn sites_dir(&self) -> PathBuf {
        self.root.join("sites")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    /// Absolute path of the workspace interpreter (SRS p.5, "Bridge boundary").
    ///
    /// The reference also globs `env/**/bin/python` for patched virtualenvs;
    /// that fallback is not implemented.
    pub fn python(&self) -> PathBuf {
        self.root.join("env").join("bin").join("python")
    }

    /// Apps available to the workspace, in `sites/apps.txt` order.
    pub fn apps(&self) -> Result<Vec<String>, Error> {
        let path = self.sites_dir().join("apps.txt");
        let text = match read_optional(&path)? {
            Some(text) => text,
            None => return Ok(Vec::new()),
        };
        Ok(text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect())
    }

    /// Site names: directories under `sites/` that hold a `site_config.json`.
    pub fn sites(&self) -> Result<Vec<String>, Error> {
        let dir = self.sites_dir();
        let entries = fs::read_dir(&dir).map_err(|source| Error::Io {
            path: dir.clone(),
            source,
        })?;
        let mut sites = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|source| Error::Io {
                path: dir.clone(),
                source,
            })?;
            if entry.path().join("site_config.json").is_file() {
                sites.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        sites.sort();
        Ok(sites)
    }

    /// `sites/common_site_config.json`; a missing file reads as empty.
    /// Key order and unknown keys are preserved (ENV-06).
    pub fn common_config(&self) -> Result<Map<String, Value>, Error> {
        let path = self.sites_dir().join("common_site_config.json");
        let text = match read_optional(&path)? {
            Some(text) => text,
            None => return Ok(Map::new()),
        };
        match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(map)) => Ok(map),
            Ok(_) => Err(Error::Config {
                path,
                message: "expected a JSON object".to_owned(),
            }),
            Err(err) => Err(Error::Config {
                path,
                message: err.to_string(),
            }),
        }
    }

    pub fn default_site(&self) -> Result<Option<String>, Error> {
        Ok(self
            .common_config()?
            .get("default_site")
            .and_then(Value::as_str)
            .filter(|site| !site.is_empty())
            .map(str::to_owned))
    }

    /// Content of the unsupported `sites/currentsite.txt`, if any.
    pub fn legacy_currentsite(&self) -> Option<String> {
        let text = fs::read_to_string(self.sites_dir().join("currentsite.txt")).ok()?;
        let site = text.trim();
        if site.is_empty() {
            None
        } else {
            Some(site.to_owned())
        }
    }
}

fn read_optional(path: &Path) -> Result<Option<String>, Error> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Throwaway workspaces for tests in this and dependent crates.
#[doc(hidden)]
pub mod testing {
    use super::PATHS_IN_BENCH;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A temporary workspace, removed on drop.
    pub struct TempBench {
        pub root: PathBuf,
    }

    impl TempBench {
        pub fn new() -> Self {
            let unique = format!(
                "rbench-test-{}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::SeqCst)
            );
            let base = std::env::temp_dir().join(unique);
            for path in PATHS_IN_BENCH {
                fs::create_dir_all(base.join(path)).unwrap();
            }
            // Resolve symlinks (macOS /tmp) so paths compare equal after discovery.
            let root = fs::canonicalize(&base).unwrap();
            Self { root }
        }

        pub fn write(&self, relative: &str, content: &str) -> &Self {
            let path = self.root.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
            self
        }

        pub fn add_site(&self, name: &str) -> &Self {
            self.write(&format!("sites/{name}/site_config.json"), "{}")
        }

        pub fn path(&self, relative: &str) -> PathBuf {
            self.root.join(relative)
        }
    }

    impl Default for TempBench {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Drop for TempBench {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    pub fn mkdir(path: &Path) {
        fs::create_dir_all(path).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{mkdir, TempBench};
    use super::*;

    #[test]
    fn discovers_from_root_sites_and_nested_directories() {
        let bench = TempBench::new();
        bench.add_site("one.localhost");
        mkdir(&bench.path("apps/frappe/frappe"));
        for start in ["", "sites", "sites/one.localhost", "apps/frappe/frappe"] {
            let ws = Workspace::discover(&bench.path(start)).unwrap();
            assert_eq!(ws.root(), bench.root.as_path(), "from {start:?}");
        }
    }

    #[test]
    fn unrelated_directory_is_an_actionable_error() {
        let bench = TempBench::new();
        std::fs::remove_dir_all(bench.path("config")).unwrap();
        let err = Workspace::discover(&bench.root).unwrap_err();
        assert!(matches!(err, Error::NotInWorkspace { .. }));
        assert!(err.to_string().contains("config/pids"));
    }

    #[test]
    fn search_stops_at_home() {
        let bench = TempBench::new();
        let home = bench.path("sites/home");
        mkdir(&home.join("project"));
        assert_eq!(
            find_parent_bench(&home.join("project"), Some(home.as_path())),
            None
        );
        assert_eq!(
            find_parent_bench(&home.join("project"), None),
            Some(bench.root.clone())
        );
    }

    #[test]
    fn reads_apps_in_file_order_and_sites_sorted() {
        let bench = TempBench::new();
        bench.write("sites/apps.txt", "frappe\nerpnext\n\n  crm  \nhrms\n");
        bench.add_site("b.localhost").add_site("a.localhost");
        mkdir(&bench.path("sites/assets"));
        let ws = Workspace::discover(&bench.root).unwrap();
        assert_eq!(ws.apps().unwrap(), ["frappe", "erpnext", "crm", "hrms"]);
        assert_eq!(ws.sites().unwrap(), ["a.localhost", "b.localhost"]);
    }

    #[test]
    fn common_config_keeps_unknown_keys_in_order() {
        let bench = TempBench::new();
        bench.write(
            "sites/common_site_config.json",
            r#"{"zeta_third_party": {"n": 1}, "default_site": "a.localhost", "alpha": 2.50}"#,
        );
        let ws = Workspace::discover(&bench.root).unwrap();
        let config = ws.common_config().unwrap();
        let keys: Vec<&str> = config.keys().map(String::as_str).collect();
        assert_eq!(keys, ["zeta_third_party", "default_site", "alpha"]);
        assert_eq!(ws.default_site().unwrap().as_deref(), Some("a.localhost"));
    }

    #[test]
    fn missing_and_malformed_config() {
        let bench = TempBench::new();
        let ws = Workspace::discover(&bench.root).unwrap();
        assert!(ws.common_config().unwrap().is_empty());
        bench.write("sites/common_site_config.json", "[1, 2]");
        assert!(matches!(ws.common_config(), Err(Error::Config { .. })));
    }
}
