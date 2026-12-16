//! `--help` for the commands rbench runs itself. Framework and app commands
//! print their own help through the frappe helper.

/// Help text for an rbench-owned command, in the layout Bench users know.
pub fn for_command(command: &str) -> Option<&'static str> {
    Some(match command {
        "init" => {
            "\
Usage: rbench init [OPTIONS] PATH

  Initialize a new bench in PATH: folders, Python environment, config files,
  Procfile and the frappe app.

Options:
  --frappe-path TEXT              Repository to clone frappe from
                                  [default: https://github.com/frappe/frappe.git]
  --version, --frappe-branch TEXT
                                  Branch or tag of frappe to clone
  --python TEXT                   Python executable for the environment
                                  [default: python3]
  --skip-redis-config-generation  Do not write Redis configs or run Redis from the
                                  Procfile; for Redis servers that already run
  --no-backups                    Do not add the six-hourly backup of all sites to
                                  your crontab
  --skip-assets                   Do not build assets
  --no-procfile                   Do not create a Procfile
  --verbose                       Show the package installer's output
  --ignore-exist                  Go on when PATH already exists; an apps/frappe
                                  that is there is kept
  --apps_path TEXT                JSON file, or URL of one, listing apps to get
                                  after frappe: [{\"url\": ..., \"branch\": ...}]
  --install-app TEXT              App to get after frappe, on frappe's branch
  --clone-from TEXT               Copy the apps of the bench at this path instead
                                  of cloning frappe
  --clone-without-update          With --clone-from: do not pull the copied apps
  --dev                           Set developer_mode and install the apps'
                                  development packages
  --help                          Show this message and exit."
        }
        "get-app" => {
            "\
Usage: rbench get-app [OPTIONS] [NAME] GIT_URL

  Clone an app into this bench's apps folder, install its Python and JS
  packages and record it in sites/apps.txt. It does not install the app on a
  site: use install-app for that.

Options:
  --branch TEXT         Branch or tag to clone
  --skip-assets         Do not build assets
  --overwrite           If the app is already in the bench, move it to
                        archived/apps and get it again
  --soft-link           Link a folder on this machine into apps instead of
                        cloning it
  --resolve-deps        Also get the apps named in the app's required_apps hook
  --init-bench          Outside a bench: create one named <app>-bench first
  --cache-key TEXT      Keep the app folder in ~/.cache/bench/apps under this
                        key, and for a file:// source take it from there
  --compress-artifacts  Gzip what --cache-key stores
  --help                Show this message and exit."
        }
        "start" => {
            "\
Usage: rbench start [OPTIONS]

  Run every process in the bench's Procfile until interrupted. Ctrl-C stops
  them all; a process still running after five seconds is killed.

Options:
  --no-dev                Do not set DEV_SERVER=true for the processes
  --no-prefix             Hide the time and process name on each line
  -c, --concurrency TEXT  Copies per process, for example web=2,worker=3
  -p, --procfile TEXT     Procfile to use  [default: Procfile]
  -m, --man TEXT          Hand over to another process manager instead
  --help                  Show this message and exit."
        }
        "restart" => {
            "\
Usage: rbench restart [OPTIONS]

  Restart the processes of a running `rbench start`, and supervisor groups
  when supervisorctl is installed. rbench never calls sudo: when more
  privileges are needed it prints the command to run.

Options:
  --web         Restart only the web processes
  --supervisor  Restart supervisor groups
  --systemd     Restart systemd units (prints the command; needs root)
  --help        Show this message and exit."
        }
        "socketio" => {
            "\
Usage: rbench socketio

  Run the realtime (socketio) server. The backend is chosen by the
  'socketio_backend' key in common_site_config.json: 'node' (default) or
  'python'.

Options:
  --help  Show this message and exit."
        }
        "update" => {
            "\
Usage: rbench update [OPTIONS]

  Update the bench. Without stage flags it backs up, pulls, sets up
  requirements, migrates every site, builds assets and reloads. Every check
  that can refuse the update runs before anything is changed, and each step
  is written to a journal in logs/rbench-update so an update that fails or is
  interrupted can be continued or undone.

Stages (none given means all):
  --pull                Pull updates for the apps
  --requirements        Reinstall each app's Python and JS packages
  --patch               Run migrations for all sites
  --build               Build JS and CSS assets

Options:
  --apps TEXT           Only pull these apps (comma or space separated)
  --no-backup           Do not back up sites first. With a migration this
                        needs --force.
  --reset               Hard reset each app to its remote branch, discarding
                        local changes
  --force               Allow a major version upgrade, or --no-backup with a
                        migration
  --restart-supervisor  Restart supervisor groups after the update
  --restart-systemd     Print the systemd restart command after the update
  --no-compile          Accepted for compatibility; does nothing
  --help                Show this message and exit.

Journal:
  --dry-run             Show what would be done and change nothing
  --status              Show the last update and the state of each step
  --resume              Continue an update that failed or was interrupted
  --rollback            Return the apps to their commits from before the update

If an update fails before any site is migrated it is undone automatically.
After that the bench stays in maintenance mode until you resume or roll back."
        }
        "setup" => {
            "\
Usage: rbench setup COMMAND [OPTIONS]

  Generate the configuration a production bench needs. The files are written
  into the bench's config folder. rbench never calls sudo: `production` prints
  the commands that need root.

Commands:
  supervisor [--user USER] [--yes] [--skip-redis]
                      Write config/supervisor.conf
  nginx [--logging none|site|combined] [--log_format NAME] [--yes]
                      Write config/nginx.conf
  production USER [--yes]
                      Write both files for USER and print the root commands
                      that link them into supervisor and nginx
  redis               Write the Redis config files
  backups             Add the six-hourly backup job to your crontab
  procfile [--yes]    Write the Procfile that `rbench start` runs
  config              Fill in the default settings in common_site_config.json
  requirements [--python] [--node] [APPS...]
                      Reinstall the apps' Python and JS packages
  add-domain DOMAIN --site SITE [--ssl-certificate PATH --ssl-certificate-key PATH]
  remove-domain DOMAIN --site SITE
  sync-domains --site SITE [--domain DOMAIN ...]
                      Change the extra domains of a site

Options:
  --yes   Replace an existing file. Without it an existing file is kept.
  --help  Show this message and exit.

Not implemented (refused): sudoers, fonts, firewall, ssh-port, fail2ban,
lets-encrypt, wildcard-ssl, systemd, role, reload-nginx (all need root), env,
socketio, manager, and requirements --dev"
        }
        "self" => {
            "\
Usage: rbench self COMMAND

  Commands that exist only in rbench.

Commands:
  inspect [--site SITE]  Print the resolved bench, apps, sites and site
                         selection as JSON. Changes nothing.
  adopt [--json]         Look at an existing bench before using rbench on it:
                         edited apps, branches, the Python environment,
                         custom Procfile entries, config keys. Changes nothing.
                         Exit status 1 if something would block rbench.
  assets [--write] [--check] [--json]
                         List what the asset builds left: every bundle, each
                         app frontend's index.html and the files it loads,
                         with digests. Exit status 1 if a named file is
                         missing. --write records it as
                         sites/assets/rbench-manifest.json; --check compares
                         the disk with that record. Runs no build.
  doctor [--json]        Check tools, config, database, Redis, apps, sites,
                         disk space and permissions. Exit status 1 if a check
                         failed.
  completion bash|zsh    Print a tab-completion script.
  theme                  Show the colour and banner settings and how to change
                         them.
  refresh-commands       Rebuild the command list used by completion."
        }
        _ => return None,
    })
}

/// Commands rbench runs itself, with the one-line summary shown in `--help`.
pub const OWNED: [(&str, &str); 8] = [
    (
        "get-app",
        "Clone an app into this bench and install its packages",
    ),
    ("init", "Initialize a new bench in the given path"),
    ("restart", "Restart running processes or supervisor groups"),
    ("self", "rbench's own tools: doctor, inspect, completion"),
    ("setup", "Write supervisor and nginx configs for production"),
    ("socketio", "Run the realtime (socketio) server"),
    ("start", "Run the bench's Procfile processes"),
    (
        "update",
        "Update the bench with a journal; can resume and roll back",
    ),
];

/// The smaller commands: usage line and what each does.
pub const MORE: [(&str, &str, &str); 32] = [
    ("app-cache", "[--clear] [--remove-app APP] [--remove-key KEY]", "List or clean Bench's get-app cache in ~/.cache/bench/apps."),
    ("backup-all-sites", "", "Back up every site of this bench."),
    ("completions", "[--bash|--zsh] [--path FILE] [--rc-file FILE] [--skip-rc] [--yes]", "Write the tab-completion script to a file; --yes also adds it to your shell profile."),
    ("config", "COMMAND ...", "Change bench settings: dns_multitenant, http_timeout, restart_supervisor_on_update, restart_systemd_on_update, rebase_on_pull, serve_default_site (on|off or a number), set-common-config -c KEY VALUE, remove-common-config KEY..."),
    ("disable-production", "", "Print the root commands that take this bench out of supervisor and nginx."),
    ("drop", "PATH", "Delete a bench that has no sites, and its backup job."),
    ("exclude-app", "APP", "Leave an app out of updates."),
    ("find", "[LOCATION]", "List the benches below a folder (default: your home folder)."),
    ("get", "[OPTIONS] GIT_URL", "Another name for get-app."),
    ("include-app", "APP", "Include an app in updates again."),
    ("migrate-env", "PYTHON [--no-backup]", "Rebuild the bench's Python environment with another interpreter; the old one is put back if that fails."),
    ("new-app", "APP_NAME [--no-git]", "Create a new app in apps/ and install it into the bench."),
    ("pip", "ARGS...", "Run pip in the bench's Python environment."),
    ("remote-reset-url", "APP", "Point an app's upstream remote at github.com/frappe/APP."),
    ("remote-set-url", "GIT_URL", "Set the upstream remote of the app the URL names."),
    ("remote-urls", "", "Show each app's remote URL."),
    ("remove", "APP_NAME [--no-backup] [--force]", "Another name for remove-app."),
    ("remove-app", "APP_NAME [--no-backup] [--force]", "Remove an app from the bench; refused while a site still has it installed. The app folder is kept in archived/apps unless --no-backup."),
    ("retry-upgrade", "", "Continue the last unfinished update (the same as update --resume)."),
    ("rm", "APP_NAME [--no-backup] [--force]", "Another name for remove-app."),
    ("set-mariadb-host", "HOST", "Set db_host for the bench."),
    ("set-nginx-port", "SITE PORT", "Set the nginx port of a site."),
    ("set-redis-cache-host", "HOST", "Set the Redis cache address, for example localhost:13000."),
    ("set-redis-queue-host", "HOST", "Set the Redis queue address."),
    ("set-redis-socketio-host", "HOST", "Set the Redis socketio address."),
    ("set-ssl-certificate", "SITE PATH", "Set the SSL certificate file of a site."),
    ("set-ssl-key", "SITE PATH", "Set the SSL private key file of a site."),
    ("set-url-root", "SITE URL", "Set the public URL (host_name) of a site."),
    ("switch-to-branch", "BRANCH [APPS...] [--upgrade]", "Switch apps to a branch. Every app is checked before any is switched; a major version jump needs --upgrade."),
    ("switch-to-develop", "", "Switch frappe and erpnext to the develop branch."),
    ("validate-dependencies", "", "Check every app's frappe-dependencies against the apps in the bench."),
    ("setup", "COMMAND ...", "See rbench setup --help."),
];

/// Help for one of the smaller commands.
pub fn for_more(command: &str) -> Option<String> {
    let (name, usage, summary) = MORE.iter().find(|(name, _, _)| *name == command)?;
    let usage = if usage.is_empty() {
        String::new()
    } else {
        format!(" {usage}")
    };
    let mut text = format!("Usage: rbench {name}{usage}\n\n");
    let mut line = String::from(" ");
    for word in summary.split(' ') {
        if line.len() + word.len() + 1 > 78 {
            text += &line;
            text += "\n";
            line = String::from(" ");
        }
        line += " ";
        line += word;
    }
    Some(text + &line + "\n\nOptions:\n  --help  Show this message and exit.")
}

/// The top of `rbench --help`; the framework's command list follows it.
pub fn overview(wont_run: &[&str]) -> String {
    let mut text = String::from(
        "Usage: rbench [OPTIONS] COMMAND [ARGS]...\n\n\
         \x20 Rust replacement for the Bench CLI. Framework and app commands are passed\n\
         \x20 to the bench's frappe helper unchanged.\n\n\
         Options:\n\
         \x20 --site TEXT  Site to act on (or 'all'); also FRAPPE_SITE or default_site\n\
         \x20 --verbose\n\
         \x20 --profile\n\
         \x20 --force\n\
         \x20 --version    Show the rbench version and the Bench version it targets.\n\
         \x20 --help       Show this message and exit.\n\n\
         Commands:\n",
    );
    for (name, summary) in OWNED {
        text += &format!("  {name:<10} {summary}\n");
    }
    text += "\nMore commands:\n";
    let mut line = String::from(" ");
    for (name, _, _) in MORE.iter().filter(|(name, _, _)| *name != "setup") {
        if line.len() + name.len() + 1 > 78 {
            text += &line;
            text += "\n";
            line = String::from(" ");
        }
        line += " ";
        line += name;
    }
    text += &line;
    text += "\n\n  Run `rbench COMMAND --help` for the options of any command.\n";
    text += &format!(
        "\nBench commands rbench does not run (each says why): {}\n",
        wont_run.join(", ")
    );
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_owned_command_has_help_listing_its_options() {
        for (name, _) in OWNED {
            let text = for_command(name).unwrap_or_else(|| panic!("{name} has no help"));
            assert!(text.starts_with(&format!("Usage: rbench {name}")), "{name}");
        }
        for option in crate::update::UPDATE_OPTIONS {
            assert!(
                for_command("update").unwrap().contains(option),
                "update help lacks {option}"
            );
        }
        for option in crate::ops::INIT_OPTIONS {
            assert!(
                for_command("init").unwrap().contains(option),
                "init help lacks {option}"
            );
        }
        for option in crate::ops::GET_APP_OPTIONS {
            assert!(
                for_command("get-app").unwrap().contains(option),
                "get-app help lacks {option}"
            );
        }
        for option in crate::supervise::START_OPTIONS {
            assert!(
                for_command("start").unwrap().contains(option),
                "start help lacks {option}"
            );
        }
    }

    #[test]
    fn overview_lists_every_bench_command_once() {
        let wont: Vec<&str> = crate::more::WONT_RUN
            .iter()
            .map(|(name, _)| *name)
            .collect();
        let text = overview(&wont);
        for command in crate::dispatch::BENCH_OPERATIONS {
            assert!(
                text.contains(&format!(" {command} "))
                    || text.contains(&format!(" {command}\n"))
                    || text.contains(&format!(" {command},")),
                "--help does not mention {command}"
            );
            assert!(
                for_command(command).is_some()
                    || for_more(command).is_some()
                    || wont.contains(command),
                "{command} has no --help"
            );
        }
        assert!(for_more("set-nginx-port")
            .unwrap()
            .starts_with("Usage: rbench set-nginx-port SITE PORT\n"));
    }
}
