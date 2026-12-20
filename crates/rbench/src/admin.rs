//! Operator tooling that has no counterpart in the reference CLI:
//! `rbench self doctor` and shell completion. Kept under `self` so no
//! framework or app command (Frappe has its own `doctor`) is shadowed.

use crate::dispatch;
use bench_workspace::Workspace;
use serde_json::{json, Value};
use std::fs;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

// --------------------------------------------------------------------- doctor

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Ok,
    Warn,
    Fail,
}

impl Level {
    fn label(self) -> &'static str {
        match self {
            Level::Ok => "ok",
            Level::Warn => "warn",
            Level::Fail => "FAIL",
        }
    }
}

#[derive(Debug)]
pub struct Check {
    pub name: String,
    pub level: Level,
    pub detail: String,
    /// What the operator should do; empty when nothing is wrong.
    pub fix: String,
}

pub(crate) fn check(
    name: &str,
    level: Level,
    detail: impl Into<String>,
    fix: impl Into<String>,
) -> Check {
    Check {
        name: name.to_owned(),
        level,
        detail: detail.into(),
        fix: fix.into(),
    }
}

fn first_line(program: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = if output.stdout.is_empty() {
        output.stderr
    } else {
        output.stdout
    };
    String::from_utf8_lossy(&text)
        .lines()
        .next()
        .map(str::to_owned)
}

fn reachable(host: &str, port: u16) -> Result<(), String> {
    let addresses = (host, port)
        .to_socket_addrs()
        .map_err(|err| err.to_string())?;
    let mut last = "no address".to_owned();
    for address in addresses {
        match TcpStream::connect_timeout(&address, Duration::from_secs(2)) {
            Ok(_) => return Ok(()),
            Err(err) => last = err.to_string(),
        }
    }
    Err(last)
}

/// Host and port of a `redis://[user:pass@]host:port[/db]` URL.
fn redis_endpoint(url: &str) -> Option<(String, u16)> {
    let authority = url.split("://").nth(1)?.split('/').next()?;
    let host_port = authority.rsplit('@').next()?;
    let (host, port) = host_port.rsplit_once(':')?;
    Some((host.to_owned(), port.parse().ok()?))
}

/// Free space in GiB on the filesystem holding `path`, from `df -Pk`.
fn free_gib(path: &Path) -> Option<f64> {
    let output = Command::new("df").arg("-Pk").arg(path).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let available: f64 = text
        .lines()
        .nth(1)?
        .split_whitespace()
        .nth(3)?
        .parse()
        .ok()?;
    Some(available / 1024.0 / 1024.0)
}

fn writable(path: &Path) -> bool {
    Command::new("test")
        .arg("-w")
        .arg(path)
        .status()
        .is_ok_and(|s| s.success())
}

/// Run in the bench's interpreter from `sites/`: which `frappe` imports, from where, what it
/// reports as its build, and every installed `frappe` distribution. One JSON line.
const PROVIDER_PROBE: &str = r#"
import importlib.metadata as md, json, os
try:
    import frappe
except Exception as e:
    print(json.dumps({"error": f"{type(e).__name__}: {e}", "missing": isinstance(e, ModuleNotFoundError) and e.name == "frappe"}))
    raise SystemExit(0)
dists = [d for d in md.distributions() if (d.metadata["Name"] or "").lower().replace("_", "-") == "frappe"]
print(json.dumps({
    "version": getattr(frappe, "__version__", None),
    "origin": os.path.realpath(frappe.__file__ or ""),
    "build": frappe.build_info() if hasattr(frappe, "build_info") else None,
    "distributions": [os.path.realpath(str(d._path)) for d in dists],
}))
"#;

const ONE_PROVIDER_FIX: &str = "Keep one provider of the frappe package in env/: uninstall the other one (uv pip uninstall frappe --python env/bin/python removes an installed copy; an editable one is a frappe .pth file in site-packages), then run rbench self doctor again.";

/// The `frappe provider` check from the probe's output (ARC-02, RFrappe decision 0004): the
/// framework's version and, for RFrappe, its build apart from the release it targets; a second
/// provider fails.
fn provider_check(stdout: &str, stderr: &str) -> Check {
    let name = "frappe provider";
    let last = |text: &str| {
        text.lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .to_owned()
    };
    let Ok(found) = serde_json::from_str::<Value>(&last(stdout)) else {
        return check(
            name,
            Level::Fail,
            format!("could not inspect the framework: {}", last(stderr)),
            "Run env/bin/python -c 'import frappe' from sites/ to see the error.",
        );
    };
    if let Some(error) = found["error"].as_str() {
        let fix = if found["missing"] == json!(true) {
            "Install the framework into the environment: uv pip install -e apps/frappe --python env/bin/python"
        } else if error.contains("more than one provider") {
            ONE_PROVIDER_FIX
        } else {
            "Run env/bin/python -c 'import frappe' from sites/ to see the full error."
        };
        return check(name, Level::Fail, error, fix);
    }
    let distributions: Vec<&str> = found["distributions"]
        .as_array()
        .map(|d| d.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if distributions.len() > 1 {
        return check(
            name,
            Level::Fail,
            format!(
                "{} frappe distributions are installed: {}",
                distributions.len(),
                distributions.join(", ")
            ),
            ONE_PROVIDER_FIX,
        );
    }
    let origin = found["origin"].as_str().unwrap_or("?");
    let version = found["version"].as_str().unwrap_or("?");
    let detail = match found["build"].as_object() {
        Some(build) => format!(
            "{} {} (compatibility target Frappe {}) from {origin}",
            build
                .get("implementation")
                .and_then(Value::as_str)
                .unwrap_or("?"),
            build.get("build").and_then(Value::as_str).unwrap_or("?"),
            build
                .get("compatibility_target")
                .and_then(Value::as_str)
                .unwrap_or(version),
        ),
        None => format!("Frappe {version} from {origin}"),
    };
    check(name, Level::Ok, detail, "")
}

/// Inspect a bench without changing it.
pub fn doctor(workspace: &Workspace) -> Vec<Check> {
    let root = workspace.root();
    let mut checks = Vec::new();

    // Interpreter and command-line tools.
    let python = workspace.python();
    let python_runs = first_line(&python, &["--version"]);
    checks.push(match python_runs {
        Some(ref version) => check("python environment", Level::Ok, version.clone(), ""),
        None => check(
            "python environment",
            Level::Fail,
            format!("{} is missing or does not run", python.display()),
            "Recreate the environment: uv venv env --seed --python python3, then reinstall each app with uv pip install -e apps/<app> --python env/bin/python",
        ),
    });
    if python_runs.is_some() {
        let sites = root.join("sites");
        let cwd = if sites.is_dir() {
            sites
        } else {
            root.to_path_buf()
        };
        // `-I` would drop the environment's own path handling; `-c` with sites/ as the working
        // directory is how the framework is run, and it writes nothing.
        let output = Command::new(&python)
            .args(["-B", "-c", PROVIDER_PROBE])
            .current_dir(cwd)
            .output();
        checks.push(match output {
            Ok(output) => provider_check(
                &String::from_utf8_lossy(&output.stdout),
                &String::from_utf8_lossy(&output.stderr),
            ),
            Err(err) => check(
                "frappe provider",
                Level::Fail,
                format!("{} did not run: {err}", python.display()),
                "Recreate the environment.",
            ),
        });
    }
    let tools: [(&str, &str, Level, &str); 6] = [
        (
            "git",
            "--version",
            Level::Fail,
            "Install git; apps are fetched and updated with it.",
        ),
        (
            "node",
            "--version",
            Level::Fail,
            "Install Node.js 24; assets cannot be built without it.",
        ),
        (
            "yarn",
            "--version",
            Level::Fail,
            "Install yarn 1.x: npm install -g yarn",
        ),
        (
            "uv",
            "--version",
            Level::Warn,
            "Install uv, or set BENCH_DISABLE_UV=1 to use pip.",
        ),
        (
            "pkg-config",
            "--version",
            Level::Warn,
            "Install pkg-config; Frappe 16 needs it to build the MariaDB client.",
        ),
        (
            "file",
            "--version",
            Level::Warn,
            "Install the `file` tool; the framework's `restore` needs it to read a backup.",
        ),
    ];
    for (tool, flag, missing, fix) in tools {
        checks.push(match first_line(Path::new(tool), &[flag]) {
            Some(version) => check(tool, Level::Ok, version, ""),
            None => check(tool, missing, "not found on PATH", fix),
        });
    }

    // Configuration and the services it points at.
    match workspace.common_config() {
        Err(err) => checks.push(check(
            "common_site_config.json",
            Level::Fail,
            err.to_string(),
            "Fix the JSON syntax in sites/common_site_config.json.",
        )),
        Ok(config) => {
            checks.push(check(
                "common_site_config.json",
                Level::Ok,
                format!("{} keys", config.len()),
                "",
            ));
            let host = config
                .get("db_host")
                .and_then(Value::as_str)
                .unwrap_or("127.0.0.1");
            let port = config
                .get("db_port")
                .and_then(Value::as_u64)
                .unwrap_or(3306) as u16;
            checks.push(match reachable(host, port) {
                Ok(()) => check(
                    "database",
                    Level::Ok,
                    format!("{host}:{port} accepts connections"),
                    "",
                ),
                Err(err) => check(
                    "database",
                    Level::Fail,
                    format!("{host}:{port} unreachable: {err}"),
                    "Start MariaDB, or correct it with: rbench set-config -g db_host <host>",
                ),
            });
            for key in ["redis_cache", "redis_queue"] {
                let Some(url) = config.get(key).and_then(Value::as_str) else {
                    checks.push(check(
                        key,
                        Level::Fail,
                        "not set",
                        format!("Set it with: rbench set-config -g {key} redis://<host>:<port>"),
                    ));
                    continue;
                };
                checks.push(match redis_endpoint(url).map(|(h, p)| (reachable(&h, p), h, p)) {
                    Some((Ok(()), host, port)) => check(key, Level::Ok, format!("{host}:{port} accepts connections"), ""),
                    Some((Err(err), host, port)) => check(
                        key,
                        Level::Fail,
                        format!("{host}:{port} unreachable: {err}"),
                        format!("Start Redis, or correct it with: rbench set-config -g {key} redis://<host>:<port>"),
                    ),
                    None => check(key, Level::Fail, format!("cannot read host and port from {url:?}"), format!("Use the form redis://<host>:<port> for {key}.")),
                });
            }
        }
    }

    // Apps: what is listed against what is on disk.
    let listed = workspace.apps().unwrap_or_default();
    let missing: Vec<&str> = listed
        .iter()
        .filter(|app| !root.join("apps").join(app).is_dir())
        .map(String::as_str)
        .collect();
    let unlisted: Vec<String> = fs::read_dir(root.join("apps"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !listed.contains(name))
        .collect();
    checks.push(if listed.is_empty() {
        check("apps", Level::Fail, "sites/apps.txt lists no apps", "Fetch the framework: rbench get-app --branch version-16 https://github.com/frappe/frappe")
    } else if !missing.is_empty() {
        check("apps", Level::Fail, format!("listed in apps.txt but missing from apps/: {}", missing.join(", ")), "Fetch them again with rbench get-app, or remove the names from sites/apps.txt.")
    } else if !unlisted.is_empty() {
        check("apps", Level::Warn, format!("in apps/ but not in apps.txt: {}", unlisted.join(", ")), "Remove the folders if they are leftovers, or add the names to sites/apps.txt.")
    } else {
        check("apps", Level::Ok, listed.join(", "), "")
    });

    // Sites.
    let sites = workspace.sites().unwrap_or_default();
    let broken: Vec<&str> = sites
        .iter()
        .filter(|site| {
            fs::read_to_string(workspace.sites_dir().join(site).join("site_config.json"))
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .is_none()
        })
        .map(String::as_str)
        .collect();
    checks.push(if sites.is_empty() {
        check(
            "sites",
            Level::Warn,
            "no sites yet",
            "Create one with: rbench new-site <name>",
        )
    } else if !broken.is_empty() {
        check(
            "sites",
            Level::Fail,
            format!("unreadable site_config.json: {}", broken.join(", ")),
            "Fix the JSON syntax in sites/<site>/site_config.json.",
        )
    } else {
        check("sites", Level::Ok, sites.join(", "), "")
    });
    if let Ok(Some(default)) = workspace.default_site() {
        if !sites.contains(&default) {
            checks.push(check(
                "default site",
                Level::Fail,
                format!("default_site is {default}, which does not exist"),
                "Point it at a real site: rbench use <site>",
            ));
        }
    }

    // The machine.
    checks.push(match free_gib(root) {
        Some(free) if free < 2.0 => check(
            "disk space",
            Level::Fail,
            format!("{free:.1} GiB free"),
            "Free up space; backups and migrations need room to work.",
        ),
        Some(free) if free < 10.0 => check(
            "disk space",
            Level::Warn,
            format!("{free:.1} GiB free"),
            "Consider freeing space before the next update or backup.",
        ),
        Some(free) => check("disk space", Level::Ok, format!("{free:.0} GiB free"), ""),
        None => check("disk space", Level::Warn, "could not be measured", ""),
    });
    let locked: Vec<&str> = ["sites", "logs", "apps"]
        .into_iter()
        .filter(|dir| !writable(&root.join(dir)))
        .collect();
    checks.push(if locked.is_empty() {
        check(
            "permissions",
            Level::Ok,
            "sites, logs and apps are writable",
            "",
        )
    } else {
        check(
            "permissions",
            Level::Fail,
            format!("not writable by this user: {}", locked.join(", ")),
            "Run as the bench's owner, or fix ownership with chown -R <user> on those folders.",
        )
    });
    if first_line(Path::new("id"), &["-u"]).as_deref() == Some("0") {
        checks.push(check(
            "user",
            Level::Warn,
            "running as root",
            "Run rbench as the bench's own user; files created as root break later commands.",
        ));
    }
    checks
}

pub fn doctor_json(workspace: &Workspace, checks: &[Check]) -> Value {
    json!({
        "workspace": workspace.root().display().to_string(),
        "healthy": checks.iter().all(|c| c.level != Level::Fail),
        "checks": checks.iter().map(|c| json!({
            "name": c.name, "status": c.level.label().to_lowercase(), "detail": c.detail, "fix": c.fix,
        })).collect::<Vec<_>>(),
    })
}

pub fn doctor_text(workspace: &Workspace, checks: &[Check]) -> String {
    let width = checks.iter().map(|c| c.name.len()).max().unwrap_or(0);
    let mut out = format!("Bench: {}\n\n", workspace.root().display());
    for c in checks {
        out += &format!(
            "  {:<4}  {:<width$}  {}\n",
            c.level.label(),
            c.name,
            c.detail
        );
        if c.level != Level::Ok && !c.fix.is_empty() {
            out += &format!("        {:<width$}  -> {}\n", "", c.fix);
        }
    }
    let count = |level| checks.iter().filter(|c| c.level == level).count();
    out += &format!(
        "\n{} ok, {} warnings, {} failures\n",
        count(Level::Ok),
        count(Level::Warn),
        count(Level::Fail)
    );
    out
}

// ----------------------------------------------------------------- completion

const OWNED_COMMANDS: [&str; 8] = [
    "init", "get-app", "start", "restart", "socketio", "update", "setup", "self",
];
const SELF_COMMANDS: [&str; 7] = [
    "inspect",
    "doctor",
    "completion",
    "theme",
    "refresh-commands",
    "adopt",
    "assets",
];
const CONTEXT_OPTIONS: [&str; 6] = [
    "--site",
    "--verbose",
    "--profile",
    "--force",
    "--help",
    "--version",
];
const COMMANDS_CACHE: &str = "config/rbench-commands.json";

/// Framework and app command names, as the helper reports them. Cached per
/// app list so completion does not start Python on every key press.
pub fn framework_commands(workspace: &Workspace) -> Vec<String> {
    let apps = fs::read_to_string(workspace.sites_dir().join("apps.txt")).unwrap_or_default();
    let cache = workspace.root().join(COMMANDS_CACHE);
    let cached = fs::read_to_string(&cache)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .filter(|value| value["apps"] == json!(apps))
        .and_then(|value| serde_json::from_value::<Vec<String>>(value["commands"].clone()).ok());
    if let Some(commands) = cached {
        return commands;
    }
    let output = Command::new(workspace.python())
        .args(["-m", "frappe.utils.bench_helper", "get-frappe-commands"])
        .current_dir(workspace.sites_dir())
        .output();
    let commands: Vec<String> = output
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| serde_json::from_slice(&output.stdout).ok())
        .unwrap_or_default();
    if !commands.is_empty() {
        let _ = fs::write(
            &cache,
            json!({"apps": apps, "commands": commands}).to_string(),
        );
    }
    commands
}

/// Candidates for the word at `index` of `words` (the arguments after `rbench`).
pub fn complete(
    index: usize,
    words: &[String],
    sites: &[String],
    apps: &[String],
    framework: &[String],
) -> Vec<String> {
    let prefix = words.get(index).map(String::as_str).unwrap_or("");
    let before = &words[..index.min(words.len())];
    let previous = before.last().map(String::as_str);

    let candidates: Vec<String> = if previous == Some("--site") {
        sites.iter().cloned().chain(["all".to_owned()]).collect()
    } else {
        match dispatch::scan_args(before, apps).command.as_deref() {
            None if prefix.starts_with('-') => {
                CONTEXT_OPTIONS.iter().map(|s| s.to_string()).collect()
            }
            None => {
                let mut all: Vec<String> = OWNED_COMMANDS.iter().map(|s| s.to_string()).collect();
                all.extend(
                    crate::help::MORE
                        .iter()
                        .map(|(name, _, _)| name.to_string()),
                );
                all.extend(
                    framework
                        .iter()
                        .filter(|c| !dispatch::is_bench_operation(c))
                        .cloned(),
                );
                all.sort();
                all.dedup();
                all
            }
            Some("config") if before.last().map(String::as_str) == Some("config") => {
                crate::more::CONFIG_COMMANDS
                    .iter()
                    .map(|s| s.to_string())
                    .collect()
            }
            Some("setup") if before.last().map(String::as_str) == Some("setup") => {
                crate::setup::SETUP_COMMANDS
                    .iter()
                    .map(|s| s.to_string())
                    .collect()
            }
            Some("self") => match before.last().map(String::as_str) {
                Some("self") => SELF_COMMANDS.iter().map(|s| s.to_string()).collect(),
                Some("completion") => vec!["bash".to_owned(), "zsh".to_owned()],
                Some("doctor") => vec!["--json".to_owned()],
                Some("inspect") => vec!["--site".to_owned()],
                _ => Vec::new(),
            },
            Some("init") if prefix.starts_with('-') => crate::ops::INIT_OPTIONS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            Some("update") if prefix.starts_with('-') => crate::update::UPDATE_OPTIONS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            Some("start") if prefix.starts_with('-') => crate::supervise::START_OPTIONS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            Some("restart") if prefix.starts_with('-') => crate::supervise::RESTART_OPTIONS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            Some("get-app") if prefix.starts_with('-') => crate::ops::GET_APP_OPTIONS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            _ => Vec::new(),
        }
    };
    candidates
        .into_iter()
        .filter(|c| c.starts_with(prefix))
        .collect()
}

pub fn completion_script(shell: &str) -> Option<&'static str> {
    match shell {
        "bash" => Some(
            "# rbench completion for bash. Load with: eval \"$(rbench self completion bash)\"\n\
             _rbench() {\n\
             \x20   local IFS=$'\\n'\n\
             \x20   COMPREPLY=($(rbench self complete \"$((COMP_CWORD - 1))\" \"${COMP_WORDS[@]:1}\" 2>/dev/null))\n\
             }\n\
             complete -o default -F _rbench rbench\n",
        ),
        "zsh" => Some(
            "# rbench completion for zsh. Load with: eval \"$(rbench self completion zsh)\"\n\
             _rbench() {\n\
             \x20   local -a found\n\
             \x20   found=(${(f)\"$(rbench self complete $((CURRENT - 2)) \"${words[@]:1}\" 2>/dev/null)\"})\n\
             \x20   if (( ${#found} )); then compadd -a found; else _files; fi\n\
             }\n\
             compdef _rbench rbench\n",
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_workspace::testing::TempBench;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn run(index: usize, list: &[&str]) -> Vec<String> {
        complete(
            index,
            &words(list),
            &words(&["erp.localhost", "crm.localhost"]),
            &words(&["frappe", "erpnext"]),
            &words(&["migrate", "new-site", "list-apps", "init"]),
        )
    }

    #[test]
    fn completes_commands_sites_and_options() {
        assert_eq!(run(0, &["mi"]), ["migrate", "migrate-env"]);
        assert_eq!(run(0, &["in"]), ["include-app", "init"]);
        assert_eq!(run(1, &["config", "dns"]), ["dns_multitenant"]);
        assert_eq!(run(1, &["--site", "e"]), ["erp.localhost"]);
        assert_eq!(
            run(1, &["--site"]),
            ["erp.localhost", "crm.localhost", "all"]
        );
        assert_eq!(run(2, &["--site", "erp.localhost", "li"]), ["list-apps"]);
        assert_eq!(
            run(1, &["init", "--fr"]),
            ["--frappe-path", "--frappe-branch"]
        );
        assert_eq!(run(1, &["self", "d"]), ["doctor"]);
        assert_eq!(run(2, &["self", "completion", ""]), ["bash", "zsh"]);
        assert!(run(1, &["migrate", ""]).is_empty());
    }

    #[test]
    fn redis_urls_are_parsed() {
        assert_eq!(
            redis_endpoint("redis://127.0.0.1:13000"),
            Some(("127.0.0.1".to_owned(), 13000))
        );
        assert_eq!(
            redis_endpoint("redis://user:pw@cache:6379/1"),
            Some(("cache".to_owned(), 6379))
        );
        assert_eq!(redis_endpoint("cache"), None);
    }

    #[test]
    fn doctor_names_the_framework_provider_and_refuses_two() {
        let rfrappe = provider_check(
            r#"{"version": "16.66.0", "origin": "/b/env/site-packages/frappe/__init__.py", "build": {"implementation": "RFrappe", "build": "0.1.0", "compatibility_target": "16.66.0"}, "distributions": ["/b/env/frappe-16.66.0.dist-info"]}"#,
            "",
        );
        assert_eq!(rfrappe.level, Level::Ok);
        assert_eq!(rfrappe.detail, "RFrappe 0.1.0 (compatibility target Frappe 16.66.0) from /b/env/site-packages/frappe/__init__.py");
        let stock = provider_check(
            r#"{"version": "16.66.0", "origin": "/b/apps/frappe/frappe/__init__.py", "build": null, "distributions": ["/x"]}"#,
            "",
        );
        assert_eq!(
            stock.detail,
            "Frappe 16.66.0 from /b/apps/frappe/frappe/__init__.py"
        );
        let two = provider_check(
            r#"{"version": "16.66.0", "origin": "/o", "build": null, "distributions": ["/x", "/y"]}"#,
            "",
        );
        assert_eq!(
            (two.level, two.detail.as_str()),
            (Level::Fail, "2 frappe distributions are installed: /x, /y")
        );
        let refused = provider_check(
            r#"{"error": "DuplicateProviderError: this environment has more than one provider of the frappe package (...)", "missing": false}"#,
            "",
        );
        assert_eq!(
            (refused.level, refused.fix.as_str()),
            (Level::Fail, ONE_PROVIDER_FIX)
        );
        let missing = provider_check(
            r#"{"error": "ModuleNotFoundError: No module named 'frappe'", "missing": true}"#,
            "",
        );
        assert!(missing.fix.contains("uv pip install -e apps/frappe"));
        let broken = provider_check("", "Traceback\nSyntaxError: bad");
        assert_eq!(
            broken.detail,
            "could not inspect the framework: SyntaxError: bad"
        );
    }

    #[test]
    fn doctor_reports_problems_with_a_fix_and_changes_nothing() {
        let bench = TempBench::new();
        bench.write("sites/apps.txt", "frappe\nghost");
        bench.write("apps/frappe/.keep", "");
        bench.write(
            "sites/common_site_config.json",
            r#"{"db_host": "127.0.0.1", "db_port": 1, "default_site": "gone.localhost"}"#,
        );
        bench.write("sites/bad.localhost/site_config.json", "{not json");
        let before = fs::read_dir(bench.path("config")).unwrap().count();
        let workspace = Workspace::discover(&bench.root).unwrap();
        let checks = doctor(&workspace);
        let level = |name: &str| checks.iter().find(|c| c.name == name).map(|c| c.level);

        assert_eq!(level("python environment"), Some(Level::Fail));
        assert_eq!(level("database"), Some(Level::Fail));
        assert_eq!(level("redis_cache"), Some(Level::Fail));
        assert_eq!(level("apps"), Some(Level::Fail));
        assert_eq!(level("sites"), Some(Level::Fail));
        assert_eq!(level("default site"), Some(Level::Fail));
        assert_eq!(level("permissions"), Some(Level::Ok));
        assert!(checks
            .iter()
            .filter(|c| c.level == Level::Fail)
            .all(|c| !c.fix.is_empty()));
        assert_eq!(doctor_json(&workspace, &checks)["healthy"], json!(false));
        assert_eq!(fs::read_dir(bench.path("config")).unwrap().count(), before);
    }
}
