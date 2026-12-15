//! Command ownership (CLI-02).
//!
//! Every invocation has exactly one owner: this executable for Bench
//! operations, or the framework helper for framework and app commands.

/// Top-level commands owned by the reference Bench CLI v5.31.1
/// (`bench/commands/__init__.py`). The helper never sees these.
pub const BENCH_OPERATIONS: &[&str] = &[
    "app-cache",
    "backup-all-sites",
    "completions",
    "config",
    "disable-production",
    "download-translations",
    "drop",
    "exclude-app",
    "find",
    "get",
    "get-app",
    "include-app",
    "init",
    "install",
    "migrate-env",
    "new-app",
    "pip",
    "remote-reset-url",
    "remote-set-url",
    "remote-urls",
    "remove",
    "remove-app",
    "renew-lets-encrypt",
    "restart",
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
    "setup",
    "socketio",
    "src",
    "start",
    "switch-to-branch",
    "switch-to-develop",
    "update",
    "validate-dependencies",
];

pub fn is_bench_operation(command: &str) -> bool {
    BENCH_OPERATIONS.contains(&command)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Scan {
    /// First token that is neither a context option nor a leading app name.
    pub command: Option<String>,
    /// Value of a `--site` given before the command.
    pub site: Option<String>,
}

/// Find the command name the way the reference `get_cmd_from_sysargv` does:
/// skip the helper's context options (`--site <v>`, `--verbose`, `--profile`,
/// `--force`) and an app name in first position (`bench erpnext <command>`).
pub fn scan_args(args: &[String], apps: &[String]) -> Scan {
    let mut scan = Scan::default();
    let mut iter = args.iter().enumerate();
    while let Some((index, arg)) = iter.next() {
        match arg.as_str() {
            "--verbose" | "--profile" | "--force" => continue,
            "--site" => {
                scan.site = iter.next().map(|(_, value)| value.clone());
                continue;
            }
            _ => {}
        }
        if let Some(value) = arg.strip_prefix("--site=") {
            scan.site = Some(value.to_owned());
            continue;
        }
        if index == 0 && apps.iter().any(|app| app == arg) {
            continue;
        }
        scan.command = Some(arg.clone());
        break;
    }
    scan
}

/// Closest candidate to a mistyped name, if one is near enough to be a likely typo.
pub fn suggest<'a>(input: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let limit = (input.chars().count() / 3).max(2);
    candidates
        .into_iter()
        .map(|candidate| (edit_distance(input, candidate), candidate))
        .filter(|(distance, _)| *distance <= limit)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, candidate)| candidate)
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let current = row[j + 1];
            row[j + 1] = (previous + usize::from(ca != *cb))
                .min(current + 1)
                .min(row[j] + 1);
            previous = current;
        }
    }
    row[b.len()]
}

/// Hints are for people: on when stderr is a terminal, or forced with
/// `RBENCH_HINTS=1`/`0`. Scripts and pipes see the reference output only.
pub fn hints_enabled() -> bool {
    use std::io::IsTerminal;
    match std::env::var("RBENCH_HINTS").as_deref() {
        Ok("1") => true,
        Ok("0") => false,
        _ => std::io::stderr().is_terminal(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn finds_command_behind_context_options() {
        let scan = scan_args(
            &args(&[
                "--profile",
                "--site",
                "frappeframework.com",
                "migrate",
                "--no-backup",
            ]),
            &[],
        );
        assert_eq!(scan.command.as_deref(), Some("migrate"));
        assert_eq!(scan.site.as_deref(), Some("frappeframework.com"));
    }

    #[test]
    fn site_after_the_command_belongs_to_the_command() {
        let scan = scan_args(&args(&["execute", "--site", "x"]), &[]);
        assert_eq!(scan.command.as_deref(), Some("execute"));
        assert_eq!(scan.site, None);
    }

    #[test]
    fn leading_app_name_is_skipped_only_in_first_position() {
        let apps = args(&["frappe", "erpnext"]);
        assert_eq!(
            scan_args(&args(&["erpnext", "make-demo"]), &apps)
                .command
                .as_deref(),
            Some("make-demo")
        );
        assert_eq!(
            scan_args(&args(&["--verbose", "erpnext"]), &apps)
                .command
                .as_deref(),
            Some("erpnext")
        );
    }

    #[test]
    fn ownership_is_exclusive() {
        assert!(is_bench_operation("init"));
        assert!(is_bench_operation("update"));
        // Framework commands in the reference, despite living under `bench`.
        for framework in [
            "migrate",
            "new-site",
            "install-app",
            "build",
            "use",
            "version",
        ] {
            assert!(!is_bench_operation(framework), "{framework}");
        }
    }

    #[test]
    fn empty_and_option_only_invocations_have_no_command() {
        assert_eq!(scan_args(&[], &[]), Scan::default());
        assert_eq!(scan_args(&args(&["--site"]), &[]), Scan::default());
    }

    #[test]
    fn suggests_close_names_only() {
        let sites = ["erp.localhost", "crm.localhost"];
        assert_eq!(suggest("erp.localhots", sites), Some("erp.localhost"));
        assert_eq!(
            suggest("--frapp-path", ["--frappe-path", "--python"]),
            Some("--frappe-path")
        );
        assert_eq!(suggest("something-else", sites), None);
    }
}
