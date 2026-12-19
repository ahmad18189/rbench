//! `rbench`: the Rust Bench CLI (SRS p.5, CLI-01..06).
//!
//! Current scope is the first engineering milestone (SRS p.31): resolve the
//! workspace, classify the command, and hand framework and app commands to
//! `python -m frappe.utils.bench_helper frappe <argv>` exactly as given.

mod admin;
mod adopt;
mod assets;
mod brand;
mod cfglock;
mod dispatch;
mod getapp;
mod help;
mod more;
mod ops;
mod setup;
mod supervise;
mod update;

use bench_protocol::{baseline_version, OperationRecord, Outcome, Stage};
use bench_workspace::{select_sites, SiteSelection, Workspace};
use serde_json::json;
use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::Write;
use std::process::{Command, ExitCode};

/// Counts handoffs between this executable and the helper so a
/// PATH-dependent loop stops instead of recursing forever (CLI-02).
const DEPTH_ENV: &str = "RBENCH_DISPATCH_DEPTH";
const MAX_DEPTH: u32 = 8;
/// Lets the helper side correlate its work with the CLI's record (NFR-06).
const OPERATION_ENV: &str = "RBENCH_OPERATION_ID";
const HELPER_MODULE: &str = "frappe.utils.bench_helper";
const OPERATIONS_LOG: &str = "rbench.operations.jsonl";

fn main() -> ExitCode {
    let raw: Vec<OsString> = std::env::args_os().skip(1).collect();
    let args: Vec<String> = raw
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    match run(&raw, &args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("rbench: {message}");
            ExitCode::from(1)
        }
    }
}

fn run(raw: &[OsString], args: &[String]) -> Result<ExitCode, String> {
    match args.first().map(String::as_str) {
        None | Some("--help") => return help(),
        Some("--version") => {
            print!(
                "{}",
                brand::Theme::for_stdout().banner(
                    env!("CARGO_PKG_VERSION"),
                    &baseline_version("bench").unwrap_or_else(|| "unknown".to_owned())
                )
            );
            println!("rbench {}", env!("CARGO_PKG_VERSION"));
            println!(
                "compatibility target: bench {}",
                baseline_version("bench").unwrap_or_else(|| "unknown".to_owned())
            );
            return Ok(ExitCode::SUCCESS);
        }
        Some("self") if args[1..].iter().any(|arg| arg == "--help") || args.len() == 1 => {
            println!(
                "{}",
                brand::Theme::for_stdout().help(help::for_command("self").unwrap_or_default())
            );
            return Ok(ExitCode::SUCCESS);
        }
        Some("self") => return self_command(&args[1..]),
        _ => {}
    }

    let workspace = current_workspace();
    let apps = match &workspace {
        Ok(workspace) => workspace.apps().unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    let scan = dispatch::scan_args(args, &apps);

    if let Some(command) = scan.command.as_deref() {
        // `--help` for a command rbench runs itself never needs a bench.
        let own_help = help::for_command(command)
            .map(str::to_owned)
            .or_else(|| help::for_more(command));
        // `pip --help` belongs to pip.
        if let Some(text) = own_help.filter(|_| command != "pip") {
            let after = args
                .iter()
                .position(|arg| arg == command)
                .map_or(args.len(), |i| i + 1);
            if args[after..].iter().any(|arg| arg == "--help") {
                println!("{}", brand::Theme::for_stdout().help(&text));
                return Ok(ExitCode::SUCCESS);
            }
        }
        if matches!(command, "start" | "restart" | "socketio" | "update") {
            let rest = args
                .iter()
                .position(|arg| arg == command)
                .map_or(&[][..], |index| &args[index + 1..]);
            let workspace = workspace?;
            let result = match command {
                "start" => supervise::start(&workspace, rest),
                "restart" => supervise::restart(&workspace, rest).map(|()| 0),
                "update" => update::update(&workspace, rest, args).map(|()| 0),
                _ => Err(supervise::socketio(&workspace)),
            };
            return Ok(match result {
                Ok(code) => ExitCode::from(code),
                Err(err) => {
                    eprintln!("rbench: {err}");
                    ExitCode::from(err.exit_code())
                }
            });
        }
        if command == "setup" {
            let rest = args
                .iter()
                .position(|arg| arg == command)
                .map_or(&[][..], |index| &args[index + 1..]);
            return Ok(match workspace {
                Ok(workspace) => native_setup(&workspace, rest),
                Err(err) => {
                    eprintln!("rbench: {err}");
                    ExitCode::from(1)
                }
            });
        }
        if matches!(command, "init" | "get-app") {
            let rest = args
                .iter()
                .position(|arg| arg == command)
                .map_or(&[][..], |index| &args[index + 1..]);
            return Ok(native_operation(command, rest, args, workspace.ok()));
        }
        let rest = args
            .iter()
            .position(|arg| arg == command)
            .map_or(&[][..], |index| &args[index + 1..]);
        if command == "get" {
            // The reference registers `get` as another name for `get-app`.
            return Ok(native_operation("get-app", rest, args, workspace.ok()));
        }
        if command == "retry-upgrade" {
            // The reference pulls, migrates and builds again from the start.
            // rbench continues its journal from the step that failed.
            return Ok(match workspace {
                Ok(workspace) => match update::update(&workspace, &["--resume".to_owned()], args) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(err) => {
                        eprintln!("rbench: {err}");
                        ExitCode::from(err.exit_code())
                    }
                },
                Err(err) => {
                    eprintln!("rbench: {err}");
                    ExitCode::from(1)
                }
            });
        }
        if more::is_command(command) {
            let workspace = workspace.ok();
            return Ok(match more::run(command, workspace.as_ref(), rest) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("rbench: {err}");
                    ExitCode::from(err.exit_code())
                }
            });
        }
        if let Some((_, reason)) = more::WONT_RUN.iter().find(|(name, _)| *name == command) {
            eprintln!("rbench: `{command}` is not run by rbench: {reason} Nothing was run.");
            return Ok(ExitCode::from(2));
        }
        if dispatch::is_bench_operation(command) {
            eprintln!(
                "rbench: `{command}` is a Bench operation that rbench does not implement yet; \
                 nothing was run."
            );
            return Ok(ExitCode::from(2));
        }
    }

    forward_to_framework(&workspace?, raw, args, scan.site.as_deref())
}

fn native_setup(workspace: &Workspace, rest: &[String]) -> ExitCode {
    match setup::setup(workspace, rest) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("rbench: {err}");
            ExitCode::from(err.exit_code())
        }
    }
}

/// Run an operation rbench implements itself and record how it ended.
fn native_operation(
    command: &str,
    rest: &[String],
    args: &[String],
    workspace: Option<Workspace>,
) -> ExitCode {
    let result = match (command, &workspace) {
        ("init", _) => ops::init(rest).map(Some),
        // Outside a bench `get-app` answers for itself: `--init-bench` creates one.
        (_, workspace) => ops::get_app(workspace.as_ref().map(Workspace::root), rest),
    };
    let created = result.as_ref().ok().cloned().flatten();
    let target = created
        .and_then(|root| Workspace::discover(&root).ok())
        .or(workspace);
    let mut record = OperationRecord::new("rbench", None, args);
    record.stage = Stage::Finished;
    record.provider = bench_protocol::Provider::Replacement;
    let code = match &result {
        Ok(_) => {
            record.outcome = Outcome::Succeeded;
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("rbench: {err}");
            record.outcome = Outcome::Failed;
            record.error_class = Some(format!("exit-{}", err.exit_code()));
            ExitCode::from(err.exit_code())
        }
    };
    // A usage error changed nothing, so there is nothing to record.
    if let (Some(workspace), false) = (&target, matches!(result, Err(ops::OpError::Usage(_)))) {
        log_operation(workspace, &record);
    }
    code
}

/// Extra guidance for a person at a terminal; the framework still reports the error itself.
fn hint_unknown_site(workspace: &Workspace, site_flag: Option<&str>) {
    let (Some(site), true) = (site_flag, dispatch::hints_enabled()) else {
        return;
    };
    let sites = workspace.sites().unwrap_or_default();
    if site == "all" || sites.iter().any(|known| known == site) {
        return;
    }
    match dispatch::suggest(site, sites.iter().map(String::as_str)) {
        Some(close) => eprintln!("rbench: hint: no site named {site} here. Did you mean {close}?"),
        None if sites.is_empty() => eprintln!(
            "rbench: hint: this bench has no sites yet. Create one with: rbench new-site <name>"
        ),
        None => eprintln!(
            "rbench: hint: no site named {site} here. Sites in this bench: {}",
            sites.join(", ")
        ),
    }
}

fn current_workspace() -> Result<Workspace, String> {
    let cwd = std::env::current_dir()
        .map_err(|err| format!("cannot read the working directory: {err}"))?;
    Workspace::discover(&cwd).map_err(|err| {
        if dispatch::hints_enabled() {
            format!("{err}\nrbench: hint: cd into a bench folder, or create one with: rbench init <folder>")
        } else {
            err.to_string()
        }
    })
}

fn selection_for(workspace: &Workspace, site_flag: Option<&str>) -> Result<SiteSelection, String> {
    let env_site = std::env::var("FRAPPE_SITE").ok();
    select_sites(workspace, site_flag, env_site.as_deref()).map_err(|err| err.to_string())
}

fn forward_to_framework(
    workspace: &Workspace,
    raw: &[OsString],
    args: &[String],
    site_flag: Option<&str>,
) -> Result<ExitCode, String> {
    let depth = std::env::var(DEPTH_ENV)
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    if depth >= MAX_DEPTH {
        return Err(format!(
            "refusing to dispatch: {depth} nested handoffs between rbench and the frappe helper \
             (is `bench` on PATH pointing back at rbench?)"
        ));
    }

    let python = workspace.python();
    if !python.exists() {
        return Err(format!(
            "workspace interpreter {} does not exist",
            python.display()
        ));
    }

    hint_unknown_site(workspace, site_flag);
    let selection = selection_for(workspace, site_flag)?;
    let site = match (site_flag, selection.sites.as_slice()) {
        (Some("all"), _) => Some("all".to_owned()),
        (_, [site]) => Some(site.clone()),
        _ => None,
    };
    let mut record = OperationRecord::new("rbench", site, args);
    record.stage = Stage::Dispatched;
    record.provider = framework_provider(workspace.root());
    log_operation(workspace, &record);

    let mut command = Command::new(&python);
    command
        .arg("-m")
        .arg(HELPER_MODULE)
        .arg("frappe")
        .args(raw)
        .current_dir(workspace.sites_dir())
        .env(DEPTH_ENV, (depth + 1).to_string())
        .env(OPERATION_ENV, &record.operation_id);
    hand_over(command)
}

/// Which `frappe.utils.bench_helper` a forwarded call goes to (SRS p.5, "Bridge boundary"),
/// from the build backend of the bench's `apps/frappe`: stock Frappe builds with flit
/// (frappe:pyproject.toml:165-167), RFrappe's package with maturin. Read without starting
/// Python; anything else is `Unknown`.
fn framework_provider(root: &std::path::Path) -> bench_protocol::Provider {
    let Ok(text) = std::fs::read_to_string(root.join("apps/frappe/pyproject.toml")) else {
        return bench_protocol::Provider::Unknown;
    };
    let backend = text
        .lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("build-backend"))
        .and_then(|rest| rest.trim_start().strip_prefix('='))
        .map(|value| value.trim().trim_matches('"').to_owned());
    match backend.as_deref() {
        Some("flit_core.buildapi") => bench_protocol::Provider::Reference,
        Some("maturin") => bench_protocol::Provider::Replacement,
        _ => bench_protocol::Provider::Unknown,
    }
}

/// Replace this process with the helper, as the reference does with
/// `os.execv`. Streams, signals and the exit status then belong to the helper
/// alone, so the record written above stays at `dispatched`: recording the
/// outcome needs a supervising parent, which arrives with the CMD work.
#[cfg(unix)]
fn hand_over(mut command: Command) -> Result<ExitCode, String> {
    use std::os::unix::process::CommandExt;
    let err = command.exec();
    Err(format!(
        "cannot start {}: {err}",
        command.get_program().to_string_lossy()
    ))
}

#[cfg(not(unix))]
fn hand_over(mut command: Command) -> Result<ExitCode, String> {
    let status = command
        .status()
        .map_err(|err| format!("cannot start the frappe helper: {err}"))?;
    Ok(ExitCode::from(
        status.code().unwrap_or(1).clamp(0, 255) as u8
    ))
}

fn log_operation(workspace: &Workspace, record: &OperationRecord) {
    let path = workspace.logs_dir().join(OPERATIONS_LOG);
    let written = serde_json::to_string(record)
        .map_err(std::io::Error::other)
        .and_then(|line| {
            let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
            writeln!(file, "{line}")
        });
    if let Err(err) = written {
        eprintln!("rbench: warning: cannot write {}: {err}", path.display());
    }
}

fn help() -> Result<ExitCode, String> {
    let pending: Vec<&str> = more::WONT_RUN.iter().map(|(name, _)| *name).collect();
    let theme = brand::Theme::for_stdout();
    print!(
        "{}{}",
        theme.banner(
            env!("CARGO_PKG_VERSION"),
            &baseline_version("bench").unwrap_or_else(|| "unknown".to_owned())
        ),
        theme.help(&help::overview(&pending))
    );
    if let Ok(workspace) = current_workspace() {
        let output = Command::new(workspace.python())
            .arg("-m")
            .arg(HELPER_MODULE)
            .arg("get-frappe-help")
            .current_dir(workspace.sites_dir())
            .output();
        if let Ok(output) = output {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Some((_, commands)) = text.split_once("Commands:") {
                println!("\n\nFramework commands:\n{commands}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn self_command(args: &[String]) -> Result<ExitCode, String> {
    let rest = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("inspect") => inspect(rest),
        Some("assets") => {
            if let Some(unknown) = rest
                .iter()
                .find(|arg| !["--write", "--check", "--json"].contains(&arg.as_str()))
            {
                eprintln!("rbench: unknown option {unknown}\nusage: rbench self assets [--write] [--check] [--json]");
                return Ok(ExitCode::from(2));
            }
            let has = |flag: &str| rest.iter().any(|arg| arg == flag);
            let workspace = current_workspace()?;
            let mut report = assets::inspect(&workspace);
            // --check reads the manifest written earlier, so it comes before --write.
            if has("--check") {
                report
                    .checks
                    .push(assets::compare(&workspace, &report.manifest));
            }
            let failed = report
                .checks
                .iter()
                .filter(|c| c.level == admin::Level::Fail)
                .count();
            let mut written = None;
            if has("--write") {
                if failed > 0 {
                    eprintln!(
                        "rbench: the manifest was not written because the build is not whole."
                    );
                } else {
                    written = Some(assets::write(&workspace, &report.manifest)?);
                }
            }
            if has("--json") {
                let mut out = report.manifest.clone();
                if let Some(map) = out.as_object_mut() {
                    map.insert(
                        "checks".to_owned(),
                        admin::doctor_json(&workspace, &report.checks)["checks"].clone(),
                    );
                }
                println!(
                    "{}",
                    serde_json::to_string_pretty(&out).map_err(|err| err.to_string())?
                );
            } else {
                print!("{}", admin::doctor_text(&workspace, &report.checks));
                if let Some(path) = written {
                    println!("\nManifest written to {}", path.display());
                } else if failed == 0 && !has("--write") && !has("--check") {
                    println!(
                        "\nNothing was written. To record this build: rbench self assets --write"
                    );
                }
            }
            Ok(if failed == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Some("adopt") => {
            let workspace = current_workspace()?;
            let checks = adopt::adopt(&workspace);
            let blockers = checks
                .iter()
                .filter(|c| c.level == admin::Level::Fail)
                .count();
            if rest.iter().any(|arg| arg == "--json") {
                let mut report = admin::doctor_json(&workspace, &checks);
                if let Some(map) = report.as_object_mut() {
                    map.remove("healthy");
                    map.insert("blockers".to_owned(), serde_json::json!(blockers));
                }
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).map_err(|err| err.to_string())?
                );
            } else {
                print!("{}", admin::doctor_text(&workspace, &checks));
                println!(
                    "\n{}Nothing was changed.",
                    if blockers == 0 {
                        "No blockers: rbench can be used on this bench as it is. ".to_owned()
                    } else {
                        format!("Blockers to clear before `rbench update` will run (FAIL above): {blockers}. ")
                    }
                );
            }
            Ok(ExitCode::from(u8::from(blockers > 0)))
        }
        Some("doctor") => {
            let workspace = current_workspace()?;
            let checks = admin::doctor(&workspace);
            if rest.iter().any(|arg| arg == "--json") {
                let report = admin::doctor_json(&workspace, &checks);
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).map_err(|err| err.to_string())?
                );
            } else {
                print!("{}", admin::doctor_text(&workspace, &checks));
            }
            let failed = checks.iter().any(|c| c.level == admin::Level::Fail);
            Ok(ExitCode::from(u8::from(failed)))
        }
        Some("completion") => match rest
            .first()
            .and_then(|shell| admin::completion_script(shell))
        {
            Some(script) => {
                print!("{script}");
                Ok(ExitCode::SUCCESS)
            }
            None => {
                eprintln!("usage: rbench self completion bash|zsh");
                Ok(ExitCode::from(2))
            }
        },
        // Called by the shell on every Tab: print candidates, never an error.
        Some("complete") => {
            let index = rest.first().and_then(|n| n.parse().ok()).unwrap_or(0);
            let words = rest.get(1..).unwrap_or_default();
            let (sites, apps, framework) = match current_workspace() {
                Ok(workspace) => (
                    workspace.sites().unwrap_or_default(),
                    workspace.apps().unwrap_or_default(),
                    admin::framework_commands(&workspace),
                ),
                Err(_) => Default::default(),
            };
            for candidate in admin::complete(index, words, &sites, &apps, &framework) {
                println!("{candidate}");
            }
            Ok(ExitCode::SUCCESS)
        }
        Some("theme") => {
            print!("{}", brand::Theme::for_stdout().describe());
            Ok(ExitCode::SUCCESS)
        }
        Some("refresh-commands") => {
            let workspace = current_workspace()?;
            let _ = std::fs::remove_file(workspace.root().join("config/rbench-commands.json"));
            let count = admin::framework_commands(&workspace).len();
            println!("{count} framework and app commands cached");
            Ok(ExitCode::from(u8::from(count == 0)))
        }
        _ => {
            eprintln!(
                "usage: rbench self adopt [--json]|assets [--write] [--check] [--json]|inspect|doctor [--json]|completion bash|zsh|theme|refresh-commands"
            );
            Ok(ExitCode::from(2))
        }
    }
}

/// Read-only inspection (first slice of ENV-02): writes nothing, not even the operations log.
fn inspect(args: &[String]) -> Result<ExitCode, String> {
    let workspace = current_workspace()?;
    let site_flag = dispatch::scan_args(args, &[]).site;
    let selection = selection_for(&workspace, site_flag.as_deref())?;
    let python = workspace.python();
    let report = json!({
        "workspace": workspace.root().display().to_string(),
        "python": python.display().to_string(),
        "python_exists": python.exists(),
        "apps": workspace.apps().map_err(|err| err.to_string())?,
        "sites": workspace.sites().map_err(|err| err.to_string())?,
        "default_site": workspace.default_site().map_err(|err| err.to_string())?,
        "selection": {
            "sites": selection.sites,
            "source": selection.source.as_str(),
            "warning": selection.warning,
        },
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|err| err.to_string())?
    );
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use bench_protocol::Provider;

    #[test]
    fn cli03_forwarded_calls_name_the_helper_that_serves_them() {
        let dir = std::env::temp_dir().join(format!("rbench-provider-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("apps/frappe")).unwrap();
        let file = dir.join("apps/frappe/pyproject.toml");
        for (text, expected) in [
            (
                "[build-system]\nrequires = [\"flit_core >=3.12,<4\"]\nbuild-backend = \"flit_core.buildapi\"\n",
                Provider::Reference,
            ),
            (
                "[build-system]\nrequires = [\"maturin>=1.9,<2\"]\nbuild-backend = \"maturin\"\n",
                Provider::Replacement,
            ),
            (
                "[build-system]\nbuild-backend = \"setuptools.build_meta\"\n",
                Provider::Unknown,
            ),
        ] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(super::framework_provider(&dir), expected, "{text}");
        }
        std::fs::remove_file(&file).unwrap();
        assert_eq!(super::framework_provider(&dir), Provider::Unknown);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
