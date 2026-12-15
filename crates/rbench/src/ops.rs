//! Native Bench operations: `init` and `get-app` (ENV-01, ENV-03, ENV-04).
//!
//! Behaviour follows Bench v5.31.1 (`bench/utils/system.py`, `bench/app.py`,
//! `bench/bench.py`, `bench/config/`). Deliberate differences are listed in
//! `docs/cli-differences.md`. What an app source means and the steps of
//! `get-app` are in `getapp.rs`.

use crate::getapp::{self, AppRef, Request};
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
pub const INIT_OPTIONS: [&str; 16] = [
    "--frappe-path",
    "--frappe-branch",
    "--version",
    "--python",
    "--skip-redis-config-generation",
    "--skip-assets",
    "--no-backups",
    "--no-procfile",
    "--verbose",
    "--ignore-exist",
    "--apps_path",
    "--clone-from",
    "--clone-without-update",
    "--install-app",
    "--dev",
    "--help",
];
pub const GET_APP_OPTIONS: [&str; 8] = [
    "--branch",
    "--skip-assets",
    "--overwrite",
    "--soft-link",
    "--init-bench",
    "--resolve-deps",
    "--cache-key",
    "--compress-artifacts",
];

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
pub(crate) fn exec_shown(
    cwd: &Path,
    shown: &str,
    program: &str,
    args: &[&str],
) -> Result<(), String> {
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
    sync_states_with(bench, added, &[])
}

/// `sync_states` with the apps the added one requires, as `--resolve-deps` records them.
pub(crate) fn sync_states_with(
    bench: &Path,
    added: Option<(&str, Option<&str>)>,
    required: &[String],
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
                    "required": required,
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
                    "required": required,
                    "idx": idx,
                    "version": current_version(&app_dir, app),
                }),
            );
        }
    }
    fs::write(&states_path, to_json(&states, b"    ")).map_err(|e| failed("apps.json", e))
}

// -------------------------------------------------------------------- get-app

/// Install an app that is already in `apps/` into the bench environment:
/// its Python package (editable) and its JS packages (`bench/app.py` install_app).
pub(crate) fn install_app(bench: &Path, app: &str, verbose: bool) -> Result<(), OpError> {
    install_python_package(bench, app, verbose)?;
    install_js_packages(bench, app, verbose)
}

/// `install_app` as `get-app` and `init` run it (`bench/app.py:906-964`):
/// on a developer bench the app's development packages are installed too,
/// and an app that came out of the cache keeps the JS packages it has.
pub(crate) fn install_packages(
    bench: &Path,
    app: &str,
    verbose: bool,
    using_cached: bool,
) -> Result<(), OpError> {
    install_python_package(bench, app, verbose)?;
    if developer_mode(bench) {
        install_dev_dependencies(bench, app, verbose)?;
    }
    if using_cached {
        return Ok(());
    }
    install_js_packages(bench, app, verbose)
}

fn env_python(bench: &Path) -> String {
    bench
        .join("env")
        .join("bin")
        .join("python")
        .to_string_lossy()
        .into_owned()
}

/// The app's folder with links resolved, as the reference passes it to pip (`bench/app.py:920`).
fn real_app_dir(bench: &Path, app: &str) -> PathBuf {
    let app_dir = bench.join("apps").join(app);
    fs::canonicalize(&app_dir).unwrap_or(app_dir)
}

fn install_python_package(bench: &Path, app: &str, verbose: bool) -> Result<(), OpError> {
    println!("Installing {app}");
    let app_path = real_app_dir(bench, app).to_string_lossy().into_owned();
    let python = env_python(bench);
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
    installed.map_err(OpError::Install)
}

fn install_js_packages(bench: &Path, app: &str, verbose: bool) -> Result<(), OpError> {
    let app_dir = real_app_dir(bench, app);
    if app_dir.join("package.json").is_file() {
        let mut args = vec!["install", "--check-files"];
        if verbose {
            args.push("--verbose");
        }
        exec(&app_dir, "yarn", &args).map_err(OpError::Failed)?;
    }
    Ok(())
}

fn developer_mode(bench: &Path) -> bool {
    fs::read_to_string(bench.join("sites").join("common_site_config.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|config| match config.get("developer_mode") {
            Some(Value::Bool(on)) => *on,
            Some(Value::Number(number)) => number.as_f64() != Some(0.0),
            Some(Value::String(text)) => !text.is_empty(),
            _ => false,
        })
}

/// `[tool.bench.dev-dependencies]` as pip requirements: a bare version is
/// pinned with `==`, a rule is used as it is (`bench/utils/bench.py:119-133`).
fn dev_requirements(pyproject: &toml::Table) -> Vec<String> {
    pyproject
        .get("tool")
        .and_then(|tool| tool.get("bench"))
        .and_then(|bench| bench.get("dev-dependencies"))
        .and_then(|deps| deps.as_table())
        .map(|deps| {
            deps.iter()
                .filter_map(|(package, version)| Some((package, version.as_str()?)))
                .map(|(package, version)| {
                    let operator = if version.contains('=') { "" } else { "==" };
                    format!("{package}{operator}{version}")
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `install_python_dev_dependencies` for one app (`bench/utils/bench.py:80-116`).
fn install_dev_dependencies(bench: &Path, app: &str, verbose: bool) -> Result<(), OpError> {
    let app_dir = bench.join("apps").join(app);
    let python = env_python(bench);
    let quiet: &[&str] = if verbose { &[] } else { &["--quiet"] };
    let wanted = pyproject(&app_dir)
        .map(|table| dev_requirements(&table))
        .unwrap_or_default();
    let file = app_dir.join("dev-requirements.txt");
    let file_text = file.to_string_lossy().into_owned();
    // A requirement such as `x>=1, <2` holds a space; the reference splits the line on spaces too.
    let words: Vec<&str> = wanted
        .iter()
        .flat_map(|requirement| requirement.split_whitespace())
        .collect();
    let packages: Vec<&str> = if !words.is_empty() {
        words
    } else if file.is_file() {
        vec!["-r", &file_text]
    } else {
        return Ok(());
    };
    let run = if use_uv() {
        let mut args = vec!["pip", "install"];
        args.extend(quiet);
        args.extend(&packages);
        args.extend(["--python", &python]);
        // The reference's requirement list ends in a space, so two precede --python.
        let double = if packages[0] == "-r" {
            " --python "
        } else {
            "  --python "
        };
        let shown = display_command("uv", &args).replace(" --python ", double);
        exec_shown(bench, &shown, "uv", &args)
    } else {
        let mut args = vec!["-m", "pip", "install"];
        args.extend(quiet);
        args.push("--upgrade");
        args.extend(&packages);
        exec(bench, &python, &args)
    };
    run.map_err(OpError::Failed)
}

/// `name`, or `name_1` .. `name_99`, whichever is free in `dir` (`bench/utils/__init__.py:526-533`).
pub(crate) fn available_folder_name(name: &str, dir: &Path) -> String {
    if !dir.join(name).exists() {
        return name.to_owned();
    }
    (1..100)
        .map(|n| format!("{name}_{n}"))
        .find(|candidate| !dir.join(candidate).exists())
        .unwrap_or_else(|| name.to_owned())
}

/// `bench build [--app <app>]`, served by the framework helper.
pub(crate) fn build_assets(bench: &Path, app: Option<&str>) -> Result<(), OpError> {
    build_assets_with(bench, app, false)
}

/// `build_assets` for an app that came out of the get-app cache: Frappe is
/// told so with `USING_CACHED=1` (`bench/utils/bench.py:396-405`).
pub(crate) fn build_assets_with(
    bench: &Path,
    app: Option<&str>,
    using_cached: bool,
) -> Result<(), OpError> {
    let python = bench.join("env").join("bin").join("python");
    let mut command = Command::new(&python);
    command
        .args(["-m", "frappe.utils.bench_helper", "frappe", "build"])
        .current_dir(bench.join("sites"))
        .env("BENCH_DEVELOPER", "1");
    if using_cached {
        command.env("USING_CACHED", "1");
    }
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

/// `rbench get-app [OPTIONS] [NAME] SOURCE` (`bench/commands/make.py:130-191`).
/// `bench` is the bench the command was run in, if it was run in one.
/// Returns the bench `--init-bench` created, so the caller can record the
/// operation there.
pub fn get_app(bench: Option<&Path>, args: &[String]) -> Result<Option<PathBuf>, OpError> {
    let parsed = parse(
        "get-app",
        args,
        &[
            "--skip-assets",
            "--overwrite",
            "--soft-link",
            "--init-bench",
            "--resolve-deps",
            "--compress-artifacts",
        ],
        &["--branch", "--cache-key"],
        &[],
    )?;
    // Names before the source are accepted and ignored, as in the reference.
    let Some(source) = parsed.positional.last() else {
        return Err(OpError::Usage(
            "usage: rbench get-app [OPTIONS] SOURCE".to_owned(),
        ));
    };
    let request = Request {
        source,
        branch: parsed.values.get("--branch").map(String::as_str),
        skip_assets: parsed.flag("--skip-assets"),
        verbose: false,
        overwrite: parsed.flag("--overwrite"),
        soft_link: parsed.flag("--soft-link"),
        cache_key: parsed
            .values
            .get("--cache-key")
            .map(String::as_str)
            .filter(|key| !key.is_empty()),
        compress_artifacts: parsed.flag("--compress-artifacts"),
        keep_existing: false,
    };
    let resolve_deps = parsed.flag("--resolve-deps");
    let cwd = std::env::current_dir().map_err(|e| failed("working directory", e))?;
    let base = bench.unwrap_or(&cwd);
    let app = AppRef::resolve(base, source, request.branch, request.cache_key.is_some())?;
    getapp::check(&app, &request, resolve_deps)?;
    if bench.is_none() && !parsed.flag("--init-bench") {
        return Err(OpError::Failed(format!(
            "{} is not a valid bench directory. Run with --init-bench if you'd like to create a Bench too.",
            cwd.display()
        )));
    }
    let plan = resolve_deps
        .then(|| getapp::plan_dependencies(base, &app))
        .transpose()?;

    let created = match bench {
        Some(_) => None,
        None => {
            // A new bench named after the app, with the frappe the plan asks
            // for or the app's own branch of it (bench/app.py:715-733).
            let folder = available_folder_name(&format!("{}-bench", app.repo), &cwd);
            let frappe = plan
                .iter()
                .flatten()
                .find(|planned| planned.app_name == "frappe");
            let frappe_path = frappe.map(AppRef::url);
            let frappe_branch = frappe
                .and_then(|planned| planned.tag.clone())
                .or_else(|| app.tag.clone());
            Some(create_bench(&InitOptions {
                path: &folder,
                frappe_path: frappe_path.as_deref(),
                frappe_branch: frappe_branch.as_deref(),
                python: "python3",
                ..InitOptions::default()
            })?)
        }
    };
    let target = created.as_deref().or(bench).unwrap_or(&cwd);
    getapp::get(target, &request, app, plan)?;
    Ok(created)
}

// ----------------------------------------------------------------------- init

/// What `init` was asked for (`bench/commands/make.py:5-64`).
#[derive(Debug, Default)]
pub(crate) struct InitOptions<'a> {
    pub(crate) path: &'a str,
    pub(crate) frappe_path: Option<&'a str>,
    pub(crate) frappe_branch: Option<&'a str>,
    pub(crate) python: &'a str,
    pub(crate) apps_path: Option<&'a str>,
    pub(crate) clone_from: Option<&'a str>,
    pub(crate) clone_without_update: bool,
    pub(crate) install_app: Option<&'a str>,
    pub(crate) ignore_exist: bool,
    pub(crate) dev: bool,
    pub(crate) no_procfile: bool,
    pub(crate) no_backups: bool,
    pub(crate) skip_redis: bool,
    pub(crate) skip_assets: bool,
    pub(crate) verbose: bool,
}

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
            "--ignore-exist",
            "--clone-without-update",
            "--dev",
        ],
        &[
            "--frappe-path",
            "--frappe-branch",
            "--version",
            "--python",
            "--apps_path",
            "--clone-from",
            "--install-app",
        ],
        &[],
    )?;
    let [path] = parsed.positional.as_slice() else {
        return Err(OpError::Usage(
            "usage: rbench init PATH [OPTIONS]".to_owned(),
        ));
    };
    let value = |name: &str| parsed.values.get(name).map(String::as_str);
    let bench = create_bench(&InitOptions {
        path,
        frappe_path: value("--frappe-path"),
        frappe_branch: value("--frappe-branch").or_else(|| value("--version")),
        python: value("--python").unwrap_or("python3"),
        apps_path: value("--apps_path"),
        clone_from: value("--clone-from"),
        clone_without_update: parsed.flag("--clone-without-update"),
        install_app: value("--install-app"),
        ignore_exist: parsed.flag("--ignore-exist"),
        dev: parsed.flag("--dev"),
        no_procfile: parsed.flag("--no-procfile"),
        no_backups: parsed.flag("--no-backups"),
        skip_redis: parsed.flag("--skip-redis-config-generation"),
        skip_assets: parsed.flag("--skip-assets"),
        verbose: parsed.flag("--verbose"),
    })?;
    println!("SUCCESS: Bench {path} initialized");
    Ok(bench)
}

/// An app in the file `--apps_path` names (`bench/app.py:1071-1090`).
struct ListedApp {
    url: String,
    branch: Option<String>,
}

/// The list behind `--apps_path`: a JSON file, or a URL of one, holding
/// `[{"url": ..., "branch": ...}, ...]`.
fn read_apps_list(path: &str) -> Result<Vec<ListedApp>, OpError> {
    let text = if path.starts_with("http") {
        getapp::http_text(path).map_err(OpError::Failed)?
    } else {
        fs::read_to_string(path).map_err(|e| failed(path, e))?
    };
    let unusable = |why: &str| OpError::Failed(format!("{path}: {why}"));
    let list: Value = serde_json::from_str(&text).map_err(|e| unusable(&e.to_string()))?;
    let Some(items) = list.as_array() else {
        return Err(unusable("expected a list of apps"));
    };
    items
        .iter()
        .map(|item| {
            Ok(ListedApp {
                url: item
                    .get("url")
                    .and_then(Value::as_str)
                    .ok_or_else(|| unusable("every app needs a \"url\""))?
                    .to_owned(),
                branch: item
                    .get("branch")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            })
        })
        .collect()
}

/// The reference's `init` (`bench/utils/system.py:23-115`), with every check
/// that can be made up front made before anything is created.
pub(crate) fn create_bench(options: &InitOptions<'_>) -> Result<PathBuf, OpError> {
    let path = options.path;
    let nothing = "nothing was created";
    // The reference fails half-way through instead.
    let redis_version = if options.skip_redis {
        None
    } else {
        Some(redis_version().ok_or_else(|| {
            OpError::Failed(format!(
                "redis-server was not found, so its config files cannot be written; {nothing}.\n\
                 Install Redis, or use services that already run with: --skip-redis-config-generation"
            ))
        })?)
    };
    if !options.no_backups && read_crontab().is_err() {
        return Err(OpError::Failed(format!(
            "the crontab command is not available, so backups cannot be scheduled; {nothing}.\n\
             Install cron, or skip the backup schedule with: --no-backups"
        )));
    }
    let bench = std::path::absolute(path).map_err(|e| failed(path, e))?;
    if bench.exists() && !options.ignore_exist {
        return Err(OpError::Failed(format!(
            "Bench instance already exists at {}",
            bench.display()
        )));
    }
    if bench.exists() && !bench.is_dir() {
        return Err(OpError::Failed(format!(
            "{} exists and is not a folder; {nothing}.",
            bench.display()
        )));
    }
    let listed = options.apps_path.map(read_apps_list).transpose()?;
    let clone_from = options
        .clone_from
        .map(|source| std::path::absolute(source).map_err(|e| failed(source, e)))
        .transpose()?;
    if let Some(source) = &clone_from {
        if !source.join("apps").is_dir() || !source.join("sites").join("apps.txt").is_file() {
            return Err(OpError::Failed(format!(
                "{} has no apps folder or no sites/apps.txt, so there is nothing to copy; {nothing}.",
                source.display()
            )));
        }
    }
    let frappe_path = options
        .frappe_path
        .unwrap_or("https://github.com/frappe/frappe.git");
    let frappe_kept = options.ignore_exist && bench.join("apps").join("frappe").exists();

    // The reference checks the branch after writing the skeleton.
    if let (Some(branch), None, false) = (options.frappe_branch, &clone_from, frappe_kept) {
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
    let sources = Sources {
        frappe_path,
        listed: listed.unwrap_or_default(),
        clone_from,
    };
    build_bench(&bench, options, &sources, redis_version).inspect_err(|_| {
        eprintln!(
            "ERROR: There was a problem while creating {}; the partial bench was left in place.",
            bench.display()
        );
    })?;
    Ok(bench)
}

struct Sources<'a> {
    frappe_path: &'a str,
    listed: Vec<ListedApp>,
    clone_from: Option<PathBuf>,
}

/// `sites/common_site_config.json` for a new bench, or for one that is
/// already there (`bench/config/common_site_config.py:21-30`): the defaults
/// replace what the file has, ports and Redis addresses are only filled in.
fn bench_config(bench: &Path, dev: bool) -> BTreeMap<String, Value> {
    let mut config: BTreeMap<String, Value> =
        fs::read_to_string(bench.join("sites").join("common_site_config.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
    for (key, value) in default_common_config(bench) {
        let filled_only = PORT_KEYS.iter().any(|(port_key, _)| *port_key == key);
        if !(filled_only && config.contains_key(&key)) {
            config.insert(key, value);
        }
    }
    if dev {
        config.insert("developer_mode".to_owned(), json!(1));
    }
    config
}

fn build_bench(
    bench: &Path,
    options: &InitOptions<'_>,
    sources: &Sources<'_>,
    redis_version: Option<f64>,
) -> Result<(), OpError> {
    println!("Setting Up Environment");
    let env_python = env_python(bench);
    if !Path::new(&env_python).exists() {
        if use_uv() {
            exec(
                bench,
                "uv",
                &["venv", "env", "--seed", "--python", options.python],
            )
            .map_err(OpError::Failed)?;
        } else {
            exec(bench, options.python, &["-m", "venv", "env"]).map_err(OpError::Failed)?;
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
    }
    // A frappe that is already there (--ignore-exist) goes into the environment
    // again (bench/bench.py:379-400).
    let frappe = bench.join("apps").join("frappe");
    if frappe.exists() {
        let frappe = frappe.to_string_lossy().into_owned();
        let installed = if use_uv() {
            exec(
                bench,
                "uv",
                &[
                    "pip",
                    "install",
                    "--quiet",
                    "-e",
                    &frappe,
                    "--python",
                    &env_python,
                ],
            )
        } else {
            exec(
                bench,
                &env_python,
                &[
                    "-m",
                    "pip",
                    "install",
                    "--quiet",
                    "--upgrade",
                    "-e",
                    &frappe,
                ],
            )
        };
        installed.map_err(OpError::Install)?;
    }

    let config = bench_config(bench, options.dev);
    fs::write(
        bench.join("sites").join("common_site_config.json"),
        to_json(&config, b" "),
    )
    .map_err(|e| failed("common_site_config.json", e))?;

    if let Some(version) = redis_version {
        write_redis_configs(bench, &config, version)?;
    }
    if !options.no_procfile {
        let port = config.get("webserver_port").and_then(Value::as_u64);
        let skip_watch = std::env::var("CI").is_ok_and(|value| !value.is_empty());
        fs::write(
            bench.join("Procfile"),
            procfile(port, skip_watch, options.skip_redis),
        )
        .map_err(|e| failed("Procfile", e))?;
    }
    fs::write(bench.join("patches.txt"), PATCHES_TXT).map_err(|e| failed("patches.txt", e))?;

    let fetch = |source: &str, branch: Option<&str>, verbose: bool| -> Result<(), OpError> {
        let request = Request {
            source,
            branch,
            skip_assets: true,
            verbose,
            keep_existing: options.ignore_exist,
            ..Request::default()
        };
        let app = AppRef::resolve(bench, source, branch, false)?;
        getapp::check(&app, &request, false)?;
        getapp::get(bench, &request, app, None)
    };
    match &sources.clone_from {
        Some(source) => getapp::copy_apps_from(bench, source, !options.clone_without_update)?,
        None => {
            fetch(sources.frappe_path, options.frappe_branch, options.verbose)?;
            for listed in &sources.listed {
                fetch(&listed.url, listed.branch.as_deref(), false)?;
            }
        }
    }
    // The app gets the branch asked for frappe (bench/utils/system.py:101-109).
    if let Some(source) = options.install_app {
        fetch(source, options.frappe_branch, options.verbose)?;
    }
    if !options.skip_assets {
        build_assets(bench, None)?;
    }
    if !options.no_backups {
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
    fn unknown_options_are_usage_errors() {
        for bad in [
            args(&["x", "--nope"]),
            args(&["x", "--cache-key"]),
            args(&[]),
        ] {
            let err = init(&bad).unwrap_err();
            assert_eq!(err.exit_code(), 2, "{bad:?}: {err}");
        }
        let bench = TempBench::new();
        for bad in [args(&["--nope", "x"]), args(&["--branch"]), args(&[])] {
            let err = get_app(Some(&bench.root), &bad).unwrap_err();
            assert_eq!(err.exit_code(), 2, "{bad:?}: {err}");
        }
    }

    #[test]
    fn init_refuses_before_creating_anything() {
        let scratch = TempBench::new();
        let target = scratch.path("new-bench");
        let target_text = target.to_string_lossy().into_owned();
        let quiet = ["--skip-redis-config-generation", "--no-backups"];
        // A list of apps that cannot be read.
        let missing = scratch.path("missing.json").to_string_lossy().into_owned();
        let mut list = args(&[&target_text, "--apps_path", &missing]);
        list.extend(args(&quiet));
        assert_eq!(init(&list).unwrap_err().exit_code(), 1);
        scratch.write("apps.json", r#"[{"branch": "main"}]"#);
        let no_url = scratch.path("apps.json").to_string_lossy().into_owned();
        let mut list = args(&[&target_text, "--apps_path", &no_url]);
        list.extend(args(&quiet));
        assert!(init(&list).unwrap_err().to_string().contains("\"url\""));
        // A folder to copy from that is not a bench.
        let not_a_bench = scratch.path("logs").to_string_lossy().into_owned();
        let mut copy = args(&[&target_text, "--clone-from", &not_a_bench]);
        copy.extend(args(&quiet));
        assert!(init(&copy)
            .unwrap_err()
            .to_string()
            .contains("nothing to copy"));
        // --ignore-exist accepts a folder, not a file.
        scratch.write("a-file", "");
        let file = scratch.path("a-file").to_string_lossy().into_owned();
        let mut existing = args(&[&file, "--ignore-exist"]);
        existing.extend(args(&quiet));
        assert!(init(&existing)
            .unwrap_err()
            .to_string()
            .contains("not a folder"));
        assert!(!target.exists());
    }

    #[test]
    fn get_app_refuses_before_changing_anything() {
        let bench = TempBench::new();
        bench.write("apps/demo/.git/HEAD", "");
        let demo = bench.path("apps/demo").to_string_lossy().into_owned();
        // The app is there and --overwrite was not given.
        let err =
            get_app(Some(&bench.root), &args(&["https://example.com/acme/demo"])).unwrap_err();
        assert_eq!(err.exit_code(), 1);
        assert!(err.to_string().contains("--overwrite"), "{err}");
        // Overwriting an app from its own folder would leave nothing to fetch.
        let err = get_app(Some(&bench.root), &args(&["--overwrite", &demo])).unwrap_err();
        assert!(err.to_string().contains("own folder"), "{err}");
        assert!(bench.path("apps/demo/.git/HEAD").is_file());
        assert!(!bench.path("archived").exists());
        // Outside a bench, without --init-bench.
        let outside = TempBench::new();
        let previous = std::env::current_dir().unwrap();
        std::env::set_current_dir(outside.path("logs")).unwrap();
        let err = get_app(None, &args(&["https://example.com/acme/demo"])).unwrap_err();
        std::env::set_current_dir(previous).unwrap();
        assert_eq!(err.exit_code(), 1);
        assert!(err.to_string().contains("--init-bench"), "{err}");
    }

    #[test]
    fn an_existing_config_keeps_its_ports_and_gets_the_defaults() {
        let bench = TempBench::new();
        bench.write(
            "sites/common_site_config.json",
            r#"{"webserver_port": 8123, "redis_cache": "redis://cache:6379", "live_reload": false, "mine": 1}"#,
        );
        let config = bench_config(&bench.root, true);
        assert_eq!(config["webserver_port"], 8123);
        assert_eq!(config["redis_cache"], "redis://cache:6379");
        assert_eq!(config["live_reload"], true);
        assert_eq!(config["mine"], 1);
        assert_eq!(config["developer_mode"], 1);
        assert!(config.contains_key("socketio_port"));
        let fresh = TempBench::new();
        assert!(!bench_config(&fresh.root, false).contains_key("developer_mode"));
    }

    #[test]
    fn development_packages_are_pinned_unless_they_carry_a_rule() {
        let table: toml::Table = "[tool.bench.dev-dependencies]\ncoverage = \"~=7.10.0\"\nresponses = \"==0.23.1\"\niniconfig = \"2.0.0\"\n"
            .parse()
            .unwrap();
        assert_eq!(
            dev_requirements(&table),
            ["coverage~=7.10.0", "responses==0.23.1", "iniconfig==2.0.0"]
        );
        assert!(dev_requirements(&toml::Table::new()).is_empty());
    }

    #[test]
    fn a_free_folder_name_gets_a_number_when_taken() {
        let bench = TempBench::new();
        assert_eq!(available_folder_name("x-bench", &bench.root), "x-bench");
        assert_eq!(available_folder_name("apps", &bench.root), "apps_1");
        fs::create_dir(bench.path("apps_1")).unwrap();
        assert_eq!(available_folder_name("apps", &bench.root), "apps_2");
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
