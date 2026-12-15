//! `rbench setup ...`: generate the production configuration of a bench.
//!
//! The supervisor and nginx files are rendered from the reference's own
//! templates (`templates/`, copied unmodified from Bench), so the text is what
//! stock Bench writes. What differs is everything that needs root: rbench
//! never calls sudo, so `setup production` writes the files and prints the
//! commands that finish the job.

use crate::ops::{self, failed, OpError};
use bench_workspace::Workspace;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const SUPERVISOR_TEMPLATE: &str = include_str!("../templates/supervisor.conf");
const NGINX_TEMPLATE: &str = include_str!("../templates/nginx.conf");
const ERROR_PAGE_502: &str = include_str!("../templates/502.html");

pub const SETUP_COMMANDS: [&str; 11] = [
    "supervisor",
    "nginx",
    "production",
    "redis",
    "backups",
    "procfile",
    "config",
    "requirements",
    "add-domain",
    "remove-domain",
    "sync-domains",
];
/// Subcommands of the reference's `bench setup` that rbench does not have.
const NOT_IMPLEMENTED: [&str; 10] = [
    "sudoers",
    "reload-nginx",
    "fonts",
    "env",
    "firewall",
    "ssh-port",
    "lets-encrypt",
    "wildcard-ssl",
    "socketio",
    "manager",
];
// `role`, `fail2ban` and `systemd` are refused the same way; kept apart only to keep the list readable.
const NOT_IMPLEMENTED_SYSTEM: [&str; 3] = ["role", "fail2ban", "systemd"];

pub fn setup(workspace: &Workspace, args: &[String]) -> Result<(), OpError> {
    let Some((command, rest)) = args.split_first() else {
        return Err(OpError::Usage(format!(
            "usage: rbench setup COMMAND. Commands: {}.",
            SETUP_COMMANDS.join(", ")
        )));
    };
    let bench = workspace.root();
    match command.as_str() {
        "supervisor" => {
            let parsed = ops::parse(
                "setup supervisor",
                rest,
                &["--yes", "--skip-redis", "--skip-supervisord"],
                &["--user"],
                &[],
            )?;
            no_positionals("setup supervisor", &parsed.positional)?;
            let user = parsed.values.get("--user").cloned();
            write_supervisor(
                workspace,
                user,
                parsed.flag("--yes"),
                parsed.flag("--skip-redis"),
            )
        }
        "nginx" => {
            let parsed = ops::parse(
                "setup nginx",
                rest,
                &["--yes"],
                &["--logging", "--log_format"],
                &[],
            )?;
            no_positionals("setup nginx", &parsed.positional)?;
            let level = parsed
                .values
                .get("--logging")
                .map_or("combined", String::as_str);
            if !["none", "site", "combined"].contains(&level) {
                return Err(OpError::Usage(format!(
                    "--logging must be none, site or combined, not {level}. Nothing was run."
                )));
            }
            let format = parsed
                .values
                .get("--log_format")
                .map_or("main", String::as_str);
            let logging = (level != "none").then(|| Logging {
                level: level.to_owned(),
                log_format: if format == "none" { "" } else { format }.to_owned(),
            });
            write_nginx(workspace, parsed.flag("--yes"), logging)
        }
        "production" => {
            let parsed = ops::parse("setup production", rest, &["--yes"], &[], &[])?;
            let [user] = parsed.positional.as_slice() else {
                return Err(OpError::Usage(
                    "usage: rbench setup production USER [--yes]".to_owned(),
                ));
            };
            production(workspace, user, parsed.flag("--yes"))
        }
        "redis" => {
            ops::parse("setup redis", rest, &[], &[], &[])?;
            let version = ops::redis_version().ok_or_else(|| {
                OpError::Failed("redis-server was not found; nothing was written.".to_owned())
            })?;
            let config = sorted(&common_config(workspace)?);
            ops::write_redis_configs(bench, &config, version)
        }
        "backups" => {
            ops::parse("setup backups", rest, &[], &[], &[])?;
            ops::schedule_backups(bench)
        }
        "procfile" => {
            let parsed = ops::parse("setup procfile", rest, &["--yes"], &[], &[])?;
            no_positionals("setup procfile", &parsed.positional)?;
            write_procfile(workspace, parsed.flag("--yes"))
        }
        "config" => {
            let parsed = ops::parse("setup config", rest, &[], &[], &[])?;
            no_positionals("setup config", &parsed.positional)?;
            fill_common_config(bench)
        }
        "requirements" => {
            let parsed = ops::parse(
                "setup requirements",
                rest,
                &["--node", "--python", "--dev"],
                &[],
                &[],
            )?;
            if parsed.flag("--dev") {
                return Err(OpError::Usage(
                    "setup requirements --dev is not implemented by rbench yet; nothing was run."
                        .to_owned(),
                ));
            }
            let (node, python) = (parsed.flag("--node"), parsed.flag("--python"));
            // Neither flag, or both, means both kinds.
            requirements(
                workspace,
                &parsed.positional,
                python || !node,
                node || !python,
            )
        }
        "add-domain" | "remove-domain" | "sync-domains" => domains(workspace, command, rest),
        other if NOT_IMPLEMENTED.contains(&other) || NOT_IMPLEMENTED_SYSTEM.contains(&other) => {
            Err(OpError::Usage(format!(
                "`setup {other}` is not implemented by rbench yet; nothing was run."
            )))
        }
        other => {
            let hint = crate::dispatch::suggest(other, SETUP_COMMANDS.iter().copied())
                .map(|close| format!(" Did you mean {close}?"))
                .unwrap_or_default();
            Err(OpError::Usage(format!(
                "no such setup command: {other}.{hint} Nothing was run."
            )))
        }
    }
}

/// `bench setup procfile` (`bench:bench/config/procfile.py`). The reference
/// asks before replacing a Procfile; rbench keeps it unless `--yes`.
fn write_procfile(workspace: &Workspace, yes: bool) -> Result<(), OpError> {
    let path = workspace.root().join("Procfile");
    may_write(&path, yes, "Procfile")?;
    let port = common_config(workspace)?
        .get("webserver_port")
        .and_then(Value::as_u64);
    // The file watcher is left out under CI, as in the reference.
    let skip_watch = std::env::var_os("CI").is_some_and(|value| !value.is_empty());
    fs::write(&path, ops::procfile(port, skip_watch, false)).map_err(|e| failed(path.display(), e))
}

/// `bench setup config` (`bench:bench/config/common_site_config.py:20-29`):
/// the default settings are written over the current ones; ports and Redis
/// addresses are only filled in where missing; every other key is kept.
fn fill_common_config(bench: &Path) -> Result<(), OpError> {
    let pids = bench.join("config").join("pids");
    fs::create_dir_all(&pids).map_err(|e| failed(pids.display(), e))?;
    let keep_existing = [
        "redis_cache",
        "redis_queue",
        "redis_socketio",
        "webserver_port",
        "socketio_port",
        "file_watcher_port",
    ];
    let path = bench.join("sites").join("common_site_config.json");
    let _lock = crate::cfglock::common(bench).map_err(OpError::Failed)?;
    let mut config: BTreeMap<String, Value> = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| failed(path.display(), e))?,
        Err(_) => BTreeMap::new(),
    };
    for (key, value) in ops::default_common_config(bench) {
        if !(keep_existing.contains(&key.as_str()) && config.contains_key(&key)) {
            config.insert(key, value);
        }
    }
    for value in config.values_mut() {
        sort_keys(value);
    }
    if path.exists() {
        crate::cfglock::write(&path, &ops::to_json(&config, b" ")).map_err(OpError::Failed)
    } else {
        fs::write(&path, ops::to_json(&config, b" ")).map_err(|e| failed(path.display(), e))
    }
}

/// `bench setup requirements [--python] [--node] [APPS]`
/// (`bench:bench/bench.py:494-551`). Every named app is checked before
/// anything is installed.
fn requirements(
    workspace: &Workspace,
    apps: &[String],
    python: bool,
    node: bool,
) -> Result<(), OpError> {
    let bench = workspace.root();
    let known = ops::list_apps(bench);
    let apps: Vec<String> = if apps.is_empty() {
        known
    } else {
        for app in apps {
            if !known.contains(app) {
                let hint = crate::dispatch::suggest(app, known.iter().map(String::as_str))
                    .map(|close| format!(" Did you mean {close}?"))
                    .unwrap_or_default();
                return Err(OpError::Failed(format!(
                    "No app named {app}.{hint} Nothing was installed."
                )));
            }
        }
        apps.to_vec()
    };
    let interpreter = workspace.python().to_string_lossy().into_owned();
    if python {
        for app in &apps {
            let dir = bench.join("apps").join(app);
            let path = dir.to_string_lossy().into_owned();
            println!("\nInstalling python dependencies for {app}");
            let installed = if ops::use_uv() {
                // Only the app itself is upgraded, as in the reference (frappe/bench#1683).
                let package = ops::project_field(&dir, "name").unwrap_or_else(|| app.clone());
                ops::exec(
                    bench,
                    "uv",
                    &[
                        "pip",
                        "install",
                        "--quiet",
                        "--upgrade-package",
                        &package,
                        "-e",
                        &path,
                        "--python",
                        &interpreter,
                    ],
                )
            } else {
                ops::exec(
                    bench,
                    &interpreter,
                    &["-m", "pip", "install", "--quiet", "--upgrade", "-e", &path],
                )
            };
            installed.map_err(OpError::Install)?;
        }
    }
    if node {
        println!("Updating node packages...");
        for app in &apps {
            let dir = bench.join("apps").join(app);
            if dir.join("package.json").is_file() {
                println!("\nInstalling node dependencies for {app}");
                ops::exec(&dir, "yarn", &["install", "--check-files"]).map_err(OpError::Failed)?;
            }
        }
    }
    Ok(())
}

fn domain_name(entry: &Value) -> Option<&str> {
    entry
        .as_str()
        .or_else(|| entry.get("domain").and_then(Value::as_str))
}

/// `bench setup add-domain|remove-domain|sync-domains`
/// (`bench:bench/config/site_config.py:66-113`). The reference asks for the
/// site at a prompt when `--site` is missing; rbench requires the option.
/// As in the reference, nginx.conf is not regenerated.
fn domains(workspace: &Workspace, command: &str, args: &[String]) -> Result<(), OpError> {
    let name = format!("setup {command}");
    let usage = match command {
        "add-domain" => {
            "usage: rbench setup add-domain DOMAIN --site SITE [--ssl-certificate PATH --ssl-certificate-key PATH]"
        }
        "remove-domain" => "usage: rbench setup remove-domain DOMAIN --site SITE",
        _ => "usage: rbench setup sync-domains --site SITE [--domain DOMAIN ...]",
    };
    let refuse = || OpError::Usage(format!("{usage}. Nothing was changed."));
    // `--domain` may be given several times, which the shared parser does not keep.
    let mut wanted: Vec<String> = Vec::new();
    let mut rest: Vec<String> = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if command == "sync-domains" && arg == "--domain" {
            wanted.push(iter.next().ok_or_else(refuse)?.clone());
        } else {
            rest.push(arg.clone());
        }
    }
    let parsed = ops::parse(
        &name,
        &rest,
        &[],
        &["--site", "--ssl-certificate", "--ssl-certificate-key"],
        &[],
    )?;
    let site = parsed.values.get("--site").ok_or_else(refuse)?;
    let domain = match (command, parsed.positional.as_slice()) {
        ("sync-domains", []) => None,
        ("add-domain" | "remove-domain", [domain]) => Some(domain.clone()),
        _ => return Err(refuse()),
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
    let _lock = crate::cfglock::site(bench, site).map_err(OpError::Failed)?;
    let text = fs::read_to_string(&path).map_err(|e| failed(path.display(), e))?;
    let mut config: Map<String, Value> =
        serde_json::from_str(&text).map_err(|e| failed(path.display(), e))?;
    let mut current: Vec<Value> = config
        .get("domains")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    match (command, domain) {
        ("add-domain", Some(domain)) => {
            if current.iter().any(|d| domain_name(d) == Some(&domain)) {
                println!("Domain {domain} already exists");
                return Ok(());
            }
            let pair = (
                parsed.values.get("--ssl-certificate"),
                parsed.values.get("--ssl-certificate-key"),
            );
            current.push(match pair {
                (Some(certificate), Some(key)) => serde_json::json!({
                    "domain": domain,
                    "ssl_certificate": certificate,
                    "ssl_certificate_key": key,
                }),
                _ => Value::String(domain),
            });
        }
        ("remove-domain", Some(domain)) => {
            if let Some(index) = current.iter().position(|d| domain_name(d) == Some(&domain)) {
                current.remove(index);
            }
        }
        _ => {
            // Changed when the set of names differs, or an existing entry carries
            // certificate paths the new plain name does not.
            let mut have: Vec<&str> = current.iter().filter_map(domain_name).collect();
            let mut want: Vec<&str> = wanted.iter().map(String::as_str).collect();
            have.sort_unstable();
            have.dedup();
            want.sort_unstable();
            want.dedup();
            let changed = have != want || current.iter().any(Value::is_object);
            if !changed {
                // The reference exits 1 when nothing changed.
                return Err(OpError::Failed(
                    "The domains are already as given; nothing was changed.".to_owned(),
                ));
            }
            current = wanted.into_iter().map(Value::String).collect();
        }
    }
    config.insert("domains".to_owned(), Value::Array(current));
    crate::cfglock::write(&path, &ops::to_json(&config, b" ")).map_err(OpError::Failed)
}

fn no_positionals(command: &str, positional: &[String]) -> Result<(), OpError> {
    match positional.first() {
        Some(extra) => Err(OpError::Usage(format!(
            "{command} takes no argument: {extra}. Nothing was run."
        ))),
        None => Ok(()),
    }
}

fn common_config(workspace: &Workspace) -> Result<Map<String, Value>, OpError> {
    workspace
        .common_config()
        .map_err(|e| OpError::Failed(e.to_string()))
}

fn sorted(config: &Map<String, Value>) -> BTreeMap<String, Value> {
    config
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// `bench.config.common_site_config.update_config`: merge and rewrite the
/// file with sorted keys and one space of indentation.
fn update_common_config(bench: &Path, changes: &[(&str, Value)]) -> Result<(), OpError> {
    let path = bench.join("sites").join("common_site_config.json");
    let _lock = crate::cfglock::common(bench).map_err(OpError::Failed)?;
    let mut config: BTreeMap<String, Value> = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| failed(path.display(), e))?,
        Err(_) => BTreeMap::new(),
    };
    for (key, value) in changes {
        config.insert((*key).to_owned(), value.clone());
    }
    // json.dump(sort_keys=True) sorts nested objects as well.
    for value in config.values_mut() {
        sort_keys(value);
    }
    crate::cfglock::write(&path, &ops::to_json(&config, b" ")).map_err(OpError::Failed)
}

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

fn which(program: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join(program))
        .find(|candidate| candidate.is_file())
}

fn bench_name(bench: &Path) -> String {
    bench
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn render(name: &str, source: &str, context: &Value) -> Result<String, OpError> {
    let mut env = minijinja::Environment::new();
    env.set_unknown_method_callback(minijinja_contrib::pycompat::unknown_method_callback);
    env.add_template(name, source)
        .map_err(|e| OpError::Failed(format!("template {name}: {e}")))?;
    env.get_template(name)
        .and_then(|template| template.render(minijinja::Value::from_serialize(context)))
        .map_err(|e| OpError::Failed(format!("template {name}: {e:#}")))
}

/// An existing file is only replaced with `--yes`; the reference asks at a prompt.
fn may_write(path: &Path, yes: bool, name: &str) -> Result<(), OpError> {
    if !yes && path.exists() {
        return Err(OpError::Failed(format!(
            "{name} already exists and this would overwrite it; nothing was written.\n\
             Replace it on purpose with: --yes"
        )));
    }
    Ok(())
}

// ----------------------------------------------------------------- supervisor

/// The values the reference passes to its supervisor template
/// (`bench/config/supervisor.py` generate_supervisor_config).
#[allow(clippy::too_many_arguments)]
fn supervisor_context(
    bench: &Path,
    config: &Map<String, Value>,
    user: &str,
    program: &str,
    redis_server: Option<&str>,
    socketio_enabled: bool,
    multi_queue: bool,
    cpus: u64,
    skip_redis: bool,
) -> Value {
    let dir = bench.to_string_lossy();
    let workers = config
        .get("gunicorn_workers")
        .cloned()
        .unwrap_or_else(|| json!(cpus * 2 + 1));
    let worker_count = workers.as_u64().unwrap_or(0);
    let max_requests = config
        .get("gunicorn_max_requests")
        .and_then(Value::as_u64)
        .unwrap_or(if worker_count <= 1 { 0 } else { 5000 });
    let background = match config.get("background_workers") {
        Some(value) if value.as_u64().is_some_and(|n| n > 0) => value.clone(),
        _ => json!(1),
    };
    json!({
        "bench_dir": dir,
        "sites_dir": format!("{dir}/sites"),
        "user": user,
        "http_timeout": config.get("http_timeout").cloned().unwrap_or(json!(120)),
        "redis_server": redis_server,
        "socketio_enabled": socketio_enabled,
        "redis_cache_config": format!("{dir}/config/redis_cache.conf"),
        "redis_queue_config": format!("{dir}/config/redis_queue.conf"),
        "webserver_port": config.get("webserver_port").cloned().unwrap_or(json!(8000)),
        "gunicorn_workers": workers,
        "gunicorn_max_requests": max_requests,
        "gunicorn_max_requests_jitter": max_requests / 10,
        "bench_name": bench_name(bench),
        "background_workers": background,
        "bench_cmd": program,
        "skip_redis": skip_redis,
        "workers": config.get("workers").cloned().unwrap_or(json!({})),
        "multi_queue_consumption": multi_queue,
        "supervisor_startretries": 10,
    })
}

/// Frappe newer than 14.18.0 lets one worker consume several queues
/// (`bench/config/supervisor.py` can_enable_multi_queue_consumption).
fn multi_queue_consumption(bench: &Path) -> bool {
    let Some(version) = ops::current_version(&bench.join("apps").join("frappe"), "frappe") else {
        return false;
    };
    let mut parts = version
        .split(['.', '-', '+'])
        .map(|part| part.parse::<u64>().ok());
    match (
        parts.next().flatten(),
        parts.next().flatten(),
        parts.next().flatten(),
    ) {
        (Some(major), Some(minor), Some(patch)) => (major, minor, patch) > (14, 18, 0),
        _ => false,
    }
}

fn write_supervisor(
    workspace: &Workspace,
    user: Option<String>,
    yes: bool,
    skip_redis: bool,
) -> Result<(), OpError> {
    let bench = workspace.root();
    let path = bench.join("config").join("supervisor.conf");
    may_write(&path, yes, "supervisor.conf")?;
    let config = common_config(workspace)?;
    let redis_server = which("redis-server");
    if !skip_redis && redis_server.is_none() {
        return Err(OpError::Failed(
            "redis-server was not found, so the Redis programs cannot be written; nothing was written.\n\
             Install Redis, or leave Redis out with: --skip-redis"
                .to_owned(),
        ));
    }
    let program = std::env::current_exe().map_err(|e| failed("rbench executable", e))?;
    let node = which("node").or_else(|| which("nodejs")).is_some();
    let python_socketio = config.get("socketio_backend").and_then(Value::as_str) == Some("python");
    let context = supervisor_context(
        bench,
        &config,
        &user.unwrap_or_else(ops::current_user),
        &program.to_string_lossy(),
        redis_server
            .as_deref()
            .map(|p| p.to_str().unwrap_or_default()),
        python_socketio || node,
        multi_queue_consumption(bench),
        ops::cpu_count(),
        skip_redis,
    );
    let text = render("supervisor.conf", SUPERVISOR_TEMPLATE, &context)?;
    fs::write(&path, text).map_err(|e| failed(path.display(), e))?;

    let mut changes = vec![
        ("restart_supervisor_on_update", json!(true)),
        ("restart_systemd_on_update", json!(false)),
    ];
    // The reference keeps redis_socketio equal to redis_cache.
    if let (Some(socketio), Some(cache)) = (config.get("redis_socketio"), config.get("redis_cache"))
    {
        if socketio != cache {
            changes.push(("redis_socketio", cache.clone()));
        }
    }
    update_common_config(bench, &changes)
}

// ---------------------------------------------------------------------- nginx

struct Logging {
    level: String,
    log_format: String,
}

/// Sites and their nginx settings, in the order the reference lists them
/// (`bench/config/nginx.py` get_sites_with_config).
fn sites_with_config(
    bench: &Path,
    config: &Map<String, Value>,
    messages: &mut Vec<String>,
) -> Result<Vec<Map<String, Value>>, OpError> {
    let sites_dir = bench.join("sites");
    let dns_multitenant = truthy(config.get("dns_multitenant"));
    let mut sites = Vec::new();
    // Directory order, as os.listdir gives it: port numbers are assigned in this order.
    let entries = fs::read_dir(&sites_dir).map_err(|e| failed(sites_dir.display(), e))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let config_path = entry.path().join("site_config.json");
        if !config_path.is_file() {
            continue;
        }
        let parsed = fs::read_to_string(&config_path)
            .map_err(|e| e.to_string())
            .and_then(|text| serde_json::from_str::<Value>(&text).map_err(|e| e.to_string()));
        let site_config = match parsed {
            Ok(Value::Object(map)) => map,
            _ if truthy(config.get("strict_nginx")) => {
                return Err(OpError::Failed(format!(
                    "The site config for the site {name} is broken; nothing was written.\n\
                     To skip broken sites instead, remove 'strict_nginx' from common_site_config.json."
                )))
            }
            _ => {
                messages.push(format!(
                    "\n\nWARNING: The site config for the site {name} is broken. If you want this command to fail, instead of just showing a warning, You may add the 'strict_nginx' flag to common_site_config.json and set it to 1 \n\n"
                ));
                continue;
            }
        };
        let mut site = Map::new();
        site.insert("name".to_owned(), json!(name));
        for (key, source) in [
            ("port", "nginx_port"),
            ("ssl_certificate", "ssl_certificate"),
            ("ssl_certificate_key", "ssl_certificate_key"),
        ] {
            site.insert(
                key.to_owned(),
                site_config.get(source).cloned().unwrap_or(Value::Null),
            );
        }
        sites.push(site);
        if dns_multitenant {
            for domain in site_config
                .get("domains")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let mut entry = match domain {
                    Value::String(text) => Map::from_iter([("domain".to_owned(), json!(text))]),
                    Value::Object(map) => map.clone(),
                    _ => continue,
                };
                entry.insert("name".to_owned(), json!(name));
                sites.push(entry);
            }
        }
    }
    if let Some(wildcard) = config.get("wildcard").and_then(Value::as_object) {
        let text = |key: &str| {
            wildcard
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
        };
        let domain = match text("domain").strip_prefix('*') {
            Some(rest) => rest.to_owned(),
            None => format!(".{}", text("domain")),
        };
        for site in &mut sites {
            if truthy(site.get("ssl_certificate")) {
                continue;
            }
            let host = site
                .get("domain")
                .and_then(Value::as_str)
                .or_else(|| site.get("name").and_then(Value::as_str))
                .unwrap_or_default();
            if host.ends_with(&domain) {
                site.insert("ssl_certificate".to_owned(), json!(text("ssl_certificate")));
                site.insert(
                    "ssl_certificate_key".to_owned(),
                    json!(text("ssl_certificate_key")),
                );
                site.insert("wildcard".to_owned(), json!(1));
            }
        }
    }
    Ok(sites)
}

/// Python truthiness for the JSON values a config can hold.
fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64() != Some(0.0),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
    }
}

/// Sort the sites into the template's groups and give each port-based site a
/// port (`bench/config/nginx.py` prepare_sites).
fn prepare_sites(
    mut configs: Vec<Map<String, Value>>,
    dns_multitenant: bool,
    messages: &mut Vec<String>,
) -> Result<Value, OpError> {
    let name_of = |site: &Map<String, Value>| {
        site.get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let (mut by_port, mut by_dns, mut by_ssl, mut by_wildcard) = (vec![], vec![], vec![], vec![]);
    let mut domain_map = Map::new();
    let mut wildcard_certificate: Option<(Value, Value)> = None;
    // Ports in first-use order, each with the sites on it.
    let mut ports_in_use: Vec<(u64, Vec<String>)> = Vec::new();
    let position =
        |ports: &Vec<(u64, Vec<String>)>, port: u64| ports.iter().position(|(p, _)| *p == port);
    let mut conflict = false;

    if !dns_multitenant {
        for site in &configs {
            if let Some(port) = site.get("port").and_then(Value::as_u64).filter(|p| *p != 0) {
                match position(&ports_in_use, port) {
                    Some(index) => ports_in_use[index].1.push(name_of(site)),
                    None => ports_in_use.push((port, vec![name_of(site)])),
                }
            }
        }
    }
    for site in &mut configs {
        let name = name_of(site);
        if dns_multitenant {
            let domain = site
                .get("domain")
                .and_then(Value::as_str)
                .map(str::to_owned);
            if let Some(domain) = &domain {
                domain_map.insert(domain.clone(), json!(name));
            }
            let site_name = domain.unwrap_or_else(|| name.clone());
            if truthy(site.get("wildcard")) {
                by_wildcard.push(json!(site_name));
                wildcard_certificate.get_or_insert_with(|| {
                    (
                        site.get("ssl_certificate").cloned().unwrap_or(Value::Null),
                        site.get("ssl_certificate_key")
                            .cloned()
                            .unwrap_or(Value::Null),
                    )
                });
            } else if truthy(site.get("ssl_certificate")) && truthy(site.get("ssl_certificate_key"))
            {
                by_ssl.push(Value::Object(site.clone()));
            } else {
                by_dns.push(json!(site_name));
            }
            continue;
        }
        let mut port = site.get("port").and_then(Value::as_u64).unwrap_or(0);
        if port == 0 {
            port = 80;
            if position(&ports_in_use, port).is_some() {
                port = 8001;
            }
            while position(&ports_in_use, port).is_some() {
                port += 1;
            }
            site.insert("port".to_owned(), json!(port));
        }
        match position(&ports_in_use, port) {
            Some(index) if !ports_in_use[index].1.contains(&name) => {
                conflict = true;
                ports_in_use[index].1.push(name);
            }
            Some(index) => ports_in_use[index].1 = vec![name],
            None => ports_in_use.push((port, vec![name])),
        }
        by_port.push(Value::Object(site.clone()));
    }
    if !dns_multitenant {
        if conflict {
            let mut message = String::from("Port conflicts found:");
            let shared = ports_in_use.iter().filter(|(_, names)| names.len() > 1);
            for (index, (port, names)) in shared.enumerate() {
                message += &format!("\n{} - Port {port} is shared among sites:", index + 1);
                for name in names {
                    message += &format!(" {name}");
                }
            }
            return Err(OpError::Failed(format!("{message}\nNothing was written.")));
        }
        let mut message = String::from("Port configuration list:");
        for site in &configs {
            let port = site.get("port").and_then(Value::as_u64).unwrap_or(0);
            message += &format!("\n\nSite {} assigned port: {port}", name_of(site));
        }
        messages.push(message);
    }
    let mut sites = json!({
        "that_use_port": by_port,
        "that_use_dns": by_dns,
        "that_use_ssl": by_ssl,
        "that_use_wildcard_ssl": by_wildcard,
    });
    if let Some((certificate, key)) = wildcard_certificate {
        sites["wildcard_ssl_certificate"] = certificate;
        sites["wildcard_ssl_certificate_key"] = key;
    }
    sites["domain_map"] = Value::Object(domain_map);
    Ok(sites)
}

/// Seven lowercase letters for the name of the nginx map variable.
fn random_string() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut seed = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    (0..7)
        .map(|_| {
            let letter = (b'a' + (seed % 26) as u8) as char;
            seed /= 26;
            letter
        })
        .collect()
}

/// The nginx config and the messages to show, without writing anything.
fn build_nginx(
    workspace: &Workspace,
    logging: Option<Logging>,
) -> Result<(String, Vec<String>), OpError> {
    let bench = workspace.root();
    let config = common_config(workspace)?;
    if truthy(config.get("allow_rate_limiting")) {
        return Err(OpError::Failed(
            "allow_rate_limiting is set in common_site_config.json; rbench does not generate \
             that part of the nginx config yet. Nothing was written."
                .to_owned(),
        ));
    }
    let mut messages = Vec::new();
    let site_configs = sites_with_config(bench, &config, &mut messages)?;
    let sites = prepare_sites(
        site_configs,
        truthy(config.get("dns_multitenant")),
        &mut messages,
    )?;
    // The reference points nginx at a page inside the installed bench package;
    // rbench has no such folder, so the same page is kept in the bench.
    let error_page = bench.join("config").join("502.html");
    let mut context = json!({
        "sites_path": bench.join("sites").to_string_lossy(),
        "http_timeout": config.get("http_timeout"),
        "sites": sites,
        "webserver_port": config.get("webserver_port"),
        "socketio_port": config.get("socketio_port"),
        "bench_name": bench_name(bench),
        "error_pages": {"502": error_page.to_string_lossy()},
        "allow_rate_limiting": false,
        "random_string": random_string(),
    });
    if let Some(logging) = logging {
        context["logging"] = json!({"level": logging.level, "log_format": logging.log_format});
    }
    Ok((render("nginx.conf", NGINX_TEMPLATE, &context)?, messages))
}

fn save_nginx(bench: &Path, text: &str, messages: &[String]) -> Result<(), OpError> {
    for message in messages {
        println!("{message}");
    }
    let error_page = bench.join("config").join("502.html");
    fs::write(&error_page, ERROR_PAGE_502).map_err(|e| failed(error_page.display(), e))?;
    let path = bench.join("config").join("nginx.conf");
    fs::write(&path, text).map_err(|e| failed(path.display(), e))
}

fn write_nginx(workspace: &Workspace, yes: bool, logging: Option<Logging>) -> Result<(), OpError> {
    let bench = workspace.root();
    may_write(&bench.join("config").join("nginx.conf"), yes, "nginx.conf")?;
    let (text, messages) = build_nginx(workspace, logging)?;
    save_nginx(bench, &text, &messages)
}

// ----------------------------------------------------------------- production

fn supervisor_conf_dir() -> Option<&'static str> {
    [
        "/etc/supervisor/conf.d",
        "/etc/supervisor.d/",
        "/etc/supervisord/conf.d",
        "/etc/supervisord.d",
    ]
    .into_iter()
    .find(|dir| Path::new(dir).exists())
}

/// The commands that finish a production setup, to be run as root. The
/// reference runs the equivalent itself, under sudo.
fn root_commands(
    bench: &Path,
    user: &str,
    owner_differs: bool,
    supervisor_dir: &str,
    default_configs: &[&str],
    has_systemctl: bool,
) -> Vec<String> {
    let name = bench_name(bench);
    let dir = bench.to_string_lossy();
    let mut commands = Vec::new();
    if owner_differs {
        commands.push(format!("chown {user}:{user} {dir}/logs/* {dir}/config/*"));
    }
    for config in default_configs {
        commands.push(format!("rm {config}"));
    }
    commands.push(format!(
        "ln -sfn {dir}/config/supervisor.conf {}/{name}.conf",
        supervisor_dir.trim_end_matches('/')
    ));
    commands.push(format!(
        "ln -sfn {dir}/config/nginx.conf /etc/nginx/conf.d/{name}.conf"
    ));
    commands.push("supervisorctl reread".to_owned());
    commands.push("supervisorctl update".to_owned());
    commands.push("nginx -t".to_owned());
    commands.push(if has_systemctl {
        "systemctl reload nginx".to_owned()
    } else {
        "service nginx reload".to_owned()
    });
    commands
}

fn production(workspace: &Workspace, user: &str, yes: bool) -> Result<(), OpError> {
    let bench = workspace.root();
    let config = common_config(workspace)?;
    if truthy(config.get("restart_supervisor_on_update"))
        && truthy(config.get("restart_systemd_on_update"))
    {
        return Err(OpError::Failed(
            "You cannot use supervisor and systemd at the same time. Modify your common_site_config accordingly. Nothing was written."
                .to_owned(),
        ));
    }
    if truthy(config.get("restart_systemd_on_update")) {
        return Err(OpError::Failed(
            "restart_systemd_on_update is set; rbench does not generate systemd units yet. Nothing was written."
                .to_owned(),
        ));
    }
    // Both files are checked before either is written.
    for name in ["supervisor.conf", "nginx.conf"] {
        may_write(&bench.join("config").join(name), yes, name)?;
    }
    // The nginx config is worked out first: it is the step that can refuse
    // (port conflicts, a broken site config), and nothing is written before it.
    let (nginx, messages) = build_nginx(workspace, None)?;
    println!("Setting Up supervisor...");
    write_supervisor(workspace, Some(user.to_owned()), true, false)?;
    println!("Setting Up NGINX...");
    save_nginx(bench, &nginx, &messages)?;

    let missing: Vec<&str> = [("nginx", "nginx"), ("supervisord", "supervisor")]
        .into_iter()
        .filter(|(program, _)| which(program).is_none())
        .map(|(_, package)| package)
        .collect();
    let defaults: Vec<&str> = [
        "/etc/nginx/conf.d/default.conf",
        "/etc/nginx/sites-enabled/default",
    ]
    .into_iter()
    .filter(|path| Path::new(path).exists())
    .collect();
    let commands = root_commands(
        bench,
        user,
        user != ops::current_user(),
        supervisor_conf_dir().unwrap_or("/etc/supervisor/conf.d"),
        &defaults,
        which("systemctl").is_some(),
    );
    println!("\nWrote config/supervisor.conf and config/nginx.conf.");
    if !missing.is_empty() {
        println!(
            "Not installed on this machine: {}. Install them first; rbench does not install system packages.",
            missing.join(", ")
        );
    }
    println!("rbench does not call sudo. To finish, run these as root:\n");
    for command in commands {
        println!("  {command}");
    }
    println!(
        "\nsupervisord must let {user} control it: in its [unix_http_server] section set\n  chmod=0760\n  chown={user}:{user}"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_workspace::testing::TempBench;

    fn site(name: &str, port: Option<u64>) -> Map<String, Value> {
        let mut map = Map::new();
        map.insert("name".to_owned(), json!(name));
        map.insert("port".to_owned(), json!(port));
        map
    }

    #[test]
    fn ports_are_assigned_like_the_reference() {
        let mut messages = Vec::new();
        let sites = prepare_sites(
            vec![
                site("a", None),
                site("b", None),
                site("c", Some(8001)),
                site("d", None),
            ],
            false,
            &mut messages,
        )
        .unwrap();
        let ports: Vec<u64> = sites["that_use_port"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["port"].as_u64().unwrap())
            .collect();
        assert_eq!(ports, [80, 8002, 8001, 8003]);
        assert!(messages[0].starts_with("Port configuration list:\n\nSite a assigned port: 80"));
    }

    #[test]
    fn two_sites_on_one_port_are_refused() {
        let err = prepare_sites(
            vec![site("a", Some(8080)), site("b", Some(8080))],
            false,
            &mut Vec::new(),
        )
        .unwrap_err();
        assert!(err
            .to_string()
            .contains("1 - Port 8080 is shared among sites: a b"));
    }

    #[test]
    fn dns_sites_are_grouped_by_certificate() {
        let mut secure = site("s.example.com", None);
        secure.insert("ssl_certificate".to_owned(), json!("/c"));
        secure.insert("ssl_certificate_key".to_owned(), json!("/k"));
        let mut alias = Map::new();
        alias.insert("domain".to_owned(), json!("www.example.com"));
        alias.insert("name".to_owned(), json!("plain"));
        let sites = prepare_sites(
            vec![site("plain", None), alias, secure],
            true,
            &mut Vec::new(),
        )
        .unwrap();
        assert_eq!(sites["that_use_dns"], json!(["plain", "www.example.com"]));
        assert_eq!(sites["that_use_ssl"][0]["name"], "s.example.com");
        assert_eq!(sites["domain_map"], json!({"www.example.com": "plain"}));
    }

    #[test]
    fn supervisor_config_renders_from_the_reference_template() {
        let config: Map<String, Value> = serde_json::from_str(
            r#"{"webserver_port": 8000, "workers": {"mail": {"timeout": 90}}}"#,
        )
        .unwrap();
        let context = supervisor_context(
            Path::new("/home/u/frappe-bench"),
            &config,
            "u",
            "/home/u/.local/bin/rbench",
            Some("/usr/bin/redis-server"),
            true,
            true,
            4,
            false,
        );
        let text = render("supervisor.conf", SUPERVISOR_TEMPLATE, &context).unwrap();
        assert!(text.contains(
            "command=/home/u/frappe-bench/env/bin/gunicorn -b 127.0.0.1:8000 -w 9 --max-requests 5000 --max-requests-jitter 500 -t 120 --graceful-timeout 30 frappe.app:application --preload"
        ));
        assert!(text.contains("command=/home/u/.local/bin/rbench worker --queue short,default\n"));
        assert!(text.contains("[program:frappe-bench-frappe-mail-worker]"));
        assert!(text.contains("stopwaitsecs=90\n"));
        assert!(text.contains("programs=frappe-bench-frappe-web,frappe-bench-node-socketio\n"));
        assert!(!text.contains("frappe-default-worker"));
        assert!(text.ends_with("programs=frappe-bench-redis-cache,frappe-bench-redis-queue\n"));
    }

    #[test]
    fn nginx_config_renders_a_port_site_and_a_dns_site() {
        let sites =
            prepare_sites(vec![site("one.localhost", None)], false, &mut Vec::new()).unwrap();
        let context = json!({
            "sites_path": "/b/sites", "http_timeout": null, "sites": sites, "webserver_port": 8000,
            "socketio_port": 9000, "bench_name": "b", "error_pages": {"502": "/b/config/502.html"},
            "allow_rate_limiting": false, "random_string": "abcdefg",
        });
        let text = render("nginx.conf", NGINX_TEMPLATE, &context).unwrap();
        assert!(text.contains("upstream b-frappe {\n\tserver 127.0.0.1:8000 fail_timeout=0;\n}"));
        assert!(text.contains("\tlisten 80;\n"));
        assert!(text.contains("try_files /one.localhost/public/$uri @webserver;"));
        assert!(text.contains("error_page 502 /502.html;"));
        assert!(text.contains("root /b/config;"));
        assert!(text.contains("proxy_read_timeout 120;"));
    }

    #[test]
    fn nested_config_keys_are_sorted_when_rewritten() {
        let mut value = json!({"workers": {"b": {"timeout": 1, "background_workers": 2}, "a": 1}});
        sort_keys(&mut value);
        assert_eq!(
            serde_json::to_string(&value).unwrap(),
            r#"{"workers":{"a":1,"b":{"background_workers":2,"timeout":1}}}"#
        );
    }

    #[test]
    fn root_commands_never_contain_sudo() {
        let commands = root_commands(
            Path::new("/home/u/frappe-bench"),
            "u",
            true,
            "/etc/supervisor/conf.d",
            &["/etc/nginx/sites-enabled/default"],
            true,
        );
        assert!(commands.iter().all(|command| !command.contains("sudo")));
        assert_eq!(
            commands[0],
            "chown u:u /home/u/frappe-bench/logs/* /home/u/frappe-bench/config/*"
        );
        assert!(commands.contains(
            &"ln -sfn /home/u/frappe-bench/config/supervisor.conf /etc/supervisor/conf.d/frappe-bench.conf".to_owned()
        ));
        assert_eq!(commands.last().unwrap(), "systemctl reload nginx");
    }

    #[test]
    fn unknown_and_unimplemented_setup_commands_are_usage_errors() {
        let bench = bench_workspace::testing::TempBench::new();
        let workspace = Workspace::discover(&bench.root).unwrap();
        for command in ["sudoers", "systemd", "nope"] {
            let err = setup(&workspace, &[command.to_owned()]).unwrap_err();
            assert_eq!(err.exit_code(), 2, "{command}");
        }
        assert_eq!(setup(&workspace, &[]).unwrap_err().exit_code(), 2);
    }
    #[test]
    fn domains_are_added_removed_and_synced() {
        let bench = TempBench::new();
        bench.add_site("one.localhost");
        bench.write(
            "sites/one.localhost/site_config.json",
            r#"{"db_name": "x"}"#,
        );
        let workspace = Workspace::discover(&bench.root).unwrap();
        let run = |list: &[&str]| {
            let args: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            setup(&workspace, &args)
        };
        let read = || -> Value {
            serde_json::from_str(
                &fs::read_to_string(bench.path("sites/one.localhost/site_config.json")).unwrap(),
            )
            .unwrap()
        };
        run(&["add-domain", "a.example.com", "--site", "one.localhost"]).unwrap();
        run(&["add-domain", "a.example.com", "--site", "one.localhost"]).unwrap();
        run(&[
            "add-domain",
            "b.example.com",
            "--site",
            "one.localhost",
            "--ssl-certificate",
            "/c.pem",
            "--ssl-certificate-key",
            "/c.key",
        ])
        .unwrap();
        assert_eq!(
            read()["domains"],
            json!(["a.example.com", {"domain": "b.example.com", "ssl_certificate": "/c.pem", "ssl_certificate_key": "/c.key"}])
        );
        run(&["remove-domain", "a.example.com", "--site", "one.localhost"]).unwrap();
        assert_eq!(read()["domains"].as_array().unwrap().len(), 1);
        run(&[
            "sync-domains",
            "--site",
            "one.localhost",
            "--domain",
            "x.example.com",
            "--domain",
            "y.example.com",
        ])
        .unwrap();
        assert_eq!(read()["domains"], json!(["x.example.com", "y.example.com"]));
        assert_eq!(read()["db_name"], json!("x"));
        // Nothing to change is exit 1, as in the reference.
        let same = run(&[
            "sync-domains",
            "--site",
            "one.localhost",
            "--domain",
            "y.example.com",
            "--domain",
            "x.example.com",
        ]);
        assert_eq!(same.unwrap_err().exit_code(), 1);
        assert_eq!(
            run(&["add-domain", "a.example.com"])
                .unwrap_err()
                .exit_code(),
            2
        );
        let err = run(&["add-domain", "a.example.com", "--site", "one.localhots"]).unwrap_err();
        assert!(err.to_string().contains("Did you mean one.localhost?"));
    }

    #[test]
    fn setup_config_overwrites_defaults_and_keeps_ports_and_other_keys() {
        let bench = TempBench::new();
        bench.write(
            "sites/common_site_config.json",
            r#"{"webserver_port": 8123, "redis_cache": "redis://cache:1", "third_party": {"b": 1, "a": 2}, "background_workers": 9}"#,
        );
        let workspace = Workspace::discover(&bench.root).unwrap();
        setup(&workspace, &["config".to_owned()]).unwrap();
        let config: Value = serde_json::from_str(
            &fs::read_to_string(bench.path("sites/common_site_config.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(config["webserver_port"], json!(8123));
        assert_eq!(config["redis_cache"], json!("redis://cache:1"));
        assert_eq!(config["third_party"], json!({"a": 2, "b": 1}));
        assert_eq!(config["background_workers"], json!(1));
        assert!(config["socketio_port"].is_u64() && config["gunicorn_workers"].is_u64());
        assert!(bench.path("config/pids").is_dir());
    }

    #[test]
    fn procfile_is_kept_unless_yes_and_requirements_refuse_unknown_apps() {
        let bench = TempBench::new();
        bench.write(
            "sites/common_site_config.json",
            r#"{"webserver_port": 8005}"#,
        );
        bench.write("Procfile", "mine");
        let workspace = Workspace::discover(&bench.root).unwrap();
        let run = |list: &[&str]| {
            let args: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            setup(&workspace, &args)
        };
        assert!(run(&["procfile"]).is_err());
        assert_eq!(fs::read_to_string(bench.path("Procfile")).unwrap(), "mine");
        run(&["procfile", "--yes"]).unwrap();
        let text = fs::read_to_string(bench.path("Procfile")).unwrap();
        assert!(text.contains("web: bench serve  --port 8005") && text.contains("redis_cache:"));
        let err = run(&["requirements", "ghost"]).unwrap_err();
        assert!(err.to_string().contains("Nothing was installed"));
        assert_eq!(run(&["requirements", "--dev"]).unwrap_err().exit_code(), 2);
        assert_eq!(run(&["env"]).unwrap_err().exit_code(), 2);
    }
}
