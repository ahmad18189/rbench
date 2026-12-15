//! Native Bench operations: `init` and `get-app` (ENV-01, ENV-03, ENV-04).
//!
//! Behaviour follows Bench v5.31.1 (`bench/utils/system.py`, `bench/app.py`,
//! `bench/bench.py`, `bench/config/`). Deliberate differences are listed in
//! `docs/cli-differences.md`; anything not implemented fails with exit status 2
//! before touching the disk.

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Exit status the reference uses when a Python package install fails (`bench/app.py:953`).
const INSTALL_FAILED: u8 = 167;

#[derive(Debug)]
pub enum OpError {
    /// Bad or unsupported invocation. Nothing was changed. Exit 2.
    Usage(String),
    /// The operation stopped partway or could not start. Exit 1.
    Failed(String),
    /// A Python package install failed. Exit 167, as in the reference.
    Install(String),
}

impl OpError {
    pub fn exit_code(&self) -> u8 {
        match self {
            OpError::Usage(_) => 2,
            OpError::Failed(_) => 1,
            OpError::Install(_) => INSTALL_FAILED,
        }
    }
}

impl fmt::Display for OpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpError::Usage(message) | OpError::Failed(message) => f.write_str(message),
            OpError::Install(message) => write!(f, "Error occured during app install: {message}"),
        }
    }
}

pub(crate) fn failed(context: impl fmt::Display, err: impl fmt::Display) -> OpError {
    OpError::Failed(format!("{context}: {err}"))
}

/// Options `init` and `get-app` accept, for shell completion.
pub const INIT_OPTIONS: [&str; 9] = [
    "--frappe-path",
    "--frappe-branch",
    "--version",
    "--python",
    "--skip-redis-config-generation",
    "--skip-assets",
    "--no-backups",
    "--no-procfile",
    "--verbose",
];
pub const GET_APP_OPTIONS: [&str; 2] = ["--branch", "--skip-assets"];

// ---------------------------------------------------------------- arguments

pub(crate) struct Parsed {
    pub(crate) flags: Vec<String>,
    pub(crate) values: BTreeMap<String, String>,
    pub(crate) positional: Vec<String>,
}

impl Parsed {
    pub(crate) fn flag(&self, name: &str) -> bool {
        self.flags.iter().any(|flag| flag == name)
    }
}

/// Split arguments into known flags, known valued options and positionals.
/// An option outside both lists is a usage error, so unimplemented reference
/// options are refused instead of ignored.
pub(crate) fn parse(
    command: &str,
    args: &[String],
    flags: &[&str],
    valued: &[&str],
    unsupported: &[&str],
) -> Result<Parsed, OpError> {
    let mut parsed = Parsed {
        flags: Vec::new(),
        values: BTreeMap::new(),
        positional: Vec::new(),
    };
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if !arg.starts_with("--") {
            parsed.positional.push(arg.clone());
            continue;
        }
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (arg.as_str(), None),
        };
        if flags.contains(&name) && inline.is_none() {
            parsed.flags.push(name.to_owned());
        } else if valued.contains(&name) {
            let value = match inline {
                Some(value) => value,
                None => iter
                    .next()
                    .cloned()
                    .ok_or_else(|| OpError::Usage(format!("option {name} requires a value")))?,
            };
            parsed.values.insert(name.to_owned(), value);
        } else if unsupported.contains(&name) {
            return Err(OpError::Usage(format!(
                "`{command} {name}` is not implemented by rbench yet; nothing was run."
            )));
        } else {
            let known = flags.iter().chain(valued).chain(unsupported).copied();
            let hint = crate::dispatch::suggest(name, known)
                .map(|close| format!(" Did you mean {close}?"))
                .unwrap_or_default();
            return Err(OpError::Usage(format!(
                "no such option for {command}: {name}.{hint} Nothing was run."
            )));
        }
    }
    Ok(parsed)
}

// ---------------------------------------------------------------- processes

/// Run a command the way the reference's `exec_cmd` does: echo it as
/// `$ <cmd>`, inherit the streams, fail on a non-zero status.
pub(crate) fn exec(cwd: &Path, program: &str, args: &[&str]) -> Result<(), String> {
    exec_shown(cwd, &display_command(program, args), program, args)
}

/// `exec` with the echoed text given separately, for commands the reference
/// formats with its own spacing.
fn exec_shown(cwd: &Path, shown: &str, program: &str, args: &[&str]) -> Result<(), String> {
    println!("$ {shown}");
    let status = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .status()
        .map_err(|err| format!("cannot run {program}: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{shown} exited with {status}"))
    }
}

fn display_command(program: &str, args: &[&str]) -> String {
    std::iter::once(program)
        .chain(args.iter().copied())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn capture(cwd: &Path, program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|err| format!("cannot run {program}: {err}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr)
            .trim_end()
            .to_owned())
    }
}

/// uv is on unless `BENCH_DISABLE_UV` is 1, true or yes (`bench/utils/__init__.py:40-46`).
pub(crate) fn use_uv() -> bool {
    let value = std::env::var("BENCH_DISABLE_UV")
        .unwrap_or_default()
        .to_lowercase();
    !matches!(value.as_str(), "1" | "true" | "yes")
}

// ------------------------------------------------------------ generated files

/// `getpass.getuser()`: the login-name variables first, then the account database.
pub(crate) fn current_user() -> String {
    ["LOGNAME", "USER", "LNAME", "USERNAME"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
        .or_else(|| capture(Path::new("."), "id", &["-un"]).ok())
        .unwrap_or_default()
}

/// `multiprocessing.cpu_count()`: CPUs online on the machine, ignoring cgroup limits.
pub(crate) fn cpu_count() -> u64 {
    let online = fs::read_to_string("/sys/devices/system/cpu/online")
        .ok()
        .and_then(|text| parse_cpu_list(text.trim()));
    online.unwrap_or_else(|| {
        std::thread::available_parallelism()
            .map(|n| n.get() as u64)
            .unwrap_or(1)
    })
}

fn parse_cpu_list(list: &str) -> Option<u64> {
    let mut total = 0;
    for part in list.split(',') {
        total += match part.split_once('-') {
            Some((first, last)) => {
                last.parse::<u64>()
                    .ok()?
                    .checked_sub(first.parse::<u64>().ok()?)?
                    + 1
            }
            None => {
                part.parse::<u64>().ok()?;
                1
            }
        };
    }
    (total > 0).then_some(total)
}

const PORT_KEYS: [(&str, u64); 6] = [
    ("webserver_port", 8000),
    ("socketio_port", 9000),
    ("file_watcher_port", 6787),
    ("redis_queue", 11000),
    ("redis_socketio", 13000),
    ("redis_cache", 13000),
];

fn port_of(key: &str, value: &Value) -> Option<u64> {
    if key.starts_with("redis_") {
        let url = value.as_str()?;
        let authority = url.split("://").nth(1).unwrap_or(url);
        let host_port = authority.split('/').next()?;
        host_port.rsplit_once(':')?.1.parse().ok()
    } else {
        value.as_u64().filter(|port| *port != 0)
    }
}

/// Next free ports: one above the highest used by any bench beside this one
/// (`bench/config/common_site_config.py:83-136`).
fn make_ports(bench: &Path) -> BTreeMap<&'static str, u64> {
    let mut highest: BTreeMap<&str, u64> = BTreeMap::new();
    let siblings = bench.parent().and_then(|parent| fs::read_dir(parent).ok());
    for entry in siblings.into_iter().flatten().flatten() {
        let config = entry.path().join("sites").join("common_site_config.json");
        let Some(Value::Object(config)) = fs::read_to_string(config)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
        else {
            continue;
        };
        for (key, _) in PORT_KEYS {
            if let Some(port) = config.get(key).and_then(|value| port_of(key, value)) {
                let seen = highest.entry(key).or_insert(port);
                *seen = (*seen).max(port);
            }
        }
    }
    let mut ports: BTreeMap<&str, u64> = PORT_KEYS
        .iter()
        .map(|(key, default)| (*key, highest.get(key).map_or(*default, |port| port + 1)))
        .collect();
    let cache = ports["redis_cache"];
    ports.insert("redis_socketio", cache);
    ports
}

pub(crate) fn default_common_config(bench: &Path) -> BTreeMap<String, Value> {
    let ports = make_ports(bench);
    let mut config: BTreeMap<String, Value> = BTreeMap::new();
    let mut set = |key: &str, value: Value| {
        config.insert(key.to_owned(), value);
    };
    set("restart_supervisor_on_update", json!(false));
    set("restart_systemd_on_update", json!(false));
    set("serve_default_site", json!(true));
    set("rebase_on_pull", json!(false));
    set("frappe_user", json!(current_user()));
    set("shallow_clone", json!(true));
    set("background_workers", json!(1));
    set("use_redis_auth", json!(false));
    set("live_reload", json!(true));
    set("gunicorn_workers", json!(cpu_count() * 2 + 1));
    for key in ["redis_cache", "redis_queue", "redis_socketio"] {
        set(key, json!(format!("redis://127.0.0.1:{}", ports[key])));
    }
    for key in ["webserver_port", "socketio_port", "file_watcher_port"] {
        set(key, json!(ports[key]));
    }
    config
}

/// Serialise like Python's `json.dump(..., indent=N)`; no trailing newline.
pub(crate) fn to_json(value: &impl serde::Serialize, indent: &[u8]) -> String {
    let mut out = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(indent);
    let mut serializer = serde_json::Serializer::with_formatter(&mut out, formatter);
    value
        .serialize(&mut serializer)
        .expect("in-memory JSON serialisation cannot fail");
    String::from_utf8(out).expect("serde_json writes UTF-8")
}

/// The reference Procfile, with or without the redis entries
/// (`bench/config/templates/Procfile`, rendered by `bench/config/procfile.py`).
pub(crate) fn procfile(webserver_port: Option<u64>, skip_watch: bool, skip_redis: bool) -> String {
    let port = webserver_port
        .map(|port| format!("--port {port}"))
        .unwrap_or_default();
    let worker_env = if cfg!(target_os = "macos") {
        "OBJC_DISABLE_INITIALIZE_FORK_SAFETY=YES NO_PROXY=*"
    } else {
        ""
    };
    let mut text = String::new();
    if !skip_redis {
        text += "\nredis_cache: redis-server config/redis_cache.conf\n";
        text += "redis_queue: redis-server config/redis_queue.conf\n";
    }
    text += "\n";
    text += &format!("\nweb: bench serve  {port}\n\n");
    text += "\nsocketio: bench socketio\n\n";
    if !skip_watch {
        text += "\nwatch: bench watch\n";
    }
    text += "\n";
    text += "\nschedule: bench schedule\n\n";
    text += &format!(
        "worker: {worker_env} bench worker 1>> logs/worker.log 2>> logs/worker.error.log\n\n"
    );
    text
}

/// `bench/patches/patches.txt` at v5.31.1.
const PATCHES_TXT: &str = "bench.patches.v3.deprecate_old_config
bench.patches.v3.celery_to_rq
bench.patches.v3.redis_bind_ip
bench.patches.v4.update_node
bench.patches.v4.update_socketio
bench.patches.v4.install_yarn #2
bench.patches.v5.fix_user_permissions
bench.patches.v5.fix_backup_cronjob
bench.patches.v5.set_live_reload_config
bench.patches.v5.update_archived_sites";

// ------------------------------------------------------------------ app state

/// A directory is an app when some child directory holds `hooks.py`,
/// `modules.txt` and `patches.txt` (`bench/utils/__init__.py:62-72`).
fn is_frappe_app(dir: &Path) -> bool {
    ["hooks.py", "modules.txt", "patches.txt"]
        .iter()
        .all(|file| {
            fs::read_dir(dir).is_ok_and(|entries| {
                entries
                    .flatten()
                    .any(|entry| entry.path().join(file).is_file())
            })
        })
}

/// Apps in directory-listing order with frappe first; empty without frappe
/// (`bench/bench.py:275-290`).
pub(crate) fn list_apps(bench: &Path) -> Vec<String> {
    let mut apps: Vec<String> = fs::read_dir(bench.join("apps"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| is_frappe_app(&entry.path()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    match apps.iter().position(|app| app == "frappe") {
        Some(index) => {
            let frappe = apps.remove(index);
            apps.insert(0, frappe);
            apps
        }
        None => Vec::new(),
    }
}

fn pyproject(app_dir: &Path) -> Option<toml::Table> {
    fs::read_to_string(app_dir.join("pyproject.toml"))
        .ok()?
        .parse()
        .ok()
}

pub(crate) fn project_field(app_dir: &Path, field: &str) -> Option<String> {
    pyproject(app_dir)?
        .get("project")?
        .get(field)?
        .as_str()
        .map(str::to_owned)
}

/// First `__version__ = "..."` assignment in a module.
pub(crate) fn version_from_source(source: &str) -> Option<String> {
    source.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix("__version__")?;
        let rest = rest.trim_start().strip_prefix('=')?.trim_start();
        let rest = rest.strip_prefix(['"', '\''])?;
        let end = rest.find(['"', '\''])?;
        (end > 0).then(|| rest[..end].to_owned())
    })
}

/// pyproject `project.version`, else `__version__` in the package (`bench/utils/app.py:306-333`).
pub(crate) fn current_version(app_dir: &Path, app: &str) -> Option<String> {
    project_field(app_dir, "version").or_else(|| {
        version_from_source(&fs::read_to_string(app_dir.join(app).join("__init__.py")).ok()?)
    })
}

/// Rewrite `sites/apps.txt` and update `sites/apps.json` (`bench/bench.py:196-272`).
pub(crate) fn sync_states(
    bench: &Path,
    added: Option<(&str, Option<&str>)>,
) -> Result<(), OpError> {
    let apps = list_apps(bench);
    let sites = bench.join("sites");
    fs::write(sites.join("apps.txt"), apps.join("\n")).map_err(|e| failed("apps.txt", e))?;

    let states_path = sites.join("apps.json");
    let existing = fs::read_to_string(&states_path).ok();
    let mut states: Map<String, Value> = existing
        .as_deref()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();

    if existing.is_none() && !apps.is_empty() {
        println!("Found existing apps updating states...");
        for (index, app) in apps.iter().enumerate() {
            states.insert(
                app.clone(),
                json!({
                    "resolution": {"commit_hash": null, "branch": null},
                    "required": [],
                    "idx": index + 1,
                    "version": current_version(&bench.join("apps").join(app), app),
                }),
            );
        }
    }
    states.retain(|app, _| apps.contains(app));

    if let Some((app, branch)) = added {
        if !states.contains_key(app) {
            let app_dir = bench.join("apps").join(app);
            let is_repo = app_dir.join(".git").exists();
            let resolution = if is_repo {
                let branch = match branch {
                    Some(branch) => branch.to_owned(),
                    None => capture(&app_dir, "git", &["rev-parse", "--abbrev-ref", "HEAD"])
                        .map_err(|e| failed("git rev-parse", e))?,
                };
                let commit = capture(&app_dir, "git", &["rev-parse", &branch])
                    .map_err(|e| failed("git rev-parse", e))?;
                json!({"commit_hash": commit, "branch": branch})
            } else {
                json!("not a repo")
            };
            let idx = states.len() + 1;
            states.insert(
                app.to_owned(),
                json!({
                    "is_repo": is_repo,
                    "resolution": resolution,
                    "required": [],
                    "idx": idx,
                    "version": current_version(&app_dir, app),
                }),
            );
        }
    }
    fs::write(&states_path, to_json(&states, b"    ")).map_err(|e| failed("apps.json", e))
}

// -------------------------------------------------------------------- get-app

/// Folder name `git clone` gives a source: last path segment up to its first dot.
fn repo_name(source: &str) -> String {
    let last = source
        .trim_end_matches('/')
        .rsplit(['/', ':'])
        .next()
        .unwrap_or(source);
    last.split('.').next().unwrap_or(last).to_owned()
}

struct Fetch<'a> {
    source: &'a str,
    branch: Option<&'a str>,
    verbose: bool,
}

/// Clone an app into `apps/`, install it into the bench environment and
/// record it. Returns the app name.
fn fetch_app(bench: &Path, fetch: &Fetch<'_>) -> Result<String, OpError> {
    let apps_dir = bench.join("apps");
    let repo = repo_name(fetch.source);
    if repo.is_empty() {
        return Err(OpError::Usage(format!(
            "cannot derive an app name from {:?}",
            fetch.source
        )));
    }
    if apps_dir.join(&repo).exists() {
        return Err(OpError::Failed(format!(
            "A directory for the application '{repo}' already exists; rbench does not overwrite it."
        )));
    }

    println!("Getting {repo}");
    let shallow = fs::read_to_string(bench.join("sites").join("common_site_config.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|config| {
            config
                .get("shallow_clone")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                && config
                    .get("release_bench")
                    .is_none_or(|v| !v.as_bool().unwrap_or(false))
        });
    let mut clone = vec!["clone", fetch.source];
    if let Some(branch) = fetch.branch {
        clone.extend(["--branch", branch]);
    }
    if shallow {
        clone.extend(["--depth", "1"]);
    }
    clone.extend(["--origin", "upstream"]);
    exec(&apps_dir, "git", &clone).map_err(OpError::Failed)?;

    // The distribution name wins over the folder name (bench/utils/app.py:243-284).
    let cloned = apps_dir.join(&repo);
    let app = project_field(&cloned, "name").ok_or_else(|| {
        OpError::Failed(
            "Could not determine the package name from pyproject.toml \
             (rbench does not read setup.cfg or setup.py)."
                .to_owned(),
        )
    })?;
    let app_dir = apps_dir.join(&app);
    if app != repo {
        fs::rename(&cloned, &app_dir).map_err(|e| failed("rename app folder", e))?;
    }

    if app != "frappe" {
        println!(
            "Ignoring dependencies of {}. To install dependencies use --resolve-deps",
            fetch.source
        );
    }
    install_app(bench, &app, fetch.verbose)?;
    sync_states(bench, Some((&app, fetch.branch)))?;
    Ok(app)
}

/// Install an app that is already in `apps/` into the bench environment:
/// its Python package (editable) and its JS packages (`bench/app.py` install_app).
pub(crate) fn install_app(bench: &Path, app: &str, verbose: bool) -> Result<(), OpError> {
    let app_dir = bench.join("apps").join(app);
    println!("Installing {app}");
    let app_path = app_dir.to_string_lossy().into_owned();
    let python = bench
        .join("env")
        .join("bin")
        .join("python")
        .to_string_lossy()
        .into_owned();
    let quiet: &[&str] = if verbose { &[] } else { &["--quiet"] };
    let installed = if use_uv() {
        let mut args = vec!["pip", "install"];
        args.extend(quiet);
        args.extend(["-e", &app_path, "--python", &python]);
        // Two spaces before --python, as bench/app.py:940 prints it.
        let shown = display_command("uv", &args).replace(" --python ", "  --python ");
        exec_shown(bench, &shown, "uv", &args)
    } else {
        let mut args = vec!["-m", "pip", "install"];
        args.extend(quiet);
        args.extend(["--upgrade", "-e", &app_path]);
        exec(bench, &python, &args)
    };
    installed.map_err(OpError::Install)?;

    if app_dir.join("package.json").is_file() {
        exec(&app_dir, "yarn", &["install", "--check-files"]).map_err(OpError::Failed)?;
    }
    Ok(())
}

/// `bench build [--app <app>]`, served by the framework helper.
pub(crate) fn build_assets(bench: &Path, app: Option<&str>) -> Result<(), OpError> {
    let python = bench.join("env").join("bin").join("python");
    let mut command = Command::new(&python);
    command
        .args(["-m", "frappe.utils.bench_helper", "frappe", "build"])
        .current_dir(bench.join("sites"))
        .env("BENCH_DEVELOPER", "1");
    if let Some(app) = app {
        command.args(["--app", app]);
    }
    println!(
        "$ bench build{}",
        app.map(|a| format!(" --app {a}")).unwrap_or_default()
    );
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(OpError::Failed(format!("bench build exited with {status}"))),
        Err(err) => Err(failed("bench build", err)),
    }
}

/// `rbench get-app [--branch B] [--skip-assets] [NAME] SOURCE`, inside a bench.
pub fn get_app(bench: &Path, args: &[String]) -> Result<(), OpError> {
    let parsed = parse(
        "get-app",
        args,
        &["--skip-assets"],
        &["--branch"],
        &[
            "--overwrite",
            "--soft-link",
            "--init-bench",
            "--resolve-deps",
            "--cache-key",
            "--compress-artifacts",
        ],
    )?;
    let source = match parsed.positional.as_slice() {
        [source] | [_, source] => source.as_str(),
        _ => {
            return Err(OpError::Usage(
                "usage: rbench get-app [--branch BRANCH] [--skip-assets] SOURCE".to_owned(),
            ))
        }
    };
    let fetch = Fetch {
        source,
        branch: parsed.values.get("--branch").map(String::as_str),
        verbose: false,
    };
    let app = fetch_app(bench, &fetch)?;
    if !parsed.flag("--skip-assets") {
        build_assets(bench, Some(&app))?;
    }
    Ok(())
}

// ----------------------------------------------------------------------- init

/// `rbench init PATH ...`. Returns the bench path once it exists, so the
/// caller can record the operation there.
pub fn init(args: &[String]) -> Result<PathBuf, OpError> {
    let parsed = parse(
        "init",
        args,
        &[
            "--skip-redis-config-generation",
            "--skip-assets",
            "--no-backups",
            "--no-procfile",
            "--verbose",
        ],
        &["--frappe-path", "--frappe-branch", "--version", "--python"],
        &[
            "--ignore-exist",
            "--apps_path",
            "--clone-from",
            "--clone-without-update",
            "--install-app",
            "--dev",
        ],
    )?;
    let [path] = parsed.positional.as_slice() else {
        return Err(OpError::Usage(
            "usage: rbench init PATH [OPTIONS]".to_owned(),
        ));
    };
    // Checked before anything is created: the reference fails half-way through instead.
    let redis_version = if parsed.flag("--skip-redis-config-generation") {
        None
    } else {
        Some(redis_version().ok_or_else(|| {
            OpError::Failed(
                "redis-server was not found, so its config files cannot be written; nothing was created.\n\
                 Install Redis, or use services that already run with: --skip-redis-config-generation"
                    .to_owned(),
            )
        })?)
    };
    if !parsed.flag("--no-backups") && read_crontab().is_err() {
        return Err(OpError::Failed(
            "the crontab command is not available, so backups cannot be scheduled; nothing was created.\n\
             Install cron, or skip the backup schedule with: --no-backups"
                .to_owned(),
        ));
    }
    let bench = std::path::absolute(path).map_err(|e| failed(path, e))?;
    if bench.exists() {
        return Err(OpError::Failed(format!(
            "Bench instance already exists at {}",
            bench.display()
        )));
    }
    let frappe_path = parsed
        .values
        .get("--frappe-path")
        .map(String::as_str)
        .unwrap_or("https://github.com/frappe/frappe.git");
    let branch = parsed
        .values
        .get("--frappe-branch")
        .or_else(|| parsed.values.get("--version"))
        .map(String::as_str);
    let python = parsed
        .values
        .get("--python")
        .map(String::as_str)
        .unwrap_or("python3");

    // Checked before anything is created; the reference checks after writing the skeleton.
    if let Some(branch) = branch {
        let cwd = std::env::current_dir().map_err(|e| failed("working directory", e))?;
        match capture(
            &cwd,
            "git",
            &["ls-remote", "--heads", "--tags", frappe_path, branch],
        ) {
            Ok(found) if found.is_empty() => {
                return Err(OpError::Failed(format!(
                    "Invalid branch or tag: {branch} for the remote {frappe_path}"
                )))
            }
            Ok(_) => {}
            Err(_) => {
                return Err(OpError::Failed(format!(
                    "Invalid frappe path: {frappe_path}"
                )))
            }
        }
    }

    for dir in bench_workspace::PATHS_IN_BENCH {
        fs::create_dir_all(bench.join(dir)).map_err(|e| failed(dir, e))?;
    }
    build_bench(&bench, &parsed, frappe_path, branch, python, redis_version).inspect_err(|_| {
        eprintln!(
            "ERROR: There was a problem while creating {}; the partial bench was left in place.",
            bench.display()
        );
    })?;
    println!("SUCCESS: Bench {path} initialized");
    Ok(bench)
}

fn build_bench(
    bench: &Path,
    parsed: &Parsed,
    frappe_path: &str,
    branch: Option<&str>,
    python: &str,
    redis_version: Option<f64>,
) -> Result<(), OpError> {
    println!("Setting Up Environment");
    if use_uv() {
        exec(bench, "uv", &["venv", "env", "--seed", "--python", python])
            .map_err(OpError::Failed)?;
    } else {
        exec(bench, python, &["-m", "venv", "env"]).map_err(OpError::Failed)?;
        let env_python = bench
            .join("env")
            .join("bin")
            .join("python")
            .to_string_lossy()
            .into_owned();
        exec(
            bench,
            &env_python,
            &["-m", "pip", "install", "--quiet", "--upgrade", "pip"],
        )
        .map_err(OpError::Failed)?;
        exec(
            bench,
            &env_python,
            &["-m", "pip", "install", "--quiet", "wheel"],
        )
        .map_err(OpError::Failed)?;
    }

    let config = default_common_config(bench);
    fs::write(
        bench.join("sites").join("common_site_config.json"),
        to_json(&config, b" "),
    )
    .map_err(|e| failed("common_site_config.json", e))?;

    if let Some(version) = redis_version {
        write_redis_configs(bench, &config, version)?;
    }
    if !parsed.flag("--no-procfile") {
        let port = config.get("webserver_port").and_then(Value::as_u64);
        let skip_watch = std::env::var("CI").is_ok_and(|value| !value.is_empty());
        fs::write(
            bench.join("Procfile"),
            procfile(
                port,
                skip_watch,
                parsed.flag("--skip-redis-config-generation"),
            ),
        )
        .map_err(|e| failed("Procfile", e))?;
    }
    fs::write(bench.join("patches.txt"), PATCHES_TXT).map_err(|e| failed("patches.txt", e))?;

    let fetch = Fetch {
        source: frappe_path,
        branch,
        verbose: parsed.flag("--verbose"),
    };
    fetch_app(bench, &fetch)?;
    if !parsed.flag("--skip-assets") {
        build_assets(bench, None)?;
    }
    if !parsed.flag("--no-backups") {
        schedule_backups(bench)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------- redis

/// `major.minor` of the installed redis-server, as the reference reads it
/// (`bench/config/redis.py` get_redis_version): the first `N.N` in the output.
pub(crate) fn redis_version() -> Option<f64> {
    let output = Command::new("redis-server")
        .arg("--version")
        .output()
        .ok()?;
    parse_redis_version(&String::from_utf8_lossy(&output.stdout))
}

fn parse_redis_version(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    let mut start = 0;
    while start < bytes.len() {
        if bytes[start].is_ascii_digit() {
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end + 1 < bytes.len() && bytes[end] == b'.' && bytes[end + 1].is_ascii_digit() {
                let mut minor = end + 1;
                while minor < bytes.len() && bytes[minor].is_ascii_digit() {
                    minor += 1;
                }
                return text[start..minor].parse().ok();
            }
            start = end;
        } else {
            start += 1;
        }
    }
    None
}

/// 5% of physical memory in MiB, at least 50 (`bench/config/redis.py` get_max_redis_memory).
fn max_redis_memory() -> u64 {
    // SAFETY: sysconf only reads system configuration values.
    let (page, pages) = unsafe {
        (
            libc::sysconf(libc::_SC_PAGESIZE),
            libc::sysconf(libc::_SC_PHYS_PAGES),
        )
    };
    let megabytes = (page.max(0) as f64) * (pages.max(0) as f64) / (1024.0 * 1024.0);
    ((megabytes * 0.05) as u64).max(50)
}

fn url_port(config: &BTreeMap<String, Value>, key: &str) -> Result<u64, OpError> {
    config
        .get(key)
        .and_then(Value::as_str)
        .and_then(|url| url.rsplit(':').next())
        .and_then(|port| port.trim_end_matches('/').parse().ok())
        .ok_or_else(|| OpError::Failed(format!("{key} in common_site_config.json has no port")))
}

/// The two config files as the reference templates render them.
fn redis_config_texts(
    config_path: &str,
    cache_port: u64,
    queue_port: u64,
    maxmemory: u64,
    version: f64,
) -> (String, String) {
    let pids = format!("{config_path}/pids");
    let mut cache = format!(
        "dbfilename redis_cache.rdb\ndir {pids}\npidfile {pids}/redis_cache.pid\nbind 127.0.0.1\n\
         port {cache_port}\nmaxmemory {maxmemory}mb\nmaxmemory-policy allkeys-lru\nappendonly no\n"
    );
    if version >= 2.2 {
        cache += "\nsave \"\"\n";
    }
    cache += "\n";
    let mut queue = format!(
        "dbfilename redis_queue.rdb\ndir {pids}\npidfile {pids}/redis_queue.pid\nbind 127.0.0.1\n\
         port {queue_port}\n"
    );
    if version >= 6.0 {
        cache += &format!("\naclfile {config_path}/redis_cache.acl\n");
        queue += &format!("\naclfile {config_path}/redis_queue.acl\n");
    }
    (cache, queue)
}

/// Write `config/redis_cache.conf`, `config/redis_queue.conf` and, for Redis 6
/// and later, the two ACL files (`bench/config/redis.py` generate_config).
pub(crate) fn write_redis_configs(
    bench: &Path,
    config: &BTreeMap<String, Value>,
    version: f64,
) -> Result<(), OpError> {
    let config_dir = bench.join("config");
    let maxmemory = config
        .get("cache_maxmemory")
        .and_then(Value::as_u64)
        .unwrap_or_else(max_redis_memory);
    let (cache, queue) = redis_config_texts(
        &config_dir.to_string_lossy(),
        url_port(config, "redis_cache")?,
        url_port(config, "redis_queue")?,
        maxmemory,
        version,
    );
    fs::write(config_dir.join("redis_queue.conf"), queue)
        .map_err(|e| failed("redis_queue.conf", e))?;
    fs::write(config_dir.join("redis_cache.conf"), cache)
        .map_err(|e| failed("redis_cache.conf", e))?;
    fs::create_dir_all(config_dir.join("pids")).map_err(|e| failed("config/pids", e))?;
    if version >= 6.0 {
        for name in ["redis_queue.acl", "redis_cache.acl"] {
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(config_dir.join(name))
                .map_err(|e| failed(name, e))?;
        }
    }
    Ok(())
}

// -------------------------------------------------------------------- backups

/// The current user's crontab; empty when there is none yet.
pub(crate) fn read_crontab() -> Result<String, String> {
    let output = Command::new("crontab")
        .arg("-l")
        .output()
        .map_err(|e| format!("crontab: {e}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let message = String::from_utf8_lossy(&output.stderr);
    if message.contains("no crontab for") {
        Ok(String::new())
    } else {
        Err(format!("crontab -l: {}", message.trim()))
    }
}

/// The crontab with the backup job added, or `None` when it is already there
/// (`bench/bench.py` BenchSetup.backups).
fn crontab_with_backup(current: &str, bench: &str, program: &str) -> Option<(String, String)> {
    let command = format!(
        "cd {bench} && {program} --verbose --site all backup >> {bench}/logs/backup.log 2>&1"
    );
    if current.contains(&command) {
        return None;
    }
    let line = format!("0 */6 * * * {command} # bench auto backups set for every 6 hours");
    let mut text = current.to_owned();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    // The reference's crontab writer puts an empty line before each job it adds.
    text.push('\n');
    text += &line;
    text.push('\n');
    Some((text, line))
}

/// Add a backup of every site, every six hours, to the user's crontab. This
/// is the one thing `init` changes outside the bench folder, so it is shown.
pub(crate) fn schedule_backups(bench: &Path) -> Result<(), OpError> {
    use std::io::Write;
    let program = std::env::current_exe().map_err(|e| failed("rbench executable", e))?;
    let current = read_crontab().map_err(OpError::Failed)?;
    let Some((text, line)) = crontab_with_backup(
        &current,
        &bench.to_string_lossy(),
        &program.to_string_lossy(),
    ) else {
        return Ok(());
    };
    let mut child = Command::new("crontab")
        .arg("-")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| failed("crontab", e))?;
    child
        .stdin
        .take()
        .expect("stdin was piped")
        .write_all(text.as_bytes())
        .map_err(|e| failed("crontab", e))?;
    let status = child.wait().map_err(|e| failed("crontab", e))?;
    if !status.success() {
        return Err(OpError::Failed(format!("crontab - ended with {status}")));
    }
    println!("Added to your crontab (remove it with `crontab -e`):\n  {line}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_workspace::testing::TempBench;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn redis_version_is_the_first_major_minor() {
        let text = "Redis server v=7.0.15 sha=00000000:0 malloc=jemalloc-5.3.0 bits=64 build=abc";
        assert_eq!(parse_redis_version(text), Some(7.0));
        assert_eq!(parse_redis_version("Redis server v=5.12.1"), Some(5.12));
        assert_eq!(parse_redis_version("no version here 7"), None);
    }

    #[test]
    fn redis_configs_follow_the_reference_templates() {
        let (cache, queue) = redis_config_texts("/b/config", 13000, 11000, 400, 7.0);
        assert!(
            cache.ends_with("appendonly no\n\nsave \"\"\n\n\naclfile /b/config/redis_cache.acl\n")
        );
        assert!(cache.contains("\nport 13000\nmaxmemory 400mb\n"));
        assert!(queue.ends_with("port 11000\n\naclfile /b/config/redis_queue.acl\n"));
        let (cache, queue) = redis_config_texts("/b/config", 13000, 11000, 400, 5.0);
        assert!(cache.ends_with("appendonly no\n\nsave \"\"\n\n"));
        assert!(queue.ends_with("port 11000\n"));
    }

    #[test]
    fn backup_job_is_added_once() {
        let (text, line) =
            crontab_with_backup("", "/home/u/b", "/home/u/.local/bin/rbench").unwrap();
        assert_eq!(
            line,
            "0 */6 * * * cd /home/u/b && /home/u/.local/bin/rbench --verbose --site all backup >> /home/u/b/logs/backup.log 2>&1 # bench auto backups set for every 6 hours"
        );
        assert_eq!(text, format!("\n{line}\n"));
        assert!(crontab_with_backup(&text, "/home/u/b", "/home/u/.local/bin/rbench").is_none());
        let (text, _) = crontab_with_backup("MAILTO=a\n", "/x", "rbench").unwrap();
        assert!(text.starts_with("MAILTO=a\n\n0 */6"));
    }

    #[test]
    fn procfile_matches_the_reference_rendering() {
        assert_eq!(
            procfile(Some(8000), false, true).replace("worker: OBJC_DISABLE_INITIALIZE_FORK_SAFETY=YES NO_PROXY=* ", "worker:  "),
            "\n\nweb: bench serve  --port 8000\n\n\nsocketio: bench socketio\n\n\nwatch: bench watch\n\n\n\
             schedule: bench schedule\n\nworker:  bench worker 1>> logs/worker.log 2>> logs/worker.error.log\n\n"
        );
        assert!(!procfile(Some(8000), true, true).contains("watch"));
        assert!(procfile(Some(8000), false, false).starts_with(
            "\nredis_cache: redis-server config/redis_cache.conf\nredis_queue: redis-server config/redis_queue.conf\n\n\nweb: bench serve"
        ));
    }

    #[test]
    fn config_is_sorted_one_space_indented_without_trailing_newline() {
        let mut config = BTreeMap::new();
        config.insert("b".to_owned(), json!(true));
        config.insert("a".to_owned(), json!(1));
        assert_eq!(to_json(&config, b" "), "{\n \"a\": 1,\n \"b\": true\n}");
    }

    #[test]
    fn ports_step_past_sibling_benches() {
        let parent = TempBench::new();
        parent.write(
            "one/sites/common_site_config.json",
            r#"{"webserver_port": 8003, "redis_cache": "redis://127.0.0.1:13002", "redis_queue": "redis://127.0.0.1:11000"}"#,
        );
        parent.write(
            "two/sites/common_site_config.json",
            r#"{"webserver_port": 8001}"#,
        );
        let ports = make_ports(&parent.path("new"));
        assert_eq!(ports["webserver_port"], 8004);
        assert_eq!(ports["socketio_port"], 9000);
        assert_eq!(ports["redis_queue"], 11001);
        assert_eq!(
            (ports["redis_cache"], ports["redis_socketio"]),
            (13003, 13003)
        );
    }

    #[test]
    fn repo_name_follows_git_clone() {
        assert_eq!(repo_name("https://github.com/frappe/erpnext"), "erpnext");
        assert_eq!(
            repo_name("https://github.com/frappe/erpnext.git"),
            "erpnext"
        );
        assert_eq!(repo_name("/mirrors/hrms/"), "hrms");
        assert_eq!(repo_name("git@github.com:frappe/crm.git"), "crm");
    }

    #[test]
    fn version_is_read_from_the_package() {
        assert_eq!(
            version_from_source("import x\n__version__ = \"16.66.0\"\n").as_deref(),
            Some("16.66.0")
        );
        assert_eq!(
            version_from_source("__version__='1.2'").as_deref(),
            Some("1.2")
        );
        assert_eq!(version_from_source("version = '1'"), None);
    }

    #[test]
    fn cpu_list_counts_ranges() {
        assert_eq!(parse_cpu_list("0-7"), Some(8));
        assert_eq!(parse_cpu_list("0,2-3"), Some(3));
        assert_eq!(parse_cpu_list(""), None);
    }

    #[test]
    fn unimplemented_and_unknown_options_are_usage_errors() {
        for bad in [args(&["x", "--dev"]), args(&["x", "--nope"]), args(&[])] {
            let err = init(&bad).unwrap_err();
            assert_eq!(err.exit_code(), 2, "{bad:?}: {err}");
        }
    }

    #[test]
    fn existing_target_is_refused_without_changes() {
        let existing = TempBench::new();
        let target = existing.root.to_string_lossy().into_owned();
        let err = init(&args(&[
            &target,
            "--skip-redis-config-generation",
            "--no-backups",
        ]))
        .unwrap_err();
        assert_eq!(err.exit_code(), 1);
        assert!(err.to_string().contains("already exists"));
    }

    #[test]
    fn apps_are_listed_with_frappe_first_and_states_recorded() {
        let bench = TempBench::new();
        for app in ["zeta", "frappe"] {
            for file in ["hooks.py", "modules.txt", "patches.txt"] {
                bench.write(&format!("apps/{app}/{app}/{file}"), "");
            }
            bench.write(
                &format!("apps/{app}/{app}/__init__.py"),
                "__version__ = \"1.0.0\"\n",
            );
        }
        bench.write("apps/not_an_app/readme.txt", "");
        sync_states(&bench.root, None).unwrap();

        assert_eq!(
            fs::read_to_string(bench.path("sites/apps.txt")).unwrap(),
            "frappe\nzeta"
        );
        let states: Value =
            serde_json::from_str(&fs::read_to_string(bench.path("sites/apps.json")).unwrap())
                .unwrap();
        assert_eq!(states["frappe"]["idx"], 1);
        assert_eq!(states["zeta"]["version"], "1.0.0");
        assert_eq!(states["frappe"]["resolution"]["commit_hash"], Value::Null);
        assert!(states.get("not_an_app").is_none());
    }
}
