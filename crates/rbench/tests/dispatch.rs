//! End-to-end checks of the handoff to the framework helper (CLI-01..04, CLI-06)
//! against a stand-in helper. Needs `python3` on PATH; skipped otherwise.

#![cfg(unix)]

use bench_workspace::testing::TempBench;
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

const HELPER: &str = include_str!("fixtures/bench_helper.py");

/// A workspace whose `env/bin/python` runs the host python3 and whose
/// `frappe.utils.bench_helper` is the stand-in. `None` when python3 is missing.
fn bench_with_helper() -> Option<TempBench> {
    let found = Command::new("python3")
        .args(["-c", "import sys; print(sys.executable)"])
        .output()
        .ok()
        .filter(|output| output.status.success());
    let Some(found) = found else {
        eprintln!("skipped: python3 not found");
        return None;
    };
    let python = String::from_utf8(found.stdout).unwrap();

    let bench = TempBench::new();
    bench.write(
        "env/bin/python",
        &format!("#!/bin/sh\nexec '{}' \"$@\"\n", python.trim()),
    );
    let launcher = bench.path("env/bin/python");
    std::fs::set_permissions(&launcher, std::fs::Permissions::from_mode(0o755)).unwrap();
    bench
        .write("sites/frappe/__init__.py", "")
        .write("sites/frappe/utils/__init__.py", "")
        .write("sites/frappe/utils/bench_helper.py", HELPER)
        .write("sites/apps.txt", "frappe\n")
        .add_site("a.localhost");
    Some(bench)
}

fn rbench(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rbench"))
        .args(args)
        .current_dir(cwd)
        .env_remove("FRAPPE_SITE")
        .env_remove("RBENCH_DISPATCH_DEPTH")
        .output()
        .unwrap()
}

fn stdout_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|err| {
        panic!(
            "stdout is not JSON ({err}): {:?} / stderr: {:?}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

#[test]
fn forwards_arguments_unchanged_from_any_workspace_directory() {
    let Some(bench) = bench_with_helper() else {
        return;
    };
    let args = [
        "--site",
        "a.localhost",
        "execute",
        "frappe.ping",
        "--kwargs",
        r#"{"name": "شركة İstanbul", "note": "two words"}"#,
        "",
    ];
    for start in ["", "sites", "sites/a.localhost"] {
        let output = rbench(&bench.path(start), &args);
        assert!(output.status.success(), "from {start:?}");
        let seen = stdout_json(&output);
        let mut expected = vec!["frappe"];
        expected.extend(args);
        assert_eq!(seen["argv"], serde_json::json!(expected), "from {start:?}");
        assert_eq!(
            seen["cwd"].as_str().unwrap(),
            bench.path("sites").to_str().unwrap()
        );
        assert_eq!(seen["depth"], "1");
    }
}

#[test]
fn helper_exit_code_is_the_exit_code() {
    let Some(bench) = bench_with_helper() else {
        return;
    };
    let output = rbench(&bench.root, &["fixture-command", "--exit-with", "7"]);
    assert_eq!(output.status.code(), Some(7));
}

#[test]
fn outside_a_workspace_fails_with_an_actionable_message() {
    let elsewhere = std::env::temp_dir();
    let output = rbench(&elsewhere, &["migrate"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("not inside a bench workspace"));
}

#[test]
fn unimplemented_bench_operations_fail_visibly_and_reach_nobody() {
    let Some(bench) = bench_with_helper() else {
        return;
    };
    for command in [
        "setup",
        "install",
        "src",
        "renew-lets-encrypt",
        "download-translations",
    ] {
        let output = rbench(&bench.root, &[command, "x"]);
        assert_eq!(output.status.code(), Some(2), "{command}");
        assert!(output.stdout.is_empty(), "{command} reached the helper");
        assert!(!output.stderr.is_empty(), "{command} gave no reason");
    }
    assert!(!bench.path("logs/rbench.operations.jsonl").exists());
}

#[test]
fn nested_handoff_loop_is_stopped() {
    let Some(bench) = bench_with_helper() else {
        return;
    };
    let output = Command::new(env!("CARGO_BIN_EXE_rbench"))
        .arg("migrate")
        .current_dir(&bench.root)
        .env("RBENCH_DISPATCH_DEPTH", "8")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("refusing to dispatch"));
}

#[test]
fn dispatch_is_recorded_without_secrets() {
    let Some(bench) = bench_with_helper() else {
        return;
    };
    let output = rbench(
        &bench.root,
        &[
            "--site",
            "a.localhost",
            "set-admin-password",
            "--password",
            "sentinel-secret",
        ],
    );
    assert!(output.status.success());
    let log = std::fs::read_to_string(bench.path("logs/rbench.operations.jsonl")).unwrap();
    assert!(!log.contains("sentinel-secret"));
    let record: Value = serde_json::from_str(log.lines().next().unwrap()).unwrap();
    assert_eq!(record["site"], "a.localhost");
    assert_eq!(record["stage"], "dispatched");
    assert_eq!(record["operation_id"], stdout_json(&output)["operation_id"]);
}

#[test]
fn inspect_reports_selection_and_writes_nothing() {
    let Some(bench) = bench_with_helper() else {
        return;
    };
    bench.write(
        "sites/common_site_config.json",
        r#"{"default_site": "a.localhost"}"#,
    );
    let output = rbench(&bench.path("sites"), &["self", "inspect"]);
    assert!(output.status.success());
    let report = stdout_json(&output);
    assert_eq!(report["apps"], serde_json::json!(["frappe"]));
    assert_eq!(report["sites"], serde_json::json!(["a.localhost"]));
    assert_eq!(report["selection"]["source"], "default_site");
    assert!(!bench.path("logs/rbench.operations.jsonl").exists());
}

#[test]
fn version_reports_build_and_target_separately() {
    let output = rbench(&std::env::temp_dir(), &["--version"]);
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(text.contains(concat!("rbench ", env!("CARGO_PKG_VERSION"))));
    assert!(text.contains("compatibility target: bench 5.31.1"));
}
