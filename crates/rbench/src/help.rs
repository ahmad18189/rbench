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
  --help                          Show this message and exit.

Not implemented yet (refused): --ignore-exist, --apps_path, --clone-from,
--clone-without-update, --install-app, --dev"
        }
        "get-app" => {
            "\
Usage: rbench get-app [OPTIONS] [NAME] GIT_URL

  Clone an app into this bench's apps folder, install its Python and JS
  packages and record it in sites/apps.txt. It does not install the app on a
  site: use install-app for that.

Options:
  --branch TEXT  Branch or tag to clone
  --skip-assets  Do not build assets
  --help         Show this message and exit.

Not implemented yet (refused): --overwrite, --soft-link, --init-bench,
--resolve-deps, --cache-key, --compress-artifacts"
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

Options:
  --yes   Replace an existing file. Without it an existing file is kept.
  --help  Show this message and exit.

Not implemented yet (refused): sudoers, fonts, firewall, ssh-port, fail2ban,
lets-encrypt, wildcard-ssl, systemd, role, env, requirements, procfile,
socketio, manager, add-domain, remove-domain, sync-domains, reload-nginx"
        }
        "self" => {
            "\
Usage: rbench self COMMAND

  Commands that exist only in rbench.

Commands:
  inspect [--site SITE]  Print the resolved bench, apps, sites and site
                         selection as JSON. Changes nothing.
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

/// The top of `rbench --help`; the framework's command list follows it.
pub fn overview(not_implemented: &[&str]) -> String {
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
    text += "\n  Run `rbench COMMAND --help` for the options of any command.\n";
    text += "\nBench commands not implemented yet (refused with exit status 2):\n";
    let mut line = String::from(" ");
    for name in not_implemented {
        if line.len() + name.len() + 1 > 78 {
            text += &line;
            text += "\n";
            line = String::from(" ");
        }
        line += " ";
        line += name;
    }
    text + &line + "\n"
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
        for option in crate::supervise::START_OPTIONS {
            assert!(
                for_command("start").unwrap().contains(option),
                "start help lacks {option}"
            );
        }
    }

    #[test]
    fn overview_lists_owned_and_unimplemented_commands() {
        let text = overview(&["setup", "new-app"]);
        assert!(text.contains("  update "));
        assert!(text.contains("not implemented yet"));
        assert!(text.contains(" setup new-app"));
    }
}
