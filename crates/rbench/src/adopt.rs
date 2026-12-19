//! `rbench self adopt`: look at an existing bench before using rbench on it
//! (SRS ENV-02). Read-only: it reads files and runs `git status`, nothing else.
//!
//! A FAIL is something that makes an rbench operation refuse on this bench (a
//! blocker); a warning is something rbench does differently from Bench here.

use crate::admin::{check, Check, Level};
use crate::ops;
use bench_workspace::Workspace;
use serde_json::Value;
use std::fs;
use std::path::Path;

/// Procfile entries `bench init` writes (`bench:bench/config/templates/Procfile`).
const PROCFILE_ENTRIES: [&str; 7] = [
    "redis_cache",
    "redis_queue",
    "web",
    "socketio",
    "watch",
    "schedule",
    "worker",
];

/// Keys of `common_site_config.json` that Bench 5.31.1 or rbench reads or writes.
const BENCH_KEYS: [&str; 33] = [
    "background_workers",
    "default_site",
    "developer_mode",
    "dns_multitenant",
    "file_watcher_port",
    "frappe_user",
    "gunicorn_max_requests",
    "gunicorn_max_requests_jitter",
    "gunicorn_workers",
    "http_timeout",
    "live_reload",
    "maintenance_mode",
    "multi_queue_consumption",
    "pause_scheduler",
    "rebase_on_pull",
    "redis_cache",
    "redis_queue",
    "redis_socketio",
    "release_bench",
    "restart_supervisor_on_update",
    "restart_systemd_on_update",
    "serve_default_site",
    "shallow_clone",
    "socketio_port",
    "supervisor_user",
    "use_redis_auth",
    "use_worker_pool",
    "webserver_port",
    "wildcard",
    "worker_pool_size",
    "worker_pool_workers",
    "workers",
    "allow_rate_limiting",
];

/// Git, read-only: `--no-optional-locks` stops `git status` refreshing the index, which it
/// would otherwise rewrite in a copied or touched checkout.
fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut all = vec!["--no-optional-locks"];
    all.extend_from_slice(args);
    ops::capture(dir, "git", &all).ok()
}

fn app_check(bench: &Path, app: &str) -> Check {
    let name = format!("app {app}");
    let dir = bench.join("apps").join(app);
    if !dir.join(".git").exists() {
        return check(
            &name,
            Level::Warn,
            "not a git repository",
            "rbench update leaves it out, as Bench does",
        );
    }
    let commit = git(&dir, &["rev-parse", "--short", "HEAD"]).unwrap_or_default();
    let Some(branch) = git(&dir, &["symbolic-ref", "-q", "--short", "HEAD"]) else {
        return check(
            &name,
            Level::Fail,
            format!("on no branch (detached at {commit})"),
            format!(
                "rbench update refuses this. Put it on a branch: git -C apps/{app} switch BRANCH"
            ),
        );
    };
    let status = git(&dir, &["status", "--porcelain"]).unwrap_or_default();
    let edited: Vec<&str> = status
        .lines()
        .filter(|line| !line.starts_with("??"))
        .map(|line| line.get(3..).unwrap_or(line))
        .collect();
    let untracked = status.lines().filter(|line| line.starts_with("??")).count();
    let has_upstream = git(&dir, &["remote"])
        .is_some_and(|remotes| remotes.lines().any(|line| line.trim() == "upstream"));
    let mut detail = format!("branch {branch} at {commit}");
    if untracked > 0 {
        detail += &format!(", {untracked} untracked files");
    }
    if !edited.is_empty() {
        let shown: Vec<&str> = edited.iter().take(5).copied().collect();
        let more = edited.len().saturating_sub(shown.len());
        return check(
            &name,
            Level::Fail,
            format!(
                "{detail}; edited tracked files ({}): {}{}",
                edited.len(),
                shown.join(", "),
                if more > 0 { format!(" and {more} more") } else { String::new() }
            ),
            format!("rbench update refuses while these are uncommitted, as Bench does. Commit, stash or undo them: git -C apps/{app} status"),
        );
    }
    if !has_upstream {
        return check(
            &name,
            Level::Warn,
            format!("{detail}; no remote named upstream"),
            "update pulls from `upstream`; without it the app is left out",
        );
    }
    if untracked > 0 {
        return check(
            &name,
            Level::Warn,
            detail,
            format!("update leaves untracked files as they are, and they are not part of the app's code. See them with: git -C apps/{app} status"),
        );
    }
    check(&name, Level::Ok, detail, "")
}

/// Where a virtual environment was made: `pyvenv.cfg`'s `command` line (venv), else the
/// `VIRTUAL_ENV` that `bin/activate` sets (venv, virtualenv and uv all write it).
fn environment_origin(env: &Path) -> Option<String> {
    let from_cfg = fs::read_to_string(env.join("pyvenv.cfg"))
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("command = ").map(str::to_owned))
        });
    from_cfg.or_else(|| {
        let text = fs::read_to_string(env.join("bin").join("activate")).ok()?;
        text.lines().find_map(|line| {
            let line = line.trim();
            let value = line
                .strip_prefix("export ")
                .unwrap_or(line)
                .strip_prefix("VIRTUAL_ENV=")?;
            let value = value.trim_matches(|c| c == '\'' || c == '"');
            (!value.starts_with('$')).then(|| value.to_owned())
        })
    })
}

pub fn adopt(workspace: &Workspace) -> Vec<Check> {
    let bench = workspace.root();
    let mut checks = Vec::new();

    // The Python environment.
    let python = bench.join("env").join("bin").join("python");
    match fs::canonicalize(&python) {
        Ok(real) => {
            let version = ops::capture(bench, &python.to_string_lossy(), &["--version"])
                .unwrap_or_else(|_| "version unknown".to_owned());
            let made_at = environment_origin(&bench.join("env"));
            let here = bench.join("env").to_string_lossy().into_owned();
            let moved = made_at.as_deref().filter(|origin| !origin.contains(&here));
            if let Some(origin) = moved {
                checks.push(check(
                    "environment",
                    Level::Warn,
                    format!("env/bin/python -> {} ({version}); the environment was created at another path: {origin}", real.display()),
                    "scripts in env/bin may point at the old path. Rebuild it: rbench migrate-env python3",
                ));
            } else {
                checks.push(check(
                    "environment",
                    Level::Ok,
                    format!("env/bin/python -> {} ({version})", real.display()),
                    "",
                ));
            }
        }
        Err(_) => checks.push(check(
            "environment",
            Level::Fail,
            "env/bin/python is missing or its interpreter is gone",
            "nothing can run without it. Rebuild it: rbench migrate-env python3",
        )),
    }

    // Apps: edited trees, branches, remotes.
    let listed = ops::list_apps(bench);
    for app in &listed {
        checks.push(app_check(bench, app));
    }
    let in_apps_txt: Vec<String> = fs::read_to_string(bench.join("sites").join("apps.txt"))
        .unwrap_or_default()
        .lines()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect();
    let missing: Vec<&String> = in_apps_txt
        .iter()
        .filter(|app| !listed.contains(app))
        .collect();
    if !missing.is_empty() {
        checks.push(check(
            "apps.txt",
            Level::Fail,
            format!("lists apps that are not in apps/: {}", missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")),
            "framework commands fail on a missing app. Fetch it with rbench get-app or remove the line",
        ));
    }
    let excluded =
        fs::read_to_string(bench.join("sites").join("excluded_apps.txt")).unwrap_or_default();
    let excluded: Vec<&str> = excluded
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    if !excluded.is_empty() {
        checks.push(check(
            "excluded apps",
            Level::Ok,
            format!(
                "left out of updates, as with Bench: {}",
                excluded.join(", ")
            ),
            "",
        ));
    }

    // Config: release restriction, process manager, keys rbench does not use.
    let config = workspace.common_config().unwrap_or_default();
    let truthy = |key: &str| {
        config.get(key).is_some_and(|value| match value {
            Value::Bool(flag) => *flag,
            Value::Number(number) => number.as_f64() != Some(0.0),
            Value::String(text) => !text.is_empty(),
            Value::Null => false,
            _ => true,
        })
    };
    if truthy("release_bench") {
        checks.push(check(
            "release bench",
            Level::Fail,
            "release_bench is set in common_site_config.json",
            "rbench update refuses a release bench, as Bench does",
        ));
    }
    let supervisor = truthy("restart_supervisor_on_update");
    let systemd = truthy("restart_systemd_on_update");
    if supervisor || systemd || bench.join("config").join("supervisor.conf").exists() {
        let manager = if systemd { "systemd" } else { "supervisor" };
        checks.push(check(
            "process manager",
            Level::Warn,
            format!("this bench is set up for {manager}"),
            "Bench restarts it with sudo after an update; rbench never calls sudo. Use `rbench restart --supervisor` or run the printed systemctl command yourself",
        ));
    }
    let other: Vec<&str> = config
        .keys()
        .map(String::as_str)
        .filter(|key| !BENCH_KEYS.contains(key))
        .collect();
    checks.push(if other.is_empty() {
        check(
            "config keys",
            Level::Ok,
            "every key in common_site_config.json is one Bench defines",
            "",
        )
    } else {
        check(
            "config keys",
            Level::Warn,
            format!(
                "{} not one Bench defines: {}",
                if other.len() == 1 { "1 key is".to_owned() } else { format!("{} keys are", other.len()) },
                other.join(", ")
            ),
            "rbench keeps them as they are. Frappe or an app may read them; check that something still does",
        )
    });

    // Procfile: entries beyond the ones `bench init` writes.
    match fs::read_to_string(bench.join("Procfile")) {
        Ok(text) => {
            let entries: Vec<(&str, &str)> = text
                .lines()
                .filter(|line| !line.trim_start().starts_with('#'))
                .filter_map(|line| line.split_once(':'))
                .map(|(name, command)| (name.trim(), command.trim()))
                .collect();
            let custom: Vec<&str> = entries
                .iter()
                .filter(|(name, _)| !PROCFILE_ENTRIES.contains(name))
                .map(|(name, _)| *name)
                .collect();
            let through_bench = entries
                .iter()
                .filter(|(_, command)| command.split_whitespace().any(|word| word == "bench"))
                .count();
            let detail = format!(
                "{} entries, {through_bench} of them call `bench`, which `rbench start` runs as rbench",
                entries.len()
            );
            if custom.is_empty() {
                checks.push(check("Procfile", Level::Ok, detail, ""));
            } else {
                checks.push(check(
                    "Procfile",
                    Level::Warn,
                    format!("{detail}; custom entries: {}", custom.join(", ")),
                    "`rbench start` runs them as written. `rbench setup procfile --yes` would remove them",
                ));
            }
        }
        Err(_) => checks.push(check(
            "Procfile",
            Level::Warn,
            "there is no Procfile",
            "`rbench start` needs one. Write it with: rbench setup procfile",
        )),
    }

    // The backup job Bench added to the crontab keeps calling Bench.
    if let Ok(crontab) = ops::read_crontab() {
        let marker = format!("cd {} && ", bench.display());
        if let Some(line) = crontab
            .lines()
            .find(|line| line.contains(&marker) && line.contains("--site all backup"))
        {
            let program = line
                .split(&marker)
                .nth(1)
                .and_then(|rest| rest.split_whitespace().next())
                .unwrap_or("?");
            checks.push(check(
                "backup job",
                Level::Ok,
                format!("your crontab backs this bench up with {program}; rbench leaves that line alone"),
                "",
            ));
        }
    }
    if bench.join("config").join("rbench-update.lock").exists() {
        checks.push(check(
            "unfinished update",
            Level::Warn,
            "an rbench update lock is present",
            "see: rbench update --status",
        ));
    }
    checks
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_workspace::testing::TempBench;
    use std::process::Command;

    fn git_in(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(status.status.success(), "git {args:?}");
    }

    fn find<'a>(checks: &'a [Check], name: &str) -> &'a Check {
        checks
            .iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("no check {name}"))
    }

    /// Every file under `dir` with its content, to prove the inspection changed nothing.
    fn snapshot(dir: &Path, into: &mut Vec<(String, Vec<u8>)>) {
        let mut entries: Vec<_> = fs::read_dir(dir).unwrap().flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                snapshot(&path, into);
            } else {
                into.push((
                    path.display().to_string(),
                    fs::read(&path).unwrap_or_default(),
                ));
            }
        }
    }

    #[test]
    fn lists_every_blocker_and_changes_nothing() {
        let bench = TempBench::new();
        for app in ["frappe", "edited", "detached", "notes"] {
            let dir = bench.path(&format!("apps/{app}"));
            fs::create_dir_all(dir.join(app)).unwrap();
            for file in ["hooks.py", "modules.txt", "patches.txt"] {
                fs::write(dir.join(app).join(file), "").unwrap();
            }
            git_in(&dir, &["init", "-q", "-b", "main"]);
            git_in(&dir, &["add", "-A"]);
            git_in(&dir, &["commit", "-q", "-m", "one"]);
            git_in(
                &dir,
                &["remote", "add", "upstream", "https://example.com/x.git"],
            );
        }
        fs::write(bench.path("apps/edited/edited/hooks.py"), "# local edit\n").unwrap();
        fs::write(bench.path("apps/edited/notes.txt"), "untracked").unwrap();
        fs::write(bench.path("apps/notes/scratch.txt"), "untracked").unwrap();
        // A copied checkout: the index's stat data no longer matches, so a plain
        // `git status` would rewrite .git/index.
        let touched = fs::File::options()
            .write(true)
            .open(bench.path("apps/frappe/frappe/hooks.py"))
            .unwrap();
        touched
            .set_modified(
                std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000),
            )
            .unwrap();
        drop(touched);
        bench.write(
            "env/bin/activate",
            "VIRTUAL_ENV='/elsewhere/bench/env'\nexport VIRTUAL_ENV\n",
        );
        git_in(
            &bench.path("apps/detached"),
            &["checkout", "-q", "--detach"],
        );
        bench.write("sites/apps.txt", "frappe\nedited\ndetached\nnotes\nghost");
        bench.write(
            "sites/common_site_config.json",
            r#"{"release_bench": true, "restart_supervisor_on_update": 1, "webserver_port": 8000, "my_app_key": 1, "encryption_key": "x"}"#,
        );
        bench.write("Procfile", "web: bench serve --port 8000\nmailhog: mailhog -smtp-bind-addr 127.0.0.1:1025\n# note: x\n");
        let workspace = Workspace::discover(&bench.root).unwrap();

        let mut before = Vec::new();
        snapshot(&bench.root, &mut before);
        let checks = adopt(&workspace);
        let mut after = Vec::new();
        snapshot(&bench.root, &mut after);
        assert!(before == after, "the inspection changed a file");

        assert_eq!(find(&checks, "app frappe").level, Level::Ok);
        let edited = find(&checks, "app edited");
        assert_eq!(edited.level, Level::Fail);
        assert!(edited.detail.contains("edited/hooks.py") && edited.detail.contains("1 untracked"));
        assert_eq!(find(&checks, "app detached").level, Level::Fail);
        assert!(find(&checks, "apps.txt").detail.contains("ghost"));
        assert_eq!(find(&checks, "release bench").level, Level::Fail);
        assert_eq!(find(&checks, "process manager").level, Level::Warn);
        let keys = find(&checks, "config keys");
        assert!(keys.detail.contains("my_app_key") && keys.detail.contains("encryption_key"));
        assert_eq!(keys.level, Level::Warn);
        let notes = find(&checks, "app notes");
        assert_eq!(notes.level, Level::Warn);
        assert!(notes.detail.contains("1 untracked"));
        assert_eq!(
            environment_origin(&bench.path("env")).as_deref(),
            Some("/elsewhere/bench/env")
        );
        assert!(!keys.detail.contains("webserver_port"));
        let procfile = find(&checks, "Procfile");
        assert_eq!(procfile.level, Level::Warn);
        assert!(procfile.detail.contains("custom entries: mailhog"));
        assert_eq!(find(&checks, "environment").level, Level::Fail);
        assert_eq!(checks.iter().filter(|c| c.level == Level::Fail).count(), 5);
    }
}
