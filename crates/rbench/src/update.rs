//! `rbench update`: a journaled update (UPD-01..06).
//!
//! The reference runs its stages straight through with no record and no
//! recovery: a failure after maintenance mode is switched on leaves it on,
//! apps can end at mixed commits, and the dirty-tree check runs only after
//! the backup (`bench/utils/bench.py:441-520`, `bench/app.py:977-1050`).
//!
//! Here every check that can refuse the update runs first, the plan is written
//! to a journal before anything changes, each step is recorded as it starts
//! and ends, and an interrupted or failed update can be resumed or rolled back
//! from a new shell.

use crate::ops::{self, OpError};
use bench_workspace::Workspace;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const JOURNAL_DIR: &str = "logs/rbench-update";
const LOCK_FILE: &str = "config/rbench-update.lock";
pub const UPDATE_OPTIONS: [&str; 15] = [
    "--pull",
    "--patch",
    "--build",
    "--requirements",
    "--apps",
    "--no-backup",
    "--reset",
    "--force",
    "--restart-supervisor",
    "--restart-systemd",
    "--dry-run",
    "--resume",
    "--rollback",
    "--status",
    "--no-compile",
];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pending,
    Running,
    Done,
    Failed,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Running,
    Failed,
    Finished,
    RolledBack,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AppPlan {
    pub name: String,
    pub remote: String,
    pub branch: String,
    /// Commit before the update; rollback returns here.
    pub from: String,
    /// Commit the update moves to.
    pub to: String,
    /// How the working tree gets there: `fast-forward`, `rebase` or `reset`.
    pub method: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// `maintenance-on`, `backup`, `pull`, `requirements`, `migrate`, `build`, `reload`, `maintenance-off`.
    pub kind: String,
    /// The app or site the step is for, if any.
    pub target: Option<String>,
    pub status: Status,
    pub detail: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Journal {
    pub operation_id: String,
    pub command: Vec<String>,
    pub state: State,
    /// `maintenance_mode` and `pause_scheduler` as they were, to put back afterwards.
    pub prior_config: BTreeMap<String, Value>,
    pub apps: Vec<AppPlan>,
    pub sites: Vec<String>,
    pub restart_supervisor: bool,
    pub steps: Vec<Step>,
}

impl Journal {
    fn path(&self, root: &Path) -> PathBuf {
        root.join(JOURNAL_DIR)
            .join(format!("{}.json", self.operation_id))
    }

    /// Write the journal so that a crash leaves either the old or the new file.
    fn save(&self, root: &Path) -> Result<(), OpError> {
        let path = self.path(root);
        fs::create_dir_all(root.join(JOURNAL_DIR)).map_err(|e| fail("journal folder", e))?;
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, ops::to_json(self, b" ")).map_err(|e| fail("journal", e))?;
        fs::rename(&temporary, &path).map_err(|e| fail("journal", e))
    }

    fn migrated_sites(&self) -> Vec<&str> {
        self.steps
            .iter()
            .filter(|s| s.kind == "migrate" && s.status != Status::Pending)
            .filter_map(|s| s.target.as_deref())
            .collect()
    }
}

/// The newest database backup of a site, relative to the bench's `sites` folder
/// (where the framework's `restore` looks).
fn newest_backup(root: &Path, site: &str) -> Option<String> {
    let dir = root
        .join("sites")
        .join(site)
        .join("private")
        .join("backups");
    let newest = fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".sql.gz"))
        .max_by_key(|entry| entry.metadata().and_then(|m| m.modified()).ok())?;
    Some(format!(
        "{site}/private/backups/{}",
        newest.file_name().to_string_lossy()
    ))
}

fn fail(context: &str, err: impl std::fmt::Display) -> OpError {
    OpError::Failed(format!("{context}: {err}"))
}

/// The most recent journal, if any.
fn latest_journal(root: &Path) -> Option<Journal> {
    let mut files: Vec<PathBuf> = fs::read_dir(root.join(JOURNAL_DIR))
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    serde_json::from_str(&fs::read_to_string(files.pop()?).ok()?).ok()
}

// ----------------------------------------------------------------------- lock

struct Lock(PathBuf);

impl Lock {
    /// One update per bench (UPD-03). A lock whose owner is gone is taken over.
    fn take(root: &Path) -> Result<Lock, OpError> {
        let path = root.join(LOCK_FILE);
        if let Some(pid) = fs::read_to_string(&path)
            .ok()
            .and_then(|text| text.trim().parse::<i32>().ok())
        {
            if crate::supervise::alive(pid) && pid != std::process::id() as i32 {
                return Err(OpError::Failed(format!(
                    "another rbench update is running on this bench (pid {pid}); nothing was run."
                )));
            }
        }
        fs::write(&path, std::process::id().to_string()).map_err(|e| fail("update lock", e))?;
        Ok(Lock(path))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

// --------------------------------------------------------------------- config

fn read_config(root: &Path) -> Map<String, Value> {
    fs::read_to_string(root.join("sites/common_site_config.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Set or remove keys in `common_site_config.json`, written as Bench writes it
/// (sorted keys, one-space indent).
fn write_config(root: &Path, changes: &BTreeMap<String, Value>) -> Result<(), OpError> {
    let mut config: BTreeMap<String, Value> = read_config(root).into_iter().collect();
    for (key, value) in changes {
        if value.is_null() {
            config.remove(key);
        } else {
            config.insert(key.clone(), value.clone());
        }
    }
    fs::write(
        root.join("sites/common_site_config.json"),
        ops::to_json(&config, b" "),
    )
    .map_err(|e| fail("common_site_config.json", e))
}

fn truthy(value: Option<&Value>) -> bool {
    value.is_some_and(|v| v.as_bool().unwrap_or(false) || v.as_u64().unwrap_or(0) != 0)
}

// ------------------------------------------------------------------- planning

struct Options {
    pull: bool,
    patch: bool,
    build: bool,
    requirements: bool,
    apps: Option<Vec<String>>,
    backup: bool,
    reset: bool,
    force: bool,
    restart_supervisor: bool,
    dry_run: bool,
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    ops::capture(dir, "git", args)
}

fn major(version: &str) -> Option<u64> {
    version
        .split('.')
        .next()?
        .trim_start_matches('v')
        .parse()
        .ok()
}

/// Everything that can refuse the update, checked before anything changes
/// (UPD-01), plus the fetch that tells where each app would move to.
fn plan_apps(
    root: &Path,
    options: &Options,
    config: &Map<String, Value>,
) -> Result<Vec<AppPlan>, OpError> {
    let listed: Vec<String> = fs::read_to_string(root.join("sites/apps.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .filter(|line| !line.is_empty())
        .collect();
    if let Some(unknown) = options
        .apps
        .iter()
        .flatten()
        .find(|app| !listed.contains(app))
    {
        let hint = crate::dispatch::suggest(unknown, listed.iter().map(String::as_str))
            .map(|close| format!(" Did you mean {close}?"))
            .unwrap_or_default();
        return Err(OpError::Usage(format!(
            "no app named {unknown} in this bench.{hint} Nothing was run."
        )));
    }
    let excluded = fs::read_to_string(root.join("sites/excluded_apps.txt")).unwrap_or_default();
    let mut plans = Vec::new();
    for app in &listed {
        if options
            .apps
            .as_ref()
            .is_some_and(|only| !only.contains(app))
            || excluded.lines().any(|line| line == app)
        {
            continue;
        }
        let dir = root.join("apps").join(app);
        if !dir.join(".git").exists() {
            println!("Skipping {app}: not a git repository.");
            continue;
        }
        // Only changes to tracked files block an update. Untracked files (caches,
        // build output) are left alone, and git itself refuses if one is in the way.
        let dirty = git(&dir, &["status", "--porcelain", "--untracked-files=no"])
            .map_err(|e| fail(app, e))?;
        if !dirty.is_empty() && !options.reset {
            return Err(OpError::Failed(format!(
                "app {app} has local changes that are not committed; nothing was changed.\n\
                 Commit or stash them, or discard them on purpose with: rbench update --reset"
            )));
        }
        let branch = git(&dir, &["symbolic-ref", "-q", "--short", "HEAD"]).map_err(|_| {
            OpError::Failed(format!(
                "app {app} is not on a branch (detached HEAD); nothing was changed."
            ))
        })?;
        let remotes = git(&dir, &["remote"]).map_err(|e| fail(app, e))?;
        let Some(remote) = remotes
            .lines()
            .find(|r| *r == "upstream")
            .or_else(|| remotes.lines().next())
        else {
            println!("Skipping {app}: it has no git remote.");
            continue;
        };
        let from = git(&dir, &["rev-parse", "HEAD"]).map_err(|e| fail(app, e))?;
        let tracking = git(
            &dir,
            &[
                "rev-parse",
                "-q",
                "--verify",
                &format!("refs/remotes/{remote}/{branch}"),
            ],
        )
        .ok();
        let shallow =
            git(&dir, &["rev-parse", "--is-shallow-repository"]).is_ok_and(|out| out == "true");

        // A shallow clone with no local commits can move with a depth-1 fetch.
        // Anything else needs history to fast-forward or rebase.
        let unchanged_locally = tracking.as_deref() == Some(from.as_str());
        let quick = shallow && (options.reset || unchanged_locally);
        let fetch: Vec<&str> = if quick {
            vec!["fetch", "--depth=1", "--no-tags", remote, &branch]
        } else if shallow {
            println!("Unshallowing {app} (it has local commits)...");
            vec!["fetch", "--unshallow", remote, &branch]
        } else {
            vec!["fetch", "--no-tags", remote, &branch]
        };
        println!("$ git {}  ({app})", fetch.join(" "));
        git(&dir, &fetch).map_err(|err| {
            OpError::Failed(format!(
                "cannot fetch {app} from {remote}: {err}\nNothing was changed."
            ))
        })?;
        let to = git(&dir, &["rev-parse", "FETCH_HEAD"]).map_err(|e| fail(app, e))?;

        let old = ops::current_version(&dir, app);
        let new = git(&dir, &["show", &format!("{to}:{app}/__init__.py")])
            .ok()
            .and_then(|source| ops::version_from_source(&source));
        if let (Some(old), Some(new)) = (
            old.as_deref().and_then(major),
            new.as_deref().and_then(major),
        ) {
            if new != old && !options.force {
                return Err(OpError::Failed(format!(
                    "this update would move {app} from version {old} to version {new}, a major upgrade; nothing was changed.\n\
                     Read the upgrade notes first, then confirm with: rbench update --force"
                )));
            }
        }
        let method = if options.reset || quick {
            "reset"
        } else if truthy(config.get("rebase_on_pull")) {
            "rebase"
        } else {
            "fast-forward"
        };
        plans.push(AppPlan {
            name: app.clone(),
            remote: remote.to_owned(),
            branch,
            from,
            to,
            method: method.to_owned(),
        });
    }
    Ok(plans)
}

fn step(kind: &str, target: Option<&str>) -> Step {
    Step {
        kind: kind.to_owned(),
        target: target.map(str::to_owned),
        status: Status::Pending,
        detail: None,
    }
}

fn plan_steps(
    options: &Options,
    apps: &[AppPlan],
    all_apps: &[String],
    sites: &[String],
) -> Vec<Step> {
    let mut steps = vec![step("maintenance-on", None)];
    if options.backup {
        steps.extend(sites.iter().map(|site| step("backup", Some(site))));
    }
    if options.pull {
        steps.extend(
            apps.iter()
                .filter(|app| app.from != app.to)
                .map(|app| step("pull", Some(&app.name))),
        );
    }
    if options.requirements {
        steps.extend(all_apps.iter().map(|app| step("requirements", Some(app))));
    }
    if options.patch {
        steps.extend(sites.iter().map(|site| step("migrate", Some(site))));
    }
    if options.build {
        steps.push(step("build", None));
    }
    steps.push(step("reload", None));
    steps.push(step("maintenance-off", None));
    steps
}

// ------------------------------------------------------------------ execution

fn helper(workspace: &Workspace, args: &[&str]) -> Result<(), String> {
    println!("$ bench {}", args.join(" "));
    let status = Command::new(workspace.python())
        .args(["-m", "frappe.utils.bench_helper", "frappe"])
        .args(args)
        .current_dir(workspace.sites_dir())
        .status()
        .map_err(|err| format!("cannot run the frappe helper: {err}"))?;
    // A child killed by a signal has no code; that is a failure, not a success.
    if status.success() {
        Ok(())
    } else {
        Err(format!("bench {} ended with {status}", args.join(" ")))
    }
}

fn run_step(
    workspace: &Workspace,
    journal: &Journal,
    step: &Step,
) -> Result<Option<String>, String> {
    let root = workspace.root();
    let target = step.target.as_deref().unwrap_or_default();
    match step.kind.as_str() {
        "maintenance-on" => {
            let on = BTreeMap::from([
                ("maintenance_mode".to_owned(), json!(1)),
                ("pause_scheduler".to_owned(), json!(1)),
            ]);
            write_config(root, &on).map_err(|e| e.to_string())?;
            Ok(None)
        }
        "maintenance-off" => {
            write_config(root, &journal.prior_config).map_err(|e| e.to_string())?;
            Ok(None)
        }
        // The file is recorded so a rollback can name it.
        "backup" => {
            helper(workspace, &["--site", target, "backup"]).map(|()| newest_backup(root, target))
        }
        "migrate" => helper(workspace, &["--site", target, "migrate"]).map(|()| None),
        "build" => helper(workspace, &["build"]).map(|()| None),
        "pull" => {
            let plan = journal
                .apps
                .iter()
                .find(|app| app.name == target)
                .ok_or("app is not in the plan")?;
            let dir = root.join("apps").join(target);
            let args: Vec<&str> = match plan.method.as_str() {
                "reset" => vec!["reset", "--hard", &plan.to],
                "rebase" => vec!["rebase", &plan.to],
                _ => vec!["merge", "--ff-only", &plan.to],
            };
            ops::exec(&dir, "git", &args)?;
            let _ = Command::new("find")
                .args([".", "-name", "*.pyc", "-delete"])
                .current_dir(&dir)
                .status();
            Ok(Some(format!(
                "{} -> {}",
                &plan.from[..plan.from.len().min(10)],
                &plan.to[..plan.to.len().min(10)]
            )))
        }
        "requirements" => install_requirements(workspace, target).map(|()| None),
        "reload" => {
            // Supervisor groups are restarted only when the update was asked to, or
            // the bench is configured for it; `rbench start` is always told to reload.
            match crate::supervise::reload(workspace, false, false, journal.restart_supervisor) {
                Ok(()) => Ok(None),
                // With nothing running there is nothing to reload; that is not a failed update.
                Err(OpError::Failed(message)) if message.starts_with("nothing to restart") => {
                    Ok(Some("no running processes to reload".to_owned()))
                }
                Err(err) => Err(err.to_string()),
            }
        }
        other => Err(format!("unknown step {other}")),
    }
}

fn install_requirements(workspace: &Workspace, app: &str) -> Result<(), String> {
    let root = workspace.root();
    let dir = root.join("apps").join(app);
    let (path, python) = (
        dir.to_string_lossy().into_owned(),
        workspace.python().to_string_lossy().into_owned(),
    );
    if ops::use_uv() {
        ops::exec(
            root,
            "uv",
            &[
                "pip", "install", "--quiet", "-e", &path, "--python", &python,
            ],
        )?;
    } else {
        ops::exec(
            root,
            &python,
            &["-m", "pip", "install", "--quiet", "--upgrade", "-e", &path],
        )?;
    }
    if dir.join("package.json").is_file() {
        ops::exec(&dir, "yarn", &["install", "--check-files"])?;
    }
    Ok(())
}

/// Run every step that is not done yet, recording each as it starts and ends.
fn execute(workspace: &Workspace, journal: &mut Journal) -> Result<(), OpError> {
    let root = workspace.root().to_path_buf();
    journal.state = State::Running;
    for index in 0..journal.steps.len() {
        if journal.steps[index].status == Status::Done {
            continue;
        }
        let current = journal.steps[index].clone();
        let label = match &current.target {
            Some(target) => format!("{} {target}", current.kind),
            None => current.kind.clone(),
        };
        println!("\n[{}/{}] {label}", index + 1, journal.steps.len());
        journal.steps[index].status = Status::Running;
        journal.save(&root)?;
        match run_step(workspace, journal, &current) {
            Ok(detail) => {
                journal.steps[index].status = Status::Done;
                journal.steps[index].detail = detail;
                journal.save(&root)?;
            }
            Err(message) => {
                journal.steps[index].status = Status::Failed;
                journal.steps[index].detail = Some(message.clone());
                journal.state = State::Failed;
                journal.save(&root)?;
                return Err(after_failure(workspace, journal, &label, &message));
            }
        }
    }
    let _ = ops::sync_states(&root, None);
    journal.state = State::Finished;
    journal.save(&root)
}

/// Decide what a failure leaves behind. Before any site is migrated nothing is
/// irreversible, so the code goes back by itself. After that, the bench stays
/// in maintenance mode and the operator chooses.
fn after_failure(
    workspace: &Workspace,
    journal: &mut Journal,
    label: &str,
    message: &str,
) -> OpError {
    let id = journal.operation_id.clone();
    if journal.migrated_sites().is_empty() {
        println!("\n{label} failed before any site was migrated; undoing the update.");
        return match rollback(workspace, journal) {
            Ok(()) => OpError::Failed(format!(
                "update {id} failed at {label} and was rolled back: {message}\nThe bench is as it was before the update."
            )),
            Err(err) => OpError::Failed(format!(
                "update {id} failed at {label}: {message}\nThe automatic rollback also failed: {err}\n\
                 The bench is in maintenance mode. Fix the cause, then run: rbench update --rollback"
            )),
        };
    }
    OpError::Failed(format!(
        "update {id} failed at {label}: {message}\n\
         The bench stays in maintenance mode so no site serves a half-updated state.\n\
         Sites already migrated or partly migrated: {}\n\
         Fix the cause and continue with:  rbench update --resume\n\
         Or return the code to the old commits with:  rbench update --rollback",
        journal.migrated_sites().join(", ")
    ))
}

/// Put the apps back on their recorded commits and restore the config.
/// Databases are not touched: a migrated site keeps its migrated schema.
fn rollback(workspace: &Workspace, journal: &mut Journal) -> Result<(), OpError> {
    let root = workspace.root().to_path_buf();
    let pulled: Vec<AppPlan> = journal
        .apps
        .iter()
        .filter(|app| {
            journal.steps.iter().any(|s| {
                s.kind == "pull"
                    && s.target.as_deref() == Some(&app.name)
                    && s.status != Status::Pending
            })
        })
        .cloned()
        .collect();
    for app in &pulled {
        let dir = root.join("apps").join(&app.name);
        let _ = git(&dir, &["rebase", "--abort"]);
        ops::exec(&dir, "git", &["reset", "--hard", &app.from]).map_err(OpError::Failed)?;
    }
    let reinstall = journal
        .steps
        .iter()
        .any(|s| s.kind == "requirements" && s.status != Status::Pending);
    if reinstall {
        for app in &pulled {
            install_requirements(workspace, &app.name).map_err(OpError::Failed)?;
        }
    }
    if journal
        .steps
        .iter()
        .any(|s| s.kind == "build" && s.status != Status::Pending)
    {
        helper(workspace, &["build"]).map_err(OpError::Failed)?;
    }
    let migrated: Vec<String> = journal
        .migrated_sites()
        .iter()
        .map(|s| s.to_string())
        .collect();
    if migrated.is_empty() {
        write_config(&root, &journal.prior_config)?;
    } else {
        println!(
            "\nThese sites were migrated and their databases were NOT rolled back: {}\n\
             The old code may not work with the new schema, so the bench stays in maintenance mode.\n\
             Restore each from the backup taken at the start of this update:",
            migrated.join(", ")
        );
        for site in &migrated {
            let backup = journal
                .steps
                .iter()
                .find(|s| s.kind == "backup" && s.target.as_deref() == Some(site))
                .and_then(|s| s.detail.clone());
            match backup {
                Some(file) => println!("  rbench --site {site} restore {file}"),
                None => println!(
                    "  rbench --site {site} restore <backup file>   (this update took no backup of it)"
                ),
            }
        }
        println!("then switch maintenance off with:  rbench set-config -g maintenance_mode 0");
    }
    let _ = ops::sync_states(&root, None);
    journal.state = State::RolledBack;
    journal.save(&root)
}

// ---------------------------------------------------------------------- entry

fn print_plan(journal: &Journal) {
    println!("\nUpdate {}", journal.operation_id);
    for app in &journal.apps {
        if app.from == app.to {
            println!(
                "  {:<12} up to date at {}",
                app.name,
                &app.from[..app.from.len().min(10)]
            );
        } else {
            println!(
                "  {:<12} {} -> {}  ({} from {}/{})",
                app.name,
                &app.from[..app.from.len().min(10)],
                &app.to[..app.to.len().min(10)],
                app.method,
                app.remote,
                app.branch
            );
        }
    }
    println!(
        "  sites: {}",
        if journal.sites.is_empty() {
            "none".to_owned()
        } else {
            journal.sites.join(", ")
        }
    );
    for (index, step) in journal.steps.iter().enumerate() {
        let mark = match step.status {
            Status::Done => "done",
            Status::Running => "interrupted",
            Status::Failed => "FAILED",
            Status::Pending => "to do",
        };
        println!(
            "  {:>2}. {:<11} {:<15} {}{}",
            index + 1,
            mark,
            step.kind,
            step.target.as_deref().unwrap_or(""),
            step.detail
                .as_deref()
                .map(|d| format!("  [{}]", d.lines().next().unwrap_or("")))
                .unwrap_or_default()
        );
    }
}

pub fn update(
    workspace: &Workspace,
    args: &[String],
    full_command: &[String],
) -> Result<(), OpError> {
    let mut options = Options {
        pull: false,
        patch: false,
        build: false,
        requirements: false,
        apps: None,
        backup: true,
        reset: false,
        force: false,
        restart_supervisor: false,
        dry_run: false,
    };
    let mut mode = "run";
    let mut restart_systemd = false;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--pull" => options.pull = true,
            "--patch" => options.patch = true,
            "--build" => options.build = true,
            "--requirements" => options.requirements = true,
            "--no-backup" => options.backup = false,
            "--reset" => options.reset = true,
            "--force" => options.force = true,
            "--restart-supervisor" => options.restart_supervisor = true,
            "--restart-systemd" => restart_systemd = true,
            "--no-compile" => {}
            "--dry-run" => options.dry_run = true,
            "--resume" => mode = "resume",
            "--rollback" => mode = "rollback",
            "--status" => mode = "status",
            "--apps" => {
                let value = iter
                    .next()
                    .ok_or_else(|| OpError::Usage("option --apps requires a value".to_owned()))?;
                options.apps = Some(
                    value
                        .split([',', ' '])
                        .filter(|a| !a.is_empty())
                        .map(str::to_owned)
                        .collect(),
                );
            }
            other => {
                let hint = crate::dispatch::suggest(other, UPDATE_OPTIONS)
                    .map(|close| format!(" Did you mean {close}?"))
                    .unwrap_or_default();
                return Err(OpError::Usage(format!(
                    "no such option for update: {other}.{hint} Nothing was run."
                )));
            }
        }
    }
    // Unsafe or meaningless combinations are refused, not ignored (UPD-02).
    if mode != "run" && args.len() > 1 {
        return Err(OpError::Usage(format!(
            "--{mode} takes no other options. Nothing was run."
        )));
    }
    if !(options.pull || options.patch || options.build || options.requirements) {
        (
            options.pull,
            options.patch,
            options.build,
            options.requirements,
        ) = (true, true, true, true);
    }
    if options.apps.is_some() && !options.pull {
        return Err(OpError::Usage("--apps only chooses which apps are pulled; use it with --pull or a full update. Nothing was run.".to_owned()));
    }
    if options.reset && !options.pull {
        return Err(OpError::Usage(
            "--reset only applies when pulling. Nothing was run.".to_owned(),
        ));
    }
    if !options.backup && options.patch && !options.force && !options.dry_run {
        return Err(OpError::Usage(
            "--no-backup with a migration leaves no way back if it fails. Add --force to confirm. Nothing was run.".to_owned(),
        ));
    }

    let root = workspace.root().to_path_buf();
    let unfinished =
        latest_journal(&root).filter(|j| matches!(j.state, State::Running | State::Failed));

    if mode == "status" {
        match latest_journal(&root) {
            Some(journal) => {
                print_plan(&journal);
                println!("  state: {:?}", journal.state);
            }
            None => println!("No update has been recorded for this bench."),
        }
        return Ok(());
    }
    if mode != "run" {
        let Some(mut journal) = unfinished else {
            return Err(OpError::Failed(format!(
                "there is no unfinished update to {}.",
                mode
            )));
        };
        let _lock = Lock::take(&root)?;
        print_plan(&journal);
        return if mode == "resume" {
            println!("\nResuming update {}.", journal.operation_id);
            execute(workspace, &mut journal)
                .map(|()| println!("\nUpdate {} finished.", journal.operation_id))
        } else {
            println!("\nRolling back update {}.", journal.operation_id);
            rollback(workspace, &mut journal)
                .map(|()| println!("\nUpdate {} rolled back.", journal.operation_id))
        };
    }
    if let Some(journal) = unfinished {
        return Err(OpError::Failed(format!(
            "update {} did not finish; nothing was run.\nContinue it with:  rbench update --resume\nOr undo it with:   rbench update --rollback\nSee it with:      rbench update --status",
            journal.operation_id
        )));
    }

    let config = read_config(&root);
    if truthy(config.get("release_bench")) {
        return Err(OpError::Failed(
            "Release bench detected, cannot update!".to_owned(),
        ));
    }
    let _lock = if options.dry_run {
        None
    } else {
        Some(Lock::take(&root)?)
    };
    let sites = workspace.sites().map_err(|e| fail("sites", e))?;
    if options.backup && !options.dry_run {
        for site in &sites {
            let private = workspace.sites_dir().join(site).join("private");
            let probe = private.join("backups");
            let target = if probe.exists() { probe } else { private };
            if !Command::new("test")
                .arg("-w")
                .arg(&target)
                .status()
                .is_ok_and(|s| s.success())
            {
                return Err(OpError::Failed(format!(
                    "cannot write backups for {site} in {}; nothing was changed.",
                    target.display()
                )));
            }
        }
    }
    let apps = if options.pull {
        plan_apps(&root, &options, &config)?
    } else {
        Vec::new()
    };
    let all_apps: Vec<String> = fs::read_to_string(root.join("sites/apps.txt"))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    let prior_config = ["maintenance_mode", "pause_scheduler"]
        .into_iter()
        .map(|key| {
            (
                key.to_owned(),
                config.get(key).cloned().unwrap_or(Value::Null),
            )
        })
        .collect();
    let mut journal = Journal {
        operation_id: bench_protocol::new_operation_id(),
        command: bench_protocol::redact_args(full_command),
        state: State::Running,
        prior_config,
        steps: plan_steps(&options, &apps, &all_apps, &sites),
        apps,
        sites,
        restart_supervisor: options.restart_supervisor,
    };
    print_plan(&journal);
    if options.dry_run {
        println!("\nDry run: nothing was changed.");
        return Ok(());
    }
    journal.save(&root)?;
    execute(workspace, &mut journal)?;
    println!("\nUpdate {} finished.", journal.operation_id);
    if restart_systemd {
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        println!("rbench does not call sudo. Restart the systemd units with:  sudo systemctl restart {name}.target");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_workspace::testing::TempBench;

    fn options() -> Options {
        Options {
            pull: true,
            patch: true,
            build: true,
            requirements: true,
            apps: None,
            backup: true,
            reset: false,
            force: false,
            restart_supervisor: false,
            dry_run: false,
        }
    }

    fn plan(name: &str, from: &str, to: &str) -> AppPlan {
        AppPlan {
            name: name.into(),
            remote: "upstream".into(),
            branch: "main".into(),
            from: from.into(),
            to: to.into(),
            method: "fast-forward".into(),
        }
    }

    #[test]
    fn steps_are_ordered_and_skip_apps_that_do_not_move() {
        let apps = [plan("frappe", "a", "a"), plan("erpnext", "a", "b")];
        let all = ["frappe".to_owned(), "erpnext".to_owned()];
        let sites = ["one".to_owned(), "two".to_owned()];
        let kinds: Vec<String> = plan_steps(&options(), &apps, &all, &sites)
            .iter()
            .map(|s| format!("{}:{}", s.kind, s.target.as_deref().unwrap_or("")))
            .collect();
        assert_eq!(
            kinds,
            [
                "maintenance-on:",
                "backup:one",
                "backup:two",
                "pull:erpnext",
                "requirements:frappe",
                "requirements:erpnext",
                "migrate:one",
                "migrate:two",
                "build:",
                "reload:",
                "maintenance-off:"
            ]
        );
    }

    #[test]
    fn config_changes_keep_other_keys_and_null_removes() {
        let bench = TempBench::new();
        bench.write(
            "sites/common_site_config.json",
            r#"{"webserver_port": 8000, "maintenance_mode": 1}"#,
        );
        let changes = BTreeMap::from([
            ("maintenance_mode".to_owned(), Value::Null),
            ("pause_scheduler".to_owned(), json!(1)),
        ]);
        write_config(&bench.root, &changes).unwrap();
        assert_eq!(
            fs::read_to_string(bench.path("sites/common_site_config.json")).unwrap(),
            "{\n \"pause_scheduler\": 1,\n \"webserver_port\": 8000\n}"
        );
    }

    #[test]
    fn journal_round_trips_and_the_latest_is_found() {
        let bench = TempBench::new();
        let mut journal = Journal {
            operation_id: "op-1".into(),
            command: vec!["update".into()],
            state: State::Failed,
            prior_config: BTreeMap::new(),
            apps: vec![plan("frappe", "a", "b")],
            sites: vec!["one".into()],
            restart_supervisor: false,
            steps: vec![step("migrate", Some("one"))],
        };
        journal.steps[0].status = Status::Failed;
        journal.save(&bench.root).unwrap();
        let found = latest_journal(&bench.root).unwrap();
        assert_eq!(found.state, State::Failed);
        assert_eq!(found.migrated_sites(), ["one"]);
        assert_eq!(found.apps, journal.apps);
    }

    #[test]
    fn unsafe_combinations_and_typos_are_refused_before_anything_runs() {
        let bench = TempBench::new();
        let workspace = Workspace::discover(&bench.root).unwrap();
        for bad in [
            vec!["--build", "--apps", "frappe"],
            vec!["--build", "--reset"],
            vec!["--no-backup"],
            vec!["--resume", "--pull"],
            vec!["--pul"],
        ] {
            let args: Vec<String> = bad.iter().map(|s| s.to_string()).collect();
            let err = update(&workspace, &args, &args).unwrap_err();
            assert_eq!(err.exit_code(), 2, "{bad:?}: {err}");
        }
        assert!(!bench.path(JOURNAL_DIR).exists());
        assert!(!bench.path(LOCK_FILE).exists());
    }

    #[test]
    fn a_second_update_is_refused_while_one_is_unfinished() {
        let bench = TempBench::new();
        let workspace = Workspace::discover(&bench.root).unwrap();
        Journal {
            operation_id: "op-9".into(),
            command: vec![],
            state: State::Failed,
            prior_config: BTreeMap::new(),
            apps: vec![],
            sites: vec![],
            restart_supervisor: false,
            steps: vec![],
        }
        .save(&bench.root)
        .unwrap();
        let err = update(&workspace, &[], &[]).unwrap_err();
        assert!(err.to_string().contains("--resume"), "{err}");
    }

    #[test]
    fn major_versions_are_read() {
        assert_eq!(major("16.66.0"), Some(16));
        assert_eq!(major("v17.0.0-dev"), Some(17));
        assert_eq!(major("x"), None);
    }
}
