//! The smaller Bench operations: configuration setters, git remotes and
//! branches, app housekeeping and a few utilities.
//!
//! Each follows the reference function named in its comment. Where rbench
//! deliberately differs, the comment says so and `docs/cli-differences.md`
//! lists it.

use crate::ops::{self, failed, OpError};
use bench_workspace::Workspace;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Bench commands rbench will not run, with the reason shown to the user.
pub const WONT_RUN: [(&str, &str); 4] = [
    (
        "install",
        "it installs system packages with ansible under sudo. rbench does not install system \
         packages or call sudo; install MariaDB, Redis, nginx and supervisor with your system's \
         package manager.",
    ),
    (
        "renew-lets-encrypt",
        "it stops nginx and runs certbot as root. Run `certbot renew` as root yourself.",
    ),
    (
        "download-translations",
        "it downloads CSV translation files into the apps' source folders from a translation \
         server; rbench has no downloader for it yet.",
    ),
    (
        "src",
        "it prints the folder of Bench's Python source. rbench is a single executable and has \
         no source folder at run time.",
    ),
];

pub const COMMANDS: [&str; 29] = [
    "app-cache",
    "backup-all-sites",
    "completions",
    "config",
    "disable-production",
    "drop",
    "exclude-app",
    "find",
    "include-app",
    "migrate-env",
    "new-app",
    "pip",
    "remote-reset-url",
    "remote-set-url",
    "remote-urls",
    "remove",
    "remove-app",
    "retry-upgrade",
    "rm",
    "set-mariadb-host",
    "set-nginx-port",
    "set-redis-cache-host",
    "set-redis-queue-host",
    "set-redis-socketio-host",
    "set-ssl-certificate",
    "set-ssl-key",
    "set-url-root",
    "switch-to-branch",
    "switch-to-develop",
];
/// `validate-dependencies` is the thirtieth; it is listed apart because it changes nothing.
pub const READ_ONLY: [&str; 1] = ["validate-dependencies"];

pub const CONFIG_COMMANDS: [&str; 8] = [
    "restart_supervisor_on_update",
    "restart_systemd_on_update",
    "dns_multitenant",
    "rebase_on_pull",
    "serve_default_site",
    "http_timeout",
    "set-common-config",
    "remove-common-config",
];

pub fn is_command(command: &str) -> bool {
    COMMANDS.contains(&command) || READ_ONLY.contains(&command)
}

pub fn run(command: &str, workspace: Option<&Workspace>, args: &[String]) -> Result<(), OpError> {
    match command {
        "find" => return find(args),
        "drop" => return drop_bench(args),
        "app-cache" => return app_cache(args),
        "completions" => return completions(args),
        _ => {}
    }
    let workspace = workspace.ok_or_else(|| {
        OpError::Failed(
            "this is not inside a bench (need apps, sites, config, logs in it or a parent folder)"
                .to_owned(),
        )
    })?;
    let bench = workspace.root();
    match command {
        "set-mariadb-host" => set_common(bench, "db_host", one(command, "HOST", args)?),
        "set-redis-cache-host" => set_redis(bench, "redis_cache", one(command, "HOST", args)?),
        "set-redis-queue-host" => set_redis(bench, "redis_queue", one(command, "HOST", args)?),
        "set-redis-socketio-host" => {
            set_redis(bench, "redis_socketio", one(command, "HOST", args)?)
        }
        "set-nginx-port" | "set-ssl-certificate" | "set-ssl-key" | "set-url-root" => {
            set_site(workspace, command, args)
        }
        "config" => config(bench, args),
        "exclude-app" => exclude(bench, one(command, "APP", args)?, true),
        "include-app" => exclude(bench, one(command, "APP", args)?, false),
        "remote-urls" => remote_urls(bench, args),
        "remote-set-url" => remote_set_url(bench, one(command, "GIT_URL", args)?),
        "remote-reset-url" => {
            let app = one(command, "APP", args)?;
            remote_set_url(bench, &format!("https://github.com/frappe/{app}.git"))
        }
        "switch-to-branch" => switch_to_branch(bench, args),
        "switch-to-develop" => {
            none(command, args)?;
            let apps: Vec<String> = ["frappe", "erpnext"].map(String::from).to_vec();
            switch_branch(bench, "develop", &apps, true)
        }
        "validate-dependencies" => {
            none(command, args)?;
            validate_dependencies(bench)
        }
        "new-app" => new_app(bench, args),
        "remove" | "rm" | "remove-app" => remove_app(workspace, command, args),
        "pip" => Err(pip(bench, args)),
        "backup-all-sites" => {
            none(command, args)?;
            backup_all_sites(workspace)
        }
        "disable-production" => {
            none(command, args)?;
            disable_production(bench);
            Ok(())
        }
        "migrate-env" => migrate_env(bench, args),
        other => Err(OpError::Usage(format!("no such command: {other}"))),
    }
}

// ------------------------------------------------------------------ arguments

fn one<'a>(command: &str, name: &str, args: &'a [String]) -> Result<&'a str, OpError> {
    match args {
        [value] if !value.starts_with("--") => Ok(value),
        _ => Err(OpError::Usage(format!(
            "usage: rbench {command} {name}. Nothing was run."
        ))),
    }
}

fn none(command: &str, args: &[String]) -> Result<(), OpError> {
    match args.first() {
        Some(extra) => Err(OpError::Usage(format!(
            "{command} takes no argument: {extra}. Nothing was run."
        ))),
        None => Ok(()),
    }
}

// -------------------------------------------------------------- common config

fn sort_keys(value: &mut Value) {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = std::mem::take(map).into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            for (key, mut inner) in entries {
                sort_keys(&mut inner);
                map.insert(key, inner);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(sort_keys),
        _ => {}
    }
}

fn read_common(bench: &Path) -> Result<BTreeMap<String, Value>, OpError> {
    let path = bench.join("sites").join("common_site_config.json");
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| failed(path.display(), e)),
        Err(_) => Ok(BTreeMap::new()),
    }
}

/// `json.dump(config, indent=1, sort_keys=True)` (`bench/config/common_site_config.py` put_config).
fn write_common(bench: &Path, mut config: BTreeMap<String, Value>) -> Result<(), OpError> {
    for value in config.values_mut() {
        sort_keys(value);
    }
    let path = bench.join("sites").join("common_site_config.json");
    crate::cfglock::write(&path, &ops::to_json(&config, b" ")).map_err(OpError::Failed)
}

/// Read, change and rewrite under the bench's config lock (SRS ENV-06).
fn update_common(bench: &Path, changes: Vec<(String, Value)>) -> Result<(), OpError> {
    let _lock = crate::cfglock::common(bench).map_err(OpError::Failed)?;
    let mut config = read_common(bench)?;
    config.extend(changes);
    write_common(bench, config)
}

fn set_common(bench: &Path, key: &str, value: &str) -> Result<(), OpError> {
    update_common(bench, vec![(key.to_owned(), json!(value))])
}

/// `bench/utils/bench.py` set_redis_*_host: a bare host gets the `redis://` scheme.
fn set_redis(bench: &Path, key: &str, host: &str) -> Result<(), OpError> {
    let url = if host.to_lowercase().starts_with("redis") {
        host.to_owned()
    } else {
        format!("redis://{host}")
    };
    set_common(bench, key, &url)
}

/// What Python's `ast.literal_eval` makes of a value, for the literals a
/// config value can be; anything else stays a string.
fn literal(text: &str) -> Value {
    let trimmed = text.trim();
    match trimmed {
        "true" | "True" => return json!(true),
        "false" | "False" => return json!(false),
        "None" => return Value::Null,
        _ => {}
    }
    if let Ok(number) = trimmed.parse::<i64>() {
        return json!(number);
    }
    if trimmed.contains(['.', 'e', 'E']) {
        if let Ok(number) = trimmed.parse::<f64>() {
            if number.is_finite() {
                return json!(number);
            }
        }
    }
    let quoted = |quote: char| {
        trimmed.len() >= 2
            && trimmed.starts_with(quote)
            && trimmed.ends_with(quote)
            && !trimmed[1..trimmed.len() - 1].contains(quote)
    };
    if quoted('"') || quoted('\'') {
        return json!(trimmed[1..trimmed.len() - 1]);
    }
    if trimmed.starts_with('[') || trimmed.starts_with('{') {
        if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
            return value;
        }
        // Python writes strings with single quotes.
        if let Ok(value) = serde_json::from_str::<Value>(&trimmed.replace('\'', "\"")) {
            return value;
        }
    }
    json!(text)
}

/// `bench config ...` (`bench/commands/config.py`).
fn config(bench: &Path, args: &[String]) -> Result<(), OpError> {
    let Some((sub, rest)) = args.split_first() else {
        return Err(OpError::Usage(format!(
            "usage: rbench config COMMAND. Commands: {}.",
            CONFIG_COMMANDS.join(", ")
        )));
    };
    match sub.as_str() {
        "restart_supervisor_on_update"
        | "restart_systemd_on_update"
        | "dns_multitenant"
        | "rebase_on_pull"
        | "serve_default_site" => match rest {
            [state] if state == "on" || state == "off" => {
                update_common(bench, vec![(sub.clone(), json!(state == "on"))])
            }
            _ => Err(OpError::Usage(format!(
                "usage: rbench config {sub} on|off. Nothing was changed."
            ))),
        },
        "http_timeout" => match rest {
            [seconds] if seconds.parse::<i64>().is_ok() => update_common(
                bench,
                vec![(sub.clone(), json!(seconds.parse::<i64>().unwrap_or(0)))],
            ),
            _ => Err(OpError::Usage(
                "usage: rbench config http_timeout SECONDS. Nothing was changed.".to_owned(),
            )),
        },
        "set-common-config" => {
            let mut changes = Vec::new();
            let mut iter = rest.iter();
            while let Some(arg) = iter.next() {
                let pair = (arg == "-c" || arg == "--config")
                    .then(|| iter.next().zip(iter.next()))
                    .flatten();
                let Some((key, value)) = pair else {
                    return Err(OpError::Usage(
                        "usage: rbench config set-common-config -c KEY VALUE [-c KEY VALUE ...]. \
                         Nothing was changed."
                            .to_owned(),
                    ));
                };
                changes.push((key.clone(), literal(value)));
            }
            update_common(bench, changes)
        }
        "remove-common-config" => {
            let _lock = crate::cfglock::common(bench).map_err(OpError::Failed)?;
            let mut config = read_common(bench)?;
            for key in rest {
                config.remove(key);
            }
            write_common(bench, config)
        }
        other => {
            let hint = crate::dispatch::suggest(other, CONFIG_COMMANDS.iter().copied())
                .map(|close| format!(" Did you mean {close}?"))
                .unwrap_or_default();
            Err(OpError::Usage(format!(
                "no such config command: {other}.{hint} Nothing was changed."
            )))
        }
    }
}

// ---------------------------------------------------------------- site config

/// `bench/config/site_config.py`: set one key in a site's `site_config.json`.
/// The reference then regenerates nginx.conf behind a prompt; rbench writes
/// it only when there is none yet and otherwise says how to regenerate it.
fn set_site(workspace: &Workspace, command: &str, args: &[String]) -> Result<(), OpError> {
    let (key, name) = match command {
        "set-nginx-port" => ("nginx_port", "PORT"),
        "set-ssl-certificate" => ("ssl_certificate", "SSL_CERTIFICATE_PATH"),
        "set-ssl-key" => ("ssl_certificate_key", "SSL_CERTIFICATE_KEY_PATH"),
        _ => ("host_name", "URL_ROOT"),
    };
    let [site, value] = args else {
        return Err(OpError::Usage(format!(
            "usage: rbench {command} SITE {name}. Nothing was changed."
        )));
    };
    let value = if key == "nginx_port" {
        json!(value.parse::<u16>().map_err(|_| {
            OpError::Usage(format!(
                "{value} is not a port number. Nothing was changed."
            ))
        })?)
    } else {
        json!(value)
    };
    let bench = workspace.root();
    let path = bench.join("sites").join(site).join("site_config.json");
    if !path.is_file() {
        let sites = workspace.sites().unwrap_or_default();
        let hint = crate::dispatch::suggest(site, sites.iter().map(String::as_str))
            .map(|close| format!(" Did you mean {close}?"))
            .unwrap_or_default();
        return Err(OpError::Failed(format!(
            "No such site: {site}.{hint} Nothing was changed."
        )));
    }
    {
        let _lock = crate::cfglock::site(bench, site).map_err(OpError::Failed)?;
        let text = fs::read_to_string(&path).map_err(|e| failed(path.display(), e))?;
        let mut config: Map<String, Value> =
            serde_json::from_str(&text).map_err(|e| failed(path.display(), e))?;
        config.insert(key.to_owned(), value);
        crate::cfglock::write(&path, &ops::to_json(&config, b" ")).map_err(OpError::Failed)?;
    }
    if key == "host_name" {
        return Ok(());
    }
    if bench.join("config").join("nginx.conf").exists() {
        println!("config/nginx.conf was kept. Regenerate it with: rbench setup nginx --yes");
        Ok(())
    } else {
        crate::setup::setup(
            workspace,
            &[
                "nginx".to_owned(),
                "--logging".to_owned(),
                "none".to_owned(),
            ],
        )
    }
}

// -------------------------------------------------------------- excluded apps

/// `bench/app.py` add_to_excluded_apps_txt / remove_from_excluded_apps_txt.
fn exclude(bench: &Path, app: &str, add: bool) -> Result<(), OpError> {
    let path = bench.join("sites").join("excluded_apps.txt");
    let mut apps: Vec<String> = match fs::read_to_string(&path) {
        Ok(text) => text.trim().split('\n').map(str::to_owned).collect(),
        Err(_) => Vec::new(),
    };
    let listed = apps.iter().any(|name| name == app);
    if add {
        if app == "frappe" {
            return Err(OpError::Failed(
                "Frappe app cannot be excluded from update. Nothing was changed.".to_owned(),
            ));
        }
        if !bench.join("apps").join(app).exists() {
            return Err(OpError::Failed(format!(
                "The app {app} does not exist. Nothing was changed."
            )));
        }
        if listed {
            return Ok(());
        }
        apps.push(app.to_owned());
    } else {
        if !listed {
            return Ok(());
        }
        let index = apps.iter().position(|name| name == app).unwrap_or(0);
        apps.remove(index);
    }
    fs::write(&path, apps.join("\n")).map_err(|e| failed(path.display(), e))
}

// ------------------------------------------------------------------------ git

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    ops::capture(dir, "git", args)
}

/// `upstream` if the app has it, else its first remote (`bench/utils/app.py` get_remote).
fn remote_of(app_dir: &Path) -> Option<String> {
    let remotes = git(app_dir, &["remote"]).ok()?;
    if remotes.lines().any(|line| line.trim() == "upstream") {
        return Some("upstream".to_owned());
    }
    remotes.lines().next().map(|line| line.trim().to_owned())
}

/// `bench remote-urls`. The reference prints the URL as a Python bytes
/// literal (`b'https://...'`); rbench prints the URL itself.
fn remote_urls(bench: &Path, args: &[String]) -> Result<(), OpError> {
    none("remote-urls", args)?;
    for app in ops::list_apps(bench) {
        let dir = bench.join("apps").join(&app);
        if !dir.join(".git").exists() {
            continue;
        }
        let Some(remote) = remote_of(&dir) else {
            continue;
        };
        let url = git(&dir, &["config", "--get", &format!("remote.{remote}.url")])
            .map_err(|e| failed(format!("{app}: git config"), e))?;
        println!("{app}\t{url}");
    }
    Ok(())
}

/// `bench/utils/__init__.py` set_git_remote_url: the app is the last path
/// segment of the URL without its extension.
fn remote_set_url(bench: &Path, url: &str) -> Result<(), OpError> {
    let last = url.rsplit('/').next().unwrap_or_default();
    let app = last.rsplit_once('.').map_or(last, |(name, _)| name);
    if !url.contains('/') || !ops::list_apps(bench).iter().any(|name| name == app) {
        return Err(OpError::Failed(format!(
            "No app named {app}. Nothing was changed."
        )));
    }
    let dir = bench.join("apps").join(app);
    if dir.join(".git").exists() {
        ops::exec(&dir, "git", &["remote", "set-url", "upstream", url]).map_err(OpError::Failed)?;
    }
    Ok(())
}

fn major(version: &str) -> Option<u64> {
    version.split('.').next()?.trim().parse().ok()
}

/// `bench switch-to-branch BRANCH [APPS...] [--upgrade]` (`bench/utils/app.py` switch_branch).
fn switch_to_branch(bench: &Path, args: &[String]) -> Result<(), OpError> {
    let parsed = ops::parse("switch-to-branch", args, &["--upgrade"], &[], &[])?;
    let Some((branch, apps)) = parsed.positional.split_first() else {
        return Err(OpError::Usage(
            "usage: rbench switch-to-branch BRANCH [APPS...] [--upgrade]. Nothing was changed."
                .to_owned(),
        ));
    };
    switch_branch(bench, branch, apps, parsed.flag("--upgrade"))
}

/// Every app is fetched and checked before any app is switched; the
/// reference checks and switches app by app, so a refusal on the second app
/// leaves the first already switched.
fn switch_branch(
    bench: &Path,
    branch: &str,
    apps: &[String],
    upgrade: bool,
) -> Result<(), OpError> {
    let apps_dir = bench.join("apps");
    let apps: Vec<String> = if apps.is_empty() {
        let mut found: Vec<String> = fs::read_dir(&apps_dir)
            .map_err(|e| failed(apps_dir.display(), e))?
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        found
    } else {
        apps.to_vec()
    };
    let mut ready = Vec::new();
    let mut upgraded = None;
    for app in &apps {
        let dir = apps_dir.join(app);
        if !dir.exists() {
            println!("ERROR: {app} does not exist!");
            continue;
        }
        let dirty = git(&dir, &["status", "--porcelain", "--untracked-files=no"])
            .map_err(|e| failed(format!("{app}: git status"), e))?;
        if !dirty.is_empty() {
            return Err(OpError::Failed(format!(
                "app {app} has local changes that are not committed, and switching would discard \
                 them; nothing was switched.\nCommit or stash them first."
            )));
        }
        let shallow = dir.join(".git").join("shallow").exists();
        println!(
            "INFO: Fetching upstream {}for {app}",
            if shallow { "unshallow " } else { "" }
        );
        ops::exec(&dir, "git", &["remote", "set-branches", "upstream", "*"])
            .map_err(OpError::Failed)?;
        let mut fetch = vec!["fetch", "--all"];
        if shallow {
            fetch.push("--unshallow");
        }
        fetch.push("--quiet");
        ops::exec(&dir, "git", &fetch).map_err(OpError::Failed)?;

        let source = git(
            &dir,
            &["show", &format!("upstream/{branch}:{app}/__init__.py")],
        );
        let Some(target) = source.ok().and_then(|text| ops::version_from_source(&text)) else {
            return Err(OpError::Failed(format!(
                "Specified branch of app {app} is not in upstream remote; nothing was switched."
            )));
        };
        let local = ops::current_version(&dir, app).unwrap_or_default();
        if let (Some(from), Some(to)) = (major(&local), major(&target)) {
            if to > from {
                if !upgrade {
                    return Err(OpError::Failed(format!(
                        "Switching to {branch} will cause upgrade from {from} to {to}. Pass \
                         --upgrade to confirm. Nothing was switched."
                    )));
                }
                upgraded = Some((from, to));
            }
        }
        ready.push((app.clone(), dir));
    }
    let mut switched = Vec::new();
    for (app, dir) in ready {
        println!("Switching for {app}");
        ops::exec(&dir, "git", &["checkout", "-f", branch]).map_err(OpError::Failed)?;
        if git(&dir, &["symbolic-ref", "-q", "--short", "HEAD"])
            .ok()
            .as_deref()
            == Some(branch)
        {
            switched.push(app);
        } else {
            println!("ERROR: Switching branches failed for: {app}");
        }
    }
    if !switched.is_empty() {
        println!(
            "SUCCESS: Successfully switched branches for: {}",
            switched.join(", ")
        );
    }
    match upgraded {
        // The reference runs requirements, backup, migrate and build here with no
        // way back. rbench leaves that to its journaled update.
        Some((from, to)) => println!(
            "This is an upgrade from version {from} to {to}. Finish it with:\n  rbench update --requirements --patch --build"
        ),
        None if !switched.is_empty() => println!(
            "Please run `rbench update --patch` to be safe from any differences in database schema"
        ),
        None => {}
    }
    Ok(())
}

// --------------------------------------------------------------- dependencies

fn version_parts(version: &str) -> Vec<u64> {
    version
        .split(['.', '-', '+'])
        .map_while(|part| part.parse().ok())
        .collect()
}

/// A comma-separated list of comparisons such as `>=16.0.0,<17.0.0`.
/// `None` when a clause is not one of `>= > <= < == !=`.
pub(crate) fn satisfies(version: &str, spec: &str) -> Option<bool> {
    let have = version_parts(version);
    for clause in spec.split(',').map(str::trim).filter(|c| !c.is_empty()) {
        let (operator, wanted) = ["==", ">=", "<=", "!=", ">", "<"]
            .iter()
            .find_map(|op| clause.strip_prefix(op).map(|rest| (*op, rest.trim())))?;
        let mut want = version_parts(wanted);
        if want.is_empty() {
            return None;
        }
        let mut have = have.clone();
        let width = have.len().max(want.len());
        have.resize(width, 0);
        want.resize(width, 0);
        let ordering = have.cmp(&want);
        let holds = match operator {
            "==" => ordering.is_eq(),
            "!=" => ordering.is_ne(),
            ">=" => ordering.is_ge(),
            "<=" => ordering.is_le(),
            ">" => ordering.is_gt(),
            _ => ordering.is_lt(),
        };
        if !holds {
            return Some(false);
        }
    }
    Some(true)
}

/// `bench validate-dependencies`: every app's `[tool.bench.frappe-dependencies]`
/// against the apps in the bench (`bench/app.py` validate_dependency).
fn validate_dependencies(bench: &Path) -> Result<(), OpError> {
    for app in ops::list_apps(bench) {
        let app_dir = bench.join("apps").join(&app);
        let pyproject = fs::read_to_string(app_dir.join("pyproject.toml"))
            .ok()
            .and_then(|text| text.parse::<toml::Table>().ok());
        let Some(deps) = pyproject.as_ref().and_then(|table| {
            table
                .get("tool")?
                .get("bench")?
                .get("frappe-dependencies")?
                .as_table()
        }) else {
            continue;
        };
        for (dep, wanted) in deps {
            let wanted = wanted.as_str().unwrap_or_default();
            let dep_dir = bench.join("apps").join(dep);
            if !dep_dir.is_dir() {
                return Err(OpError::Failed(format!(
                    "Required frappe-dependency '{dep}' not found."
                )));
            }
            let Some(have) = ops::current_version(&dep_dir, dep) else {
                continue;
            };
            match satisfies(&have, wanted) {
                Some(true) => {}
                Some(false) => {
                    return Err(OpError::Failed(format!(
                        "Installed frappe-dependency '{dep}' version '{have}' does not satisfy required version '{wanted}'. App '{app}' might not work as expected.\nPlease install '{dep}{wanted}' first and retry"
                    )))
                }
                None => {
                    return Err(OpError::Failed(format!(
                        "App '{app}' requires '{dep}{wanted}'; rbench cannot check that kind of version rule."
                    )))
                }
            }
        }
    }
    Ok(())
}

// ----------------------------------------------------------------------- apps

fn helper(bench: &Path, args: &[&str]) -> Result<std::process::ExitStatus, OpError> {
    Command::new(bench.join("env").join("bin").join("python"))
        .args(["-m", "frappe.utils.bench_helper", "frappe"])
        .args(args)
        .current_dir(bench.join("sites"))
        .status()
        .map_err(|e| failed("frappe helper", e))
}

/// `bench new-app NAME [--no-git]` (`bench/app.py` new_app): Frappe's
/// `make-app` asks its questions on the terminal, then the app is installed.
fn new_app(bench: &Path, args: &[String]) -> Result<(), OpError> {
    let parsed = ops::parse("new-app", args, &["--no-git"], &[], &[])?;
    let [name] = parsed.positional.as_slice() else {
        return Err(OpError::Usage(
            "usage: rbench new-app APP_NAME [--no-git]. Nothing was created.".to_owned(),
        ));
    };
    let app = name.to_lowercase().replace([' ', '-'], "_");
    if app.starts_with(|c: char| c.is_ascii_digit()) || app.contains('.') || app.is_empty() {
        return Err(OpError::Usage(
            "App names cannot start with numbers(digits) or have dot(.) in them. Nothing was created."
                .to_owned(),
        ));
    }
    let apps_dir = bench.join("apps");
    if apps_dir.join(&app).exists() {
        return Err(OpError::Failed(format!(
            "apps/{app} already exists. Nothing was created."
        )));
    }
    let apps_path = apps_dir.to_string_lossy();
    let mut command = vec!["make-app", apps_path.as_ref(), app.as_str()];
    if parsed.flag("--no-git") {
        command.push("--no-git");
    }
    println!("INFO: creating new app {app}");
    let status = helper(bench, &command)?;
    if !status.success() {
        return Err(OpError::Failed(format!("make-app ended with {status}")));
    }
    ops::install_app(bench, &app, false)?;
    ops::sync_states(bench, Some((&app, None)))?;
    ops::build_assets(bench, Some(&app))
}

/// Sites that have the app installed, read from `list-apps --format json`.
fn sites_with_app(bench: &Path, app: &str) -> Result<Vec<String>, OpError> {
    let output = Command::new(bench.join("env").join("bin").join("python"))
        .args(["-m", "frappe.utils.bench_helper", "frappe"])
        .args(["--site", "all", "list-apps", "--format", "json"])
        .current_dir(bench.join("sites"))
        .output()
        .map_err(|e| failed("frappe helper", e))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let parsed: Option<Map<String, Value>> = text
        .find('{')
        .and_then(|start| serde_json::from_str(&text[start..]).ok());
    let Some(by_site) = parsed.filter(|_| output.status.success()) else {
        return Err(OpError::Failed(
            "could not find out which sites have the app installed (list-apps failed); nothing was removed.\n\
             Check the sites first, or remove regardless with: --force"
                .to_owned(),
        ));
    };
    Ok(by_site
        .into_iter()
        .filter(|(_, apps)| {
            apps.as_array()
                .is_some_and(|apps| apps.iter().any(|name| name == app))
        })
        .map(|(site, _)| site)
        .collect())
}

pub(crate) fn today() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as libc::time_t);
    local_time(now, "%Y-%m-%d")
}

fn local_time(seconds: libc::time_t, format: &str) -> String {
    let mut parts: libc::tm = unsafe { std::mem::zeroed() };
    let mut buffer = [0u8; 64];
    let format = std::ffi::CString::new(format).unwrap_or_default();
    // SAFETY: localtime_r and strftime write only into the buffers given, whose sizes are passed.
    let written = unsafe {
        libc::localtime_r(&seconds, &mut parts);
        libc::strftime(
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            format.as_ptr(),
            &parts,
        )
    };
    String::from_utf8_lossy(&buffer[..written]).into_owned()
}

/// `bench remove-app NAME [--no-backup] [--force]` (`bench/bench.py` uninstall).
fn remove_app(workspace: &Workspace, command: &str, args: &[String]) -> Result<(), OpError> {
    let bench = workspace.root();
    let parsed = ops::parse(command, args, &["--no-backup", "--force"], &[], &[])?;
    let [app] = parsed.positional.as_slice() else {
        return Err(OpError::Usage(format!(
            "usage: rbench {command} APP_NAME [--no-backup] [--force]. Nothing was removed."
        )));
    };
    if app == "frappe" {
        return Err(OpError::Failed(
            "You cannot uninstall the app `frappe`. Nothing was removed.".to_owned(),
        ));
    }
    let app_dir = bench.join("apps").join(app);
    if app.contains('/') || !ops::list_apps(bench).contains(app) || !app_dir.exists() {
        return Err(OpError::Failed(format!(
            "No app named {app}. Nothing was removed."
        )));
    }
    if !parsed.flag("--force") {
        println!("Checking if app installed on active sites...");
        if let Some(site) = sites_with_app(bench, app)?.first() {
            return Err(OpError::Failed(format!(
                "Cannot remove, app is installed on site: {site}. Nothing was removed.\n\
                 Uninstall it there first: rbench --site {site} uninstall-app {app}"
            )));
        }
    }
    let package = ops::project_field(&app_dir, "name").unwrap_or_else(|| app.clone());
    let python = bench.join("env").join("bin").join("python");
    let python = python.to_string_lossy();
    let uninstalled = if ops::use_uv() {
        ops::exec(
            bench,
            "uv",
            &["pip", "uninstall", &package, "--python", &python],
        )
    } else {
        ops::exec(bench, &python, &["-m", "pip", "uninstall", "-y", &package])
    };
    uninstalled.map_err(OpError::Failed)?;

    if parsed.flag("--no-backup") {
        if app_dir.is_symlink() {
            fs::remove_file(&app_dir).map_err(|e| failed(app_dir.display(), e))?;
        } else {
            fs::remove_dir_all(&app_dir).map_err(|e| failed(app_dir.display(), e))?;
        }
        println!("INFO: App deleted from apps/{app}");
    } else {
        let archive = bench.join("archived").join("apps");
        fs::create_dir_all(&archive).map_err(|e| failed(archive.display(), e))?;
        let base = format!("{app}-{}", today());
        let name = (0..)
            .map(|n| {
                if n == 0 {
                    base.clone()
                } else {
                    format!("{base}_{n}")
                }
            })
            .find(|name| !archive.join(name).exists())
            .unwrap_or(base);
        fs::rename(&app_dir, archive.join(&name)).map_err(|e| failed(app_dir.display(), e))?;
        println!("INFO: App moved from apps/{app} to archived/apps/{name}");
    }
    ops::sync_states(bench, None)?;
    // The reference restarts the bench's processes here, under sudo where needed.
    println!("Restart the bench's processes to drop the app from memory: rbench restart");
    Ok(())
}

/// `bench pip ARGS`: pip in the bench environment. Replaces this process.
fn pip(bench: &Path, args: &[String]) -> OpError {
    use std::os::unix::process::CommandExt;
    let python = bench.join("env").join("bin").join("python");
    let error = if ops::use_uv() {
        Command::new("uv")
            .arg("pip")
            .args(args)
            .arg("--python")
            .arg(&python)
            .exec()
    } else {
        Command::new(&python).args(["-m", "pip"]).args(args).exec()
    };
    failed("pip", error)
}

// ---------------------------------------------------------------------- sites

/// `bench backup-all-sites`: `backup` for each site, stopping at the first failure.
fn backup_all_sites(workspace: &Workspace) -> Result<(), OpError> {
    let bench = workspace.root();
    let sites = workspace
        .sites()
        .map_err(|e| OpError::Failed(e.to_string()))?;
    for site in sites {
        let status = helper(bench, &["--site", &site, "backup"])?;
        if !status.success() {
            return Err(OpError::Failed(format!(
                "backup of {site} ended with {status}; the sites after it were not backed up."
            )));
        }
    }
    Ok(())
}

/// `bench disable-production` removes two links in /etc and reloads the
/// services, which needs root. rbench prints those commands.
fn disable_production(bench: &Path) {
    let name = bench
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let supervisor_dir = [
        "/etc/supervisor/conf.d",
        "/etc/supervisor.d",
        "/etc/supervisord/conf.d",
        "/etc/supervisord.d",
    ]
    .into_iter()
    .find(|dir| Path::new(dir).exists())
    .unwrap_or("/etc/supervisor/conf.d");
    println!(
        "rbench does not call sudo. To take this bench out of production, run these as root:\n"
    );
    for command in [
        format!("rm -f {supervisor_dir}/{name}.conf"),
        "supervisorctl reread".to_owned(),
        "supervisorctl update".to_owned(),
        format!("rm -f /etc/nginx/conf.d/{name}.conf"),
        "nginx -t".to_owned(),
        "systemctl reload nginx".to_owned(),
    ] {
        println!("  {command}");
    }
    println!("\nThe files in the bench's config folder are left as they are.");
}

/// `bench migrate-env PYTHON [--no-backup]`: rebuild the bench's Python
/// environment with another interpreter (`bench/utils/bench.py` migrate_env).
/// If building the new one fails, the old one is put back; the reference
/// leaves the bench without an environment.
fn migrate_env(bench: &Path, args: &[String]) -> Result<(), OpError> {
    let parsed = ops::parse("migrate-env", args, &["--no-backup"], &[], &[])?;
    let [python] = parsed.positional.as_slice() else {
        return Err(OpError::Usage(
            "usage: rbench migrate-env PYTHON [--no-backup]. Nothing was changed.".to_owned(),
        ));
    };
    let env = bench.join("env");
    let resolved = if python.contains('/') {
        std::path::absolute(python)
            .ok()
            .filter(|path| path.is_file())
    } else {
        std::env::var_os("PATH").and_then(|paths| {
            std::env::split_paths(&paths)
                .map(|dir| dir.join(python))
                .find(|candidate| candidate.is_file())
        })
    };
    let Some(resolved) = resolved else {
        return Err(OpError::Failed(format!(
            "{python} was not found. Nothing was changed."
        )));
    };
    if resolved.starts_with(&env) {
        return Err(OpError::Failed(
            "Python version supplied is present in the bench's own virtual environment, which is \
             about to be replaced. Use an interpreter outside it. Nothing was changed."
                .to_owned(),
        ));
    }
    let apps = ops::list_apps(bench);
    let keep = bench.join("archived").join("envs").join(local_time(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as libc::time_t),
        "%Y%m%d_%H%M%S",
    ));
    if let Some(parent) = keep.parent() {
        fs::create_dir_all(parent).map_err(|e| failed(parent.display(), e))?;
    }
    println!("Backing up Virtual Environment");
    fs::rename(&env, &keep).map_err(|e| failed(env.display(), e))?;

    let built = build_env(bench, &env, &resolved, &apps);
    if let Err(error) = built {
        let _ = fs::remove_dir_all(&env);
        fs::rename(&keep, &env).map_err(|e| {
            failed(
                format!("putting the old environment back from {}", keep.display()),
                e,
            )
        })?;
        return Err(OpError::Failed(format!(
            "{error}\nThe new environment could not be built; the old one was put back."
        )));
    }
    if parsed.flag("--no-backup") {
        fs::remove_dir_all(&keep).map_err(|e| failed(keep.display(), e))?;
    } else {
        println!("The old environment is in {}", keep.display());
    }
    println!("Migration Successful to {}", resolved.display());
    println!("Restart the bench's processes so they use the new environment: rbench restart");
    Ok(())
}

fn build_env(bench: &Path, env: &Path, python: &Path, apps: &[String]) -> Result<(), String> {
    let (env_text, python_text) = (env.to_string_lossy(), python.to_string_lossy());
    println!("Setting up a New Virtual {python_text} Environment");
    let env_python = env.join("bin").join("python");
    let env_python = env_python.to_string_lossy();
    if ops::use_uv() {
        ops::exec(
            bench,
            "uv",
            &["venv", &env_text, "--seed", "--python", &python_text],
        )?;
    } else {
        ops::exec(bench, &python_text, &["-m", "venv", &env_text])?;
    }
    let ordered = ["frappe".to_owned()]
        .into_iter()
        .filter(|frappe| apps.contains(frappe))
        .chain(apps.iter().filter(|app| *app != "frappe").cloned());
    for app in ordered {
        let path = format!("apps/{app}");
        if ops::use_uv() {
            ops::exec(
                bench,
                "uv",
                &["pip", "install", "-e", &path, "--python", &env_python],
            )?;
        } else {
            ops::exec(
                bench,
                &env_python,
                &["-m", "pip", "install", "--upgrade", "-e", &path],
            )?;
        }
    }
    Ok(())
}

// --------------------------------------------------------- outside of a bench

/// `bench find [LOCATION]`: benches below a folder (`bench/utils/__init__.py` find_benches).
fn find(args: &[String]) -> Result<(), OpError> {
    let start = match args {
        [] => std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default(),
        [location] if !location.starts_with("--") => {
            let path = PathBuf::from(location);
            if !path.exists() {
                return Err(OpError::Failed("Directory doesn't exist".to_owned()));
            }
            std::path::absolute(&path).unwrap_or(path)
        }
        _ => return Err(OpError::Usage("usage: rbench find [LOCATION]".to_owned())),
    };
    if bench_workspace::is_bench_directory(&start) {
        println!("{} is a bench directory!", start.display());
        return Ok(());
    }
    let mut found = Vec::new();
    find_below(&start, &mut found);
    Ok(())
}

fn find_below(directory: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() || path.is_symlink() {
            continue;
        }
        if bench_workspace::is_bench_directory(&path) {
            println!("{} found!", path.display());
            found.push(path);
        } else {
            find_below(&path, found);
        }
    }
}

/// `bench drop PATH`: delete a bench that has no sites, and its backup job.
fn drop_bench(args: &[String]) -> Result<(), OpError> {
    let [path] = args else {
        return Err(OpError::Usage(
            "usage: rbench drop PATH. Nothing was removed.".to_owned(),
        ));
    };
    let bench = std::path::absolute(path).map_err(|e| failed(path, e))?;
    if !bench_workspace::is_bench_directory(&bench) {
        return Err(OpError::Failed(format!(
            "Bench {} does not exist. Nothing was removed.",
            bench.display()
        )));
    }
    let has_site = fs::read_dir(bench.join("sites"))
        .map_err(|e| failed(bench.join("sites").display(), e))?
        .flatten()
        .any(|entry| entry.path().join("site_config.json").is_file());
    if has_site {
        return Err(OpError::Failed(
            "Cannot remove non-empty bench directory: it still has sites. Nothing was removed."
                .to_owned(),
        ));
    }
    // The backup job of this bench, whichever tool added it.
    if let Ok(current) = ops::read_crontab() {
        let marker = format!("cd {} && ", bench.display());
        let kept: Vec<&str> = current
            .lines()
            .filter(|line| !(line.contains(&marker) && line.contains("--site all backup")))
            .collect();
        if kept.len() != current.lines().count() {
            use std::io::Write;
            let mut text = kept.join("\n");
            text.push('\n');
            let child = Command::new("crontab")
                .arg("-")
                .stdin(std::process::Stdio::piped())
                .spawn();
            if let Ok(mut child) = child {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                let _ = child.wait();
                println!("Removed this bench's backup job from your crontab.");
            }
        }
    }
    fs::remove_dir_all(&bench).map_err(|e| failed(bench.display(), e))?;
    println!("Bench dropped");
    Ok(())
}

pub(crate) fn cache_dir() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("HOME")?)
            .join(".cache")
            .join("bench")
            .join("apps"),
    )
}

fn megabytes(bytes: u64) -> f64 {
    bytes as f64 / 1_000_000.0
}

/// `bench app-cache [--clear] [--remove-app APP] [--remove-key KEY]`: the
/// get-app cache in `~/.cache/bench/apps` (`bench/utils/bench.py` cache_helper).
/// `get-app --cache-key` fills it (`getapp.rs`).
fn app_cache(args: &[String]) -> Result<(), OpError> {
    use std::os::unix::fs::MetadataExt;
    let parsed = ops::parse(
        "app-cache",
        args,
        &["--clear"],
        &["--remove-app", "--remove-key"],
        &[],
    )?;
    none("app-cache", &parsed.positional)?;
    let Some(dir) = cache_dir() else {
        return Err(OpError::Failed("no home folder".to_owned()));
    };
    let archives = |dir: &Path| -> Vec<PathBuf> {
        fs::read_dir(dir)
            .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
            .unwrap_or_default()
    };
    let is_archive = |path: &Path| {
        matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("tar" | "tgz")
        )
    };
    let app = parsed.values.get("--remove-app").map_or("", String::as_str);
    let key = parsed.values.get("--remove-key").map_or("", String::as_str);
    if !app.is_empty() || !key.is_empty() {
        let short: String = key.chars().take(10).collect();
        let (mut count, mut size) = (0u64, 0u64);
        for path in archives(&dir).into_iter().filter(|path| is_archive(path)) {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let matches = (!app.is_empty() && name.starts_with(&format!("{app}-")))
                || (!key.is_empty() && name.contains(&format!("-{short}.")));
            if !matches {
                continue;
            }
            size += path.metadata().map_or(0, |m| m.len());
            count += 1;
            let _ = fs::remove_file(&path);
            println!("Removed {name}");
        }
        if count > 0 {
            println!(
                "Cleared {:.3} MB belonging to {count} items",
                megabytes(size)
            );
        } else {
            println!("No items removed");
        }
        return Ok(());
    }
    if parsed.flag("--clear") {
        let items = archives(&dir);
        if items.is_empty() {
            println!("No cached items");
            return Ok(());
        }
        let size: u64 = items
            .iter()
            .map(|path| path.symlink_metadata().map_or(0, |m| m.len()))
            .sum();
        fs::remove_dir_all(&dir).map_err(|e| failed(dir.display(), e))?;
        println!(
            "Cleared {:.3} MB belonging to {} items",
            megabytes(size),
            items.len()
        );
        return Ok(());
    }
    let (mut count, mut size) = (0u64, 0u64);
    for path in archives(&dir).into_iter().filter(|path| is_archive(path)) {
        let Ok(meta) = path.metadata() else {
            continue;
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if count == 0 {
            println!(
                "{:15}  {:90}  {:>13}  COMPRESSED  {:19}  {:19}  ",
                "APP", "FILE", "SIZE", "CREATED", "ACCESSED"
            );
        }
        count += 1;
        size += meta.len();
        let compressed = if name.ends_with(".tgz") {
            "True"
        } else {
            "False"
        };
        println!(
            "{:15}  {:90}  {:10.3} MB  {:10}  {}  {}  ",
            name.split('.').next().unwrap_or_default(),
            name,
            megabytes(meta.len()),
            compressed,
            local_time(meta.ctime() as libc::time_t, "%Y-%m-%d %H:%M:%S"),
            local_time(meta.atime() as libc::time_t, "%Y-%m-%d %H:%M:%S"),
        );
    }
    if count > 0 {
        println!(
            "Total size {:.3} MB belonging to {count} items",
            megabytes(size)
        );
    } else {
        println!("No cached items");
    }
    Ok(())
}

/// `bench completions`: install tab completion. rbench writes the script to
/// a file and prints the line to add to the shell profile; it edits the
/// profile only with `--yes`, where the reference asks at a prompt.
fn completions(args: &[String]) -> Result<(), OpError> {
    let parsed = ops::parse(
        "completions",
        args,
        &["--bash", "--zsh", "--skip-rc", "--yes"],
        &["--path", "--rc-file"],
        &[],
    )?;
    none("completions", &parsed.positional)?;
    let shell = if parsed.flag("--bash") {
        "bash".to_owned()
    } else if parsed.flag("--zsh") {
        "zsh".to_owned()
    } else {
        std::env::var("SHELL")
            .ok()
            .and_then(|shell| shell.rsplit('/').next().map(str::to_owned))
            .unwrap_or_default()
    };
    let Some(script) = crate::admin::completion_script(&shell) else {
        return Err(OpError::Usage(
            "Could not detect shell. Pass --bash or --zsh.".to_owned(),
        ));
    };
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let path = parsed
        .values
        .get("--path")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            home.join(".local/share/rbench")
                .join(format!("completion.{shell}"))
        });
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| failed(parent.display(), e))?;
    }
    fs::write(&path, script).map_err(|e| failed(path.display(), e))?;
    println!("Wrote {}", path.display());
    let line = format!("source {}", path.display());
    let rc = parsed
        .values
        .get("--rc-file")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(if shell == "zsh" { ".zshrc" } else { ".bashrc" }));
    if parsed.flag("--skip-rc") {
        return Ok(());
    }
    if !parsed.flag("--yes") {
        println!(
            "To load it in every new shell, add this line to {}:\n  {line}",
            rc.display()
        );
        println!("Or let rbench add it: rbench completions --{shell} --yes");
        return Ok(());
    }
    let current = fs::read_to_string(&rc).unwrap_or_default();
    if current.lines().any(|existing| existing.trim() == line) {
        println!("{} already loads it.", rc.display());
        return Ok(());
    }
    let mut text = current;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text += &format!("{line}\n");
    fs::write(&rc, text).map_err(|e| failed(rc.display(), e))?;
    println!("Added to {}:\n  {line}", rc.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_workspace::testing::TempBench;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn common(bench: &TempBench) -> String {
        fs::read_to_string(bench.path("sites/common_site_config.json")).unwrap()
    }

    #[test]
    fn literals_follow_python() {
        assert_eq!(literal("true"), json!(true));
        assert_eq!(literal("False"), json!(false));
        assert_eq!(literal("42"), json!(42));
        assert_eq!(literal("1.5"), json!(1.5));
        assert_eq!(literal("None"), Value::Null);
        assert_eq!(literal("'quoted'"), json!("quoted"));
        assert_eq!(literal("[1, 'a']"), json!([1, "a"]));
        assert_eq!(literal("{'k': 2}"), json!({"k": 2}));
        assert_eq!(literal("plain"), json!("plain"));
        assert_eq!(literal("redis://h:1"), json!("redis://h:1"));
    }

    #[test]
    fn hosts_and_config_switches_are_written_sorted() {
        let bench = TempBench::new();
        bench.write(
            "sites/common_site_config.json",
            r#"{"z": 1, "a": {"y": 1, "b": 2}}"#,
        );
        let workspace = Workspace::discover(&bench.root).unwrap();
        run(
            "set-mariadb-host",
            Some(&workspace),
            &args(&["db.internal"]),
        )
        .unwrap();
        run(
            "set-redis-cache-host",
            Some(&workspace),
            &args(&["cache:6379/1"]),
        )
        .unwrap();
        run(
            "set-redis-queue-host",
            Some(&workspace),
            &args(&["redis://q:6379"]),
        )
        .unwrap();
        run(
            "config",
            Some(&workspace),
            &args(&["dns_multitenant", "on"]),
        )
        .unwrap();
        run("config", Some(&workspace), &args(&["http_timeout", "300"])).unwrap();
        run(
            "config",
            Some(&workspace),
            &args(&["set-common-config", "-c", "x", "true", "-c", "n", "7"]),
        )
        .unwrap();
        run(
            "config",
            Some(&workspace),
            &args(&["remove-common-config", "z", "missing"]),
        )
        .unwrap();
        assert_eq!(
            common(&bench),
            "{\n \"a\": {\n  \"b\": 2,\n  \"y\": 1\n },\n \"db_host\": \"db.internal\",\n \"dns_multitenant\": true,\n \"http_timeout\": 300,\n \"n\": 7,\n \"redis_cache\": \"redis://cache:6379/1\",\n \"redis_queue\": \"redis://q:6379\",\n \"x\": true\n}"
        );
        for bad in [
            args(&["dns_multitenant", "maybe"]),
            args(&["http_timeout", "soon"]),
            args(&["nope"]),
            args(&[]),
        ] {
            assert_eq!(
                run("config", Some(&workspace), &bad)
                    .unwrap_err()
                    .exit_code(),
                2
            );
        }
    }

    #[test]
    fn site_settings_need_an_existing_site_and_keep_key_order() {
        let bench = TempBench::new();
        bench.add_site("one.localhost");
        bench.write(
            "sites/one.localhost/site_config.json",
            r#"{"db_name": "x", "a": 1}"#,
        );
        bench.write("config/nginx.conf", "kept");
        let workspace = Workspace::discover(&bench.root).unwrap();
        run(
            "set-nginx-port",
            Some(&workspace),
            &args(&["one.localhost", "8081"]),
        )
        .unwrap();
        run(
            "set-url-root",
            Some(&workspace),
            &args(&["one.localhost", "https://one.example.com"]),
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(bench.path("sites/one.localhost/site_config.json")).unwrap(),
            "{\n \"db_name\": \"x\",\n \"a\": 1,\n \"nginx_port\": 8081,\n \"host_name\": \"https://one.example.com\"\n}"
        );
        assert_eq!(
            fs::read_to_string(bench.path("config/nginx.conf")).unwrap(),
            "kept"
        );
        let err = run(
            "set-ssl-key",
            Some(&workspace),
            &args(&["one.localhots", "/k"]),
        )
        .unwrap_err();
        assert!(err.to_string().contains("Did you mean one.localhost?"));
        assert_eq!(
            run(
                "set-nginx-port",
                Some(&workspace),
                &args(&["one.localhost", "http"])
            )
            .unwrap_err()
            .exit_code(),
            2
        );
    }

    #[test]
    fn excluded_apps_file_follows_the_reference() {
        let bench = TempBench::new();
        fs::create_dir_all(bench.path("apps/erpnext")).unwrap();
        fs::create_dir_all(bench.path("apps/hrms")).unwrap();
        let workspace = Workspace::discover(&bench.root).unwrap();
        let file = bench.path("sites/excluded_apps.txt");
        run("exclude-app", Some(&workspace), &args(&["erpnext"])).unwrap();
        run("exclude-app", Some(&workspace), &args(&["hrms"])).unwrap();
        run("exclude-app", Some(&workspace), &args(&["hrms"])).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "erpnext\nhrms");
        run("include-app", Some(&workspace), &args(&["erpnext"])).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "hrms");
        assert!(run("exclude-app", Some(&workspace), &args(&["frappe"])).is_err());
        assert!(run("exclude-app", Some(&workspace), &args(&["ghost"])).is_err());
    }

    #[test]
    fn version_rules() {
        assert_eq!(satisfies("16.66.0", ">=16.60.0,<17.0.0"), Some(true));
        assert_eq!(satisfies("15.9.0", ">=16.0.0,<17.0.0"), Some(false));
        assert_eq!(satisfies("17.0.0", ">=16.0.0,<17.0.0"), Some(false));
        assert_eq!(satisfies("16.0.0-dev", "==16.0.0"), Some(true));
        assert_eq!(satisfies("16.1", ">16"), Some(true));
        assert_eq!(satisfies("16.0.0", "^16.0.0"), None);
    }

    #[test]
    fn remove_app_refuses_frappe_and_unknown_apps() {
        let bench = TempBench::new();
        let workspace = Workspace::discover(&bench.root).unwrap();
        for app in ["frappe", "ghost", "../x"] {
            let err = run("remove-app", Some(&workspace), &args(&[app])).unwrap_err();
            assert!(
                err.to_string().contains("Nothing was removed"),
                "{app}: {err}"
            );
        }
        assert_eq!(
            run("rm", Some(&workspace), &args(&[]))
                .unwrap_err()
                .exit_code(),
            2
        );
    }

    #[test]
    fn drop_refuses_a_bench_with_sites_and_a_folder_that_is_not_a_bench() {
        let bench = TempBench::new();
        bench.add_site("one.localhost");
        let path = bench.root.to_string_lossy().into_owned();
        let err = run("drop", None, &args(&[&path])).unwrap_err();
        assert!(err.to_string().contains("still has sites"));
        assert!(bench.root.exists());
        let plain = bench.path("logs");
        let err = run("drop", None, &args(&[&plain.to_string_lossy()])).unwrap_err();
        assert!(err.to_string().contains("does not exist"));
        assert!(plain.exists());
    }

    #[test]
    fn remote_set_url_needs_a_known_app() {
        let bench = TempBench::new();
        let workspace = Workspace::discover(&bench.root).unwrap();
        let err = run(
            "remote-set-url",
            Some(&workspace),
            &args(&["https://github.com/frappe/ghost.git"]),
        )
        .unwrap_err();
        assert!(err.to_string().contains("No app named ghost"));
        assert!(run("remote-reset-url", Some(&workspace), &args(&["ghost"])).is_err());
    }

    #[test]
    fn commands_outside_a_bench_say_so() {
        let err = run("exclude-app", None, &args(&["erpnext"])).unwrap_err();
        assert!(err.to_string().contains("not inside a bench"));
    }
}
