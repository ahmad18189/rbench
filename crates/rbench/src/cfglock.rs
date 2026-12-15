//! Locked, atomic writes of `common_site_config.json` and `site_config.json`
//! (SRS ENV-06).
//!
//! The lock files are the ones Frappe's own `set-config` takes
//! (`frappe:frappe/utils/synchronization.py:15-41`, called from
//! `frappe:frappe/installer.py:732`): `config/site_config.lock` for the bench
//! and `sites/<site>/locks/site_config.lock` for a site, held with `flock`,
//! which is what Python's `filelock` uses on Unix. So an rbench setter and a
//! framework `set-config` wait for each other. Stock Bench's own setters take
//! no lock.
//!
//! The new content goes to a temporary file that is renamed over the old one
//! (`frappe:frappe/installer.py:759-763`), so a reader sees the old file or
//! the new one, never part of one.

use std::fs::{self, File, OpenOptions};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Frappe waits 30 seconds for the same lock.
const TIMEOUT: Duration = Duration::from_secs(30);

/// Held until dropped.
pub struct Lock {
    file: File,
}

impl Drop for Lock {
    fn drop(&mut self) {
        // SAFETY: the descriptor is open for as long as `self.file` lives.
        unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_UN) };
    }
}

fn acquire(path: &Path, timeout: Duration) -> Result<Lock, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let started = Instant::now();
    loop {
        // SAFETY: flock on a descriptor this function owns.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(Lock { file });
        }
        let error = std::io::Error::last_os_error();
        if error.kind() != std::io::ErrorKind::WouldBlock {
            return Err(format!("{}: {error}", path.display()));
        }
        if started.elapsed() >= timeout {
            return Err(format!(
                "another process has held {} for {} seconds; nothing was changed.\n\
                 Wait for it to finish. Deleting the lock file does not release the lock.",
                path.display(),
                timeout.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The lock for `sites/common_site_config.json`.
pub fn common(bench: &Path) -> Result<Lock, String> {
    acquire(&bench.join("config").join("site_config.lock"), TIMEOUT)
}

/// The lock for `sites/<site>/site_config.json`.
pub fn site(bench: &Path, site: &str) -> Result<Lock, String> {
    let path: PathBuf = bench
        .join("sites")
        .join(site)
        .join("locks")
        .join("site_config.lock");
    acquire(&path, TIMEOUT)
}

/// Replace `path` with `content` in one step, keeping its permission bits.
pub fn write(path: &Path, content: &str) -> Result<(), String> {
    let temporary = PathBuf::from(format!("{}.{}.tmp", path.display(), std::process::id()));
    let result = (|| {
        fs::write(&temporary, content)?;
        if let Ok(meta) = fs::metadata(path) {
            fs::set_permissions(&temporary, meta.permissions())?;
        }
        fs::rename(&temporary, path)
    })();
    result.map_err(|e| {
        let _ = fs::remove_file(&temporary);
        format!("{}: {e}", path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_held_lock_makes_the_next_one_wait_then_give_up() {
        let bench = bench_workspace::testing::TempBench::new();
        let path = bench.path("config/site_config.lock");
        let held = acquire(&path, Duration::from_millis(10)).unwrap();
        let error = acquire(&path, Duration::from_millis(120)).err().unwrap();
        assert!(error.contains("nothing was changed"), "{error}");
        drop(held);
        assert!(acquire(&path, Duration::from_millis(10)).is_ok());
    }

    #[test]
    fn write_replaces_the_file_and_keeps_its_mode() {
        let bench = bench_workspace::testing::TempBench::new();
        let dir = bench.path("sites/one.localhost");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("site_config.json");
        fs::write(&path, "{}").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        write(&path, "{\"a\": 1}").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"a\": 1}");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
        assert_eq!(
            fs::read_dir(&dir).unwrap().count(),
            1,
            "temporary file left behind"
        );
    }
}
