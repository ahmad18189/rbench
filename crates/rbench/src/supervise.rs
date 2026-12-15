//! `start`, `restart` and `socketio`.
//!
//! The reference `start` hands the Procfile to honcho, a Python process
//! manager (`bench/utils/system.py:149-168`). rbench runs the Procfile itself,
//! which also lets `restart` work on a development bench: the reference can
//! only do that through overmind, supervisor or systemd
//! (`bench/bench.py:149-158`, `bench/utils/bench.py:318-390`).

use crate::ops::OpError;
use bench_workspace::Workspace;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

const PID_FILE: &str = "config/pids/rbench-start.pid";
/// How long a process gets to stop after SIGTERM before SIGKILL, as in honcho.
const KILL_WAIT: Duration = Duration::from_secs(5);

const GOT_INT: usize = 1;
const GOT_TERM: usize = 2;
const GOT_HUP: usize = 4;
const GOT_USR1: usize = 8;
static SIGNALS: AtomicUsize = AtomicUsize::new(0);

extern "C" fn on_signal(signal: libc::c_int) {
    let bit = match signal {
        libc::SIGINT => GOT_INT,
        libc::SIGTERM => GOT_TERM,
        libc::SIGHUP => GOT_HUP,
        _ => GOT_USR1,
    };
    SIGNALS.fetch_or(bit, Ordering::SeqCst);
}

fn install_handlers() {
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGUSR1] {
        // SAFETY: the handler only performs an atomic store, which is async-signal-safe.
        unsafe {
            libc::signal(
                signal,
                on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t,
            );
        }
    }
}

pub(crate) fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    pid > 0 && unsafe { libc::kill(pid, 0) } == 0
}

fn signal_group(pid: u32, signal: libc::c_int) {
    // SAFETY: plain kill(2) on a process group this manager created.
    unsafe {
        libc::kill(-(pid as i32), signal);
    }
}

fn clock() -> String {
    // SAFETY: time and localtime_r are given valid pointers to local storage.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut parts: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut parts);
        format!(
            "{:02}:{:02}:{:02}",
            parts.tm_hour, parts.tm_min, parts.tm_sec
        )
    }
}

// ------------------------------------------------------------------- Procfile

/// `name: command` lines; anything else is ignored, as honcho does.
pub fn parse_procfile(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (name, command) = line.split_once(':')?;
            let valid = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            (valid && !command.trim().is_empty())
                .then(|| (name.to_owned(), command.trim().to_owned()))
        })
        .collect()
}

/// `web=2,worker=3`; types not named run once.
pub fn parse_concurrency(spec: &str) -> Result<BTreeMap<String, usize>, OpError> {
    spec.split(',')
        .filter(|part| !part.is_empty())
        .map(|part| {
            part.split_once('=')
                .and_then(|(name, count)| Some((name.to_owned(), count.parse().ok()?)))
                .ok_or_else(|| {
                    OpError::Usage(format!(
                        "bad concurrency {part:?}; use name=count, for example web=2"
                    ))
                })
        })
        .collect()
}

/// Procfile commands call `bench`. Point that word at this executable so the
/// processes do not depend on another `bench` being on PATH.
fn own_bench(command: &str, exe: &Path) -> String {
    match command
        .strip_prefix("bench")
        .filter(|rest| rest.starts_with([' ', '\t']))
    {
        Some(rest) => format!(
            "'{}'{rest}",
            exe.display().to_string().replace('\'', "'\\''")
        ),
        None => command.to_owned(),
    }
}

// -------------------------------------------------------------------- manager

struct Proc {
    name: String,
    kind: String,
    command: String,
    port: usize,
    child: Option<Child>,
}

enum Event {
    Line(usize, String),
}

struct Manager {
    root: PathBuf,
    procs: Vec<Proc>,
    dev: bool,
    prefix: bool,
    width: usize,
    lines: Sender<Event>,
}

impl Manager {
    fn say(&self, who: &str, text: &str) {
        let mut out = std::io::stdout().lock();
        let _ = if self.prefix {
            writeln!(
                out,
                "{} {:<width$} | {}",
                clock(),
                who,
                text,
                width = self.width
            )
        } else {
            writeln!(out, "{text}")
        };
        let _ = out.flush();
    }

    fn spawn(&mut self, index: usize) -> Result<(), OpError> {
        let proc = &self.procs[index];
        let mut command = Command::new("sh");
        command
            .arg("-c")
            .arg(format!("exec 2>&1\n{}", proc.command))
            .current_dir(&self.root)
            .env("PYTHONUNBUFFERED", "true")
            .env("PORT", proc.port.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .process_group(0);
        if self.dev {
            command.env("DEV_SERVER", "true");
        }
        let mut child = command
            .spawn()
            .map_err(|err| OpError::Failed(format!("cannot start {}: {err}", proc.name)))?;
        let stdout = child.stdout.take().expect("stdout was piped");
        let lines = self.lines.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut buffer = Vec::new();
            while reader
                .read_until(b'\n', &mut buffer)
                .is_ok_and(|read| read > 0)
            {
                let text = String::from_utf8_lossy(&buffer)
                    .trim_end_matches(['\n', '\r'])
                    .to_owned();
                if lines.send(Event::Line(index, text)).is_err() {
                    break;
                }
                buffer.clear();
            }
        });
        self.say(
            "system",
            &format!("{} started (pid={})", proc.name, child.id()),
        );
        self.procs[index].child = Some(child);
        Ok(())
    }

    /// SIGTERM the chosen processes, SIGKILL any still running after the wait.
    fn stop(&mut self, chosen: &[usize]) {
        for &index in chosen {
            if let Some(child) = &self.procs[index].child {
                self.say(
                    "system",
                    &format!(
                        "sending SIGTERM to {} (pid {})",
                        self.procs[index].name,
                        child.id()
                    ),
                );
                signal_group(child.id(), libc::SIGTERM);
            }
        }
        let deadline = Instant::now() + KILL_WAIT;
        loop {
            let mut running = false;
            for &index in chosen {
                let exited = match self.procs[index].child.as_mut() {
                    Some(child) => child.try_wait().ok().flatten().is_some(),
                    None => continue,
                };
                if exited {
                    self.procs[index].child = None;
                } else {
                    running = true;
                }
            }
            if !running {
                return;
            }
            if Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        for &index in chosen {
            if let Some(mut child) = self.procs[index].child.take() {
                self.say(
                    "system",
                    &format!(
                        "sending SIGKILL to {} (pid {})",
                        self.procs[index].name,
                        child.id()
                    ),
                );
                signal_group(child.id(), libc::SIGKILL);
                let _ = child.wait();
            }
        }
    }
}

struct Options {
    dev: bool,
    prefix: bool,
    concurrency: BTreeMap<String, usize>,
    procfile: Option<String>,
    manager: Option<String>,
}

fn start_options(args: &[String]) -> Result<Options, OpError> {
    let mut options = Options {
        dev: true,
        prefix: true,
        concurrency: BTreeMap::new(),
        procfile: None,
        manager: None,
    };
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let mut value = |name: &str| {
            iter.next()
                .cloned()
                .ok_or_else(|| OpError::Usage(format!("option {name} requires a value")))
        };
        match arg.as_str() {
            "--no-dev" => options.dev = false,
            "--no-prefix" => options.prefix = false,
            "-c" | "--concurrency" => options.concurrency = parse_concurrency(&value(arg)?)?,
            "-p" | "--procfile" => options.procfile = Some(value(arg)?),
            "-m" | "--man" => options.manager = Some(value(arg)?),
            other => {
                let hint = crate::dispatch::suggest(other, START_OPTIONS)
                    .map(|close| format!(" Did you mean {close}?"))
                    .unwrap_or_default();
                return Err(OpError::Usage(format!(
                    "no such option for start: {other}.{hint} Nothing was run."
                )));
            }
        }
    }
    Ok(options)
}

pub const START_OPTIONS: [&str; 5] = [
    "--no-dev",
    "--no-prefix",
    "--concurrency",
    "--procfile",
    "--man",
];
pub const RESTART_OPTIONS: [&str; 3] = ["--web", "--supervisor", "--systemd"];

/// `rbench start`: run the Procfile until interrupted. Returns the exit status.
pub fn start(workspace: &Workspace, args: &[String]) -> Result<u8, OpError> {
    let options = start_options(args)?;
    let root = workspace.root().to_path_buf();

    // Another manager was asked for: hand over to it, as the reference does.
    if let Some(manager) = &options.manager {
        let mut command = Command::new(manager);
        command
            .arg("start")
            .current_dir(&root)
            .env("PYTHONUNBUFFERED", "true");
        if options.dev {
            command.env("DEV_SERVER", "true");
        }
        if let Some(procfile) = &options.procfile {
            command.args(["-f", procfile]);
        }
        if !options.prefix {
            command.arg("--no-prefix");
        }
        return Err(OpError::Failed(format!(
            "cannot run {manager}: {}",
            command.exec()
        )));
    }

    let procfile = root.join(options.procfile.as_deref().unwrap_or("Procfile"));
    let text = fs::read_to_string(&procfile)
        .map_err(|err| OpError::Failed(format!("cannot read {}: {err}", procfile.display())))?;
    let entries = parse_procfile(&text);
    if entries.is_empty() {
        return Err(OpError::Failed(format!(
            "{} defines no processes",
            procfile.display()
        )));
    }
    if let Some(unknown) = options
        .concurrency
        .keys()
        .find(|name| !entries.iter().any(|(n, _)| n == *name))
    {
        return Err(OpError::Usage(format!(
            "concurrency names {unknown}, which is not in the Procfile"
        )));
    }

    let pid_file = root.join(PID_FILE);
    if let Some(pid) = running_manager(&root) {
        return Err(OpError::Failed(format!(
            "this bench is already running under rbench start (pid {pid}). Stop it with Ctrl-C there, or restart it with: rbench restart"
        )));
    }

    let exe = std::env::current_exe()
        .map_err(|err| OpError::Failed(format!("cannot locate rbench: {err}")))?;
    let mut procs = Vec::new();
    for (kind_index, (kind, command)) in entries.iter().enumerate() {
        for instance in 1..=options.concurrency.get(kind).copied().unwrap_or(1) {
            procs.push(Proc {
                name: format!("{kind}.{instance}"),
                kind: kind.clone(),
                command: own_bench(command, &exe),
                port: 5000 + 100 * kind_index + instance - 1,
                child: None,
            });
        }
    }
    let width = procs
        .iter()
        .map(|p| p.name.len())
        .max()
        .unwrap_or(0)
        .max("system".len());
    let (lines, events) = mpsc::channel();
    let mut manager = Manager {
        root,
        procs,
        dev: options.dev,
        prefix: options.prefix,
        width,
        lines,
    };

    install_handlers();
    fs::write(&pid_file, std::process::id().to_string())
        .map_err(|err| OpError::Failed(format!("cannot write {}: {err}", pid_file.display())))?;
    let all: Vec<usize> = (0..manager.procs.len()).collect();
    let mut code = None;
    for &index in &all {
        if let Err(err) = manager.spawn(index) {
            manager.say("system", &err.to_string());
            code = Some(1);
            break;
        }
    }

    while code.is_none() {
        match events.recv_timeout(Duration::from_millis(100)) {
            Ok(Event::Line(index, text)) => {
                let name = manager.procs[index].name.clone();
                manager.say(&name, &text);
                continue;
            }
            Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => {}
        }
        let signals = SIGNALS.swap(0, Ordering::SeqCst);
        if signals & (GOT_INT | GOT_TERM) != 0 {
            let (name, status) = if signals & GOT_INT != 0 {
                ("SIGINT", 130)
            } else {
                ("SIGTERM", 143)
            };
            manager.say("system", &format!("{name} received"));
            code = Some(status);
        } else if signals & (GOT_HUP | GOT_USR1) != 0 {
            let chosen: Vec<usize> = all
                .iter()
                .copied()
                .filter(|&i| signals & GOT_HUP != 0 || manager.procs[i].kind == "web")
                .collect();
            let what = if signals & GOT_HUP != 0 {
                "all processes"
            } else {
                "web processes"
            };
            manager.say("system", &format!("restart requested for {what}"));
            manager.stop(&chosen);
            for index in chosen {
                if let Err(err) = manager.spawn(index) {
                    manager.say("system", &err.to_string());
                    code = Some(1);
                }
            }
        } else {
            // A process that stops by itself takes the others down with it, as in honcho.
            for index in all.iter().copied() {
                let status = manager.procs[index]
                    .child
                    .as_mut()
                    .and_then(|child| child.try_wait().ok().flatten());
                if let Some(status) = status {
                    manager.procs[index].child = None;
                    let rc = status.code().unwrap_or(1);
                    // Let its last lines through before announcing the stop.
                    while let Ok(Event::Line(i, text)) =
                        events.recv_timeout(Duration::from_millis(100))
                    {
                        let name = manager.procs[i].name.clone();
                        manager.say(&name, &text);
                    }
                    manager.say(
                        "system",
                        &format!("{} stopped (rc={rc})", manager.procs[index].name),
                    );
                    code = Some(rc.clamp(0, 255) as u8);
                    break;
                }
            }
        }
    }

    manager.stop(&all);
    while let Ok(Event::Line(index, text)) = events.try_recv() {
        let name = manager.procs[index].name.clone();
        manager.say(&name, &text);
    }
    let _ = fs::remove_file(&pid_file);
    Ok(code.unwrap_or(0))
}

/// Pid of a live `rbench start` for this bench, if any. A stale file is ignored.
fn running_manager(root: &Path) -> Option<i32> {
    let pid: i32 = fs::read_to_string(root.join(PID_FILE))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let ours = fs::read_to_string(format!("/proc/{pid}/cmdline"))
        .map_or(true, |cmd| cmd.contains("rbench"));
    (alive(pid) && ours && pid != std::process::id() as i32).then_some(pid)
}

// -------------------------------------------------------------------- restart

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

/// Supervisor groups to restart, chosen as `bench/utils/bench.py:349-362` does.
pub fn supervisor_groups(status: &str, bench_name: &str, web_only: bool) -> Vec<String> {
    if web_only && status.contains(&format!("{bench_name}-web:")) {
        vec![format!("{bench_name}-web:")]
    } else if status.contains(&format!("{bench_name}-workers:")) {
        vec![
            format!("{bench_name}-web:"),
            format!("{bench_name}-workers:"),
        ]
    } else if status.contains(&format!("{bench_name}-processes:")) {
        vec![format!("{bench_name}-processes:")]
    } else {
        vec!["frappe:".to_owned()]
    }
}

/// `rbench restart [--web] [--supervisor] [--systemd]`.
pub fn restart(workspace: &Workspace, args: &[String]) -> Result<(), OpError> {
    if let Some(unknown) = args
        .iter()
        .find(|arg| !RESTART_OPTIONS.contains(&arg.as_str()))
    {
        let hint = crate::dispatch::suggest(unknown, RESTART_OPTIONS)
            .map(|close| format!(" Did you mean {close}?"))
            .unwrap_or_default();
        return Err(OpError::Usage(format!(
            "no such option for restart: {unknown}.{hint} Nothing was run."
        )));
    }
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    let (web, systemd) = (has("--web"), has("--systemd"));
    let supervisor = has("--supervisor") || (!systemd && !web);
    reload(workspace, web, systemd, supervisor)
}

/// Reload the bench's processes. `supervisor` asks for the supervisor groups
/// even when `restart_supervisor_on_update` is not set: `rbench restart` does
/// by default; an update only with `--restart-supervisor`
/// (`bench:bench/bench.py:149-158`, called from `bench:bench/utils/bench.py`
/// update with `supervisor=restart_supervisor`).
pub fn reload(
    workspace: &Workspace,
    web: bool,
    systemd: bool,
    supervisor: bool,
) -> Result<(), OpError> {
    let root = workspace.root();
    let config = workspace.common_config().unwrap_or_default();
    let enabled = |key: &str| {
        config
            .get(key)
            .is_some_and(|v| v.as_bool().unwrap_or(false) || v.as_u64().unwrap_or(0) != 0)
    };
    let mut acted = false;

    if let Some(pid) = running_manager(root) {
        // SAFETY: plain kill(2) on the manager whose pid file names this bench.
        unsafe {
            libc::kill(pid, if web { libc::SIGUSR1 } else { libc::SIGHUP });
        }
        println!(
            "Asked rbench start (pid {pid}) to restart {}.",
            if web {
                "the web processes"
            } else {
                "all processes"
            }
        );
        acted = true;
    }

    if (supervisor || enabled("restart_supervisor_on_update")) && on_path("supervisorctl") {
        if let Some(custom) = config.get("supervisor_restart_cmd").and_then(Value::as_str) {
            run_shown(root, "sh", &["-c", custom], custom)?;
        } else {
            let status = Command::new("supervisorctl")
                .arg("status")
                .current_dir(root)
                .output()
                .map_err(|err| OpError::Failed(format!("cannot run supervisorctl: {err}")))?;
            let text = String::from_utf8_lossy(&status.stdout).into_owned()
                + &String::from_utf8_lossy(&status.stderr);
            let name = root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let groups = supervisor_groups(&text, &name, web);
            if text.contains("Permission denied") || text.contains("PermissionError") {
                return Err(OpError::Failed(format!(
                    "supervisorctl needs more privileges and rbench does not call sudo. Run: sudo supervisorctl restart {}",
                    groups.join(" ")
                )));
            }
            for group in groups {
                run_shown(
                    root,
                    "supervisorctl",
                    &["restart", &group],
                    &format!("supervisorctl restart {group}"),
                )?;
            }
        }
        acted = true;
    }

    if systemd && enabled("restart_systemd_on_update") {
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        return Err(OpError::Failed(format!(
            "restarting systemd units needs root and rbench does not call sudo. Run: sudo systemctl restart {name}.target"
        )));
    }

    if acted {
        Ok(())
    } else {
        Err(OpError::Failed(
            "nothing to restart: this bench is not running under rbench start, and no supervisor restart applies (supervisorctl missing, or not asked for and restart_supervisor_on_update is off).".to_owned(),
        ))
    }
}

fn run_shown(cwd: &Path, program: &str, args: &[&str], shown: &str) -> Result<(), OpError> {
    println!("$ {shown}");
    match Command::new(program).args(args).current_dir(cwd).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(OpError::Failed(format!("{shown} exited with {status}"))),
        Err(err) => Err(OpError::Failed(format!("cannot run {program}: {err}"))),
    }
}

// ------------------------------------------------------------------- socketio

/// `rbench socketio`: become the realtime server (`bench/commands/socketio.py`).
pub fn socketio(workspace: &Workspace) -> OpError {
    let root = workspace.root();
    let config = workspace.common_config().unwrap_or_default();
    let mut backend = config
        .get("socketio_backend")
        .and_then(Value::as_str)
        .unwrap_or("node");
    if !matches!(backend, "node" | "python") {
        println!("Unknown socketio_backend '{backend}'; falling back to 'node'.");
        backend = "node";
    }
    if backend == "python" {
        let python = workspace.python();
        let probe = "import importlib.util, sys;sys.exit(0 if importlib.util.find_spec('frappe.realtime.server') else 1)";
        if Command::new(&python)
            .args(["-c", probe])
            .status()
            .is_ok_and(|s| s.success())
        {
            let err = Command::new(&python)
                .args(["-m", "frappe.realtime.server"])
                .current_dir(root)
                .exec();
            return OpError::Failed(format!("cannot run {}: {err}", python.display()));
        }
        println!(
            "socketio_backend is 'python' but this frappe env has no 'frappe.realtime.server'; falling back to the node backend."
        );
    }
    let Some(node) = ["node", "nodejs"].into_iter().find(|name| on_path(name)) else {
        return OpError::Failed(
            "Cannot start socketio: node not found and the python backend is unavailable. Install node or a frappe version with frappe.realtime.server.".to_owned(),
        );
    };
    let err = Command::new(node)
        .arg("apps/frappe/socketio.js")
        .current_dir(root)
        .exec();
    OpError::Failed(format!("cannot run {node}: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procfile_lines_are_parsed_and_noise_ignored() {
        let entries = parse_procfile("\n\nweb: bench serve  --port 8000\n\n# note\nworker:  bench worker 1>> logs/worker.log\nbad line\n");
        assert_eq!(
            entries,
            [
                ("web".to_owned(), "bench serve  --port 8000".to_owned()),
                (
                    "worker".to_owned(),
                    "bench worker 1>> logs/worker.log".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn only_a_leading_bench_word_is_redirected() {
        let exe = Path::new("/opt/r bench/rbench");
        assert_eq!(
            own_bench("bench serve --port 8000", exe),
            "'/opt/r bench/rbench' serve --port 8000"
        );
        assert_eq!(own_bench("benchmark run", exe), "benchmark run");
        assert_eq!(
            own_bench("node x.js && bench y", exe),
            "node x.js && bench y"
        );
    }

    #[test]
    fn concurrency_is_validated() {
        assert_eq!(parse_concurrency("web=2,worker=3").unwrap()["worker"], 3);
        assert_eq!(parse_concurrency("web").unwrap_err().exit_code(), 2);
    }

    #[test]
    fn supervisor_groups_follow_the_reference_order() {
        let status = "b-web:b-frappe-web RUNNING\nb-workers:b-frappe-schedule RUNNING\n";
        assert_eq!(supervisor_groups(status, "b", true), ["b-web:"]);
        assert_eq!(
            supervisor_groups(status, "b", false),
            ["b-web:", "b-workers:"]
        );
        assert_eq!(
            supervisor_groups("b-processes:x RUNNING", "b", false),
            ["b-processes:"]
        );
        assert_eq!(supervisor_groups("", "b", false), ["frappe:"]);
    }

    #[test]
    fn bad_options_are_usage_errors() {
        assert_eq!(
            start_options(&["--no-prefx".to_owned()])
                .err()
                .unwrap()
                .exit_code(),
            2
        );
        assert!(
            start_options(&["--no-dev".to_owned(), "-c".to_owned(), "web=2".to_owned()]).is_ok()
        );
    }
}
