//! Where an app comes from and the steps of `get-app` (ENV-03, ENV-04).
//!
//! Follows `bench/app.py` at v5.31.1: `AppMeta` decides what a source string
//! means, `get_app` strings the steps together, and the cache functions keep
//! an app folder as a tar file under `~/.cache/bench/apps`. Deliberate
//! differences are listed in `docs/cli-differences.md`.

use crate::ops::{self, capture, failed, OpError};
use serde_json::Value;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

// ------------------------------------------------------------------- sources

/// How a source string was understood (`bench/app.py:87-115`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    /// A folder under the bench's `apps`, or any absolute path: the reference
    /// joins the name onto `apps/`, and an absolute name wins that join.
    InBench,
    /// A git repository elsewhere on this machine (a `file://` URL, or a path
    /// relative to the current folder).
    OnDisk,
    /// A git URL.
    Url,
    /// `org/repo`, `repo`, `org/repo@tag`: an app on GitHub.
    NameTag,
}

#[derive(Debug, Clone)]
pub(crate) struct AppRef {
    /// The source as given, without trailing slashes.
    pub(crate) name: String,
    pub(crate) origin: Origin,
    pub(crate) org: String,
    pub(crate) repo: String,
    /// Branch or tag to clone.
    pub(crate) tag: Option<String>,
    /// The repository on this machine, for `InBench` and `OnDisk`.
    pub(crate) mount_path: PathBuf,
    /// Folder the app gets under `apps/`.
    pub(crate) app_name: String,
    pub(crate) required_by: Option<String>,
    /// Apps this one needs, itself included, in install order; recorded in `apps.json`.
    pub(crate) local_resolution: Vec<String>,
}

/// Remove `.` and resolve `..` without touching the disk, like `os.path.abspath`.
fn absolute(path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut clean = PathBuf::new();
    for part in joined.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                clean.pop();
            }
            other => clean.push(other),
        }
    }
    clean
}

/// `abspath(join(urlparse(name).netloc, urlparse(name).path))` (`bench/app.py:82-84`).
fn mount_path(name: &str) -> PathBuf {
    let without_extras = name.split(['?', '#']).next().unwrap_or(name);
    let local = match without_extras.split_once("://") {
        Some((scheme, rest))
            if !scheme.is_empty()
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) =>
        {
            match rest.find('/') {
                Some(slash) => &rest[slash..],
                None => rest,
            }
        }
        _ => without_extras,
    };
    absolute(Path::new(local))
}

fn is_file_url(source: &str) -> bool {
    source.starts_with("file:")
}

/// `bench/utils/__init__.py:496-499`: a scheme of git, ssh, http or https, or `user@host:`.
fn is_git_url(name: &str) -> bool {
    if ["git:", "ssh:", "http:", "https:"]
        .iter()
        .any(|scheme| name.starts_with(scheme))
    {
        return true;
    }
    let Some((user, rest)) = name.split_once('@') else {
        return false;
    };
    let host: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || "-_.".contains(*c))
        .collect();
    user.chars().all(|c| c.is_alphanumeric() || c == '_')
        && !host.is_empty()
        && rest[host.len()..].starts_with(':')
}

/// Server, organisation and repository of a git URL (`bench/app.py:136-148`).
fn parse_git_url(url: &str) -> Option<(String, String)> {
    let (org, repo) = if url.starts_with("git@") || url.starts_with("ssh://") {
        let (_, path) = url.rsplit_once(':')?;
        let (org, repo) = path.rsplit_once('/')?;
        (org.to_owned(), repo)
    } else {
        let scheme = if url.contains("https://") {
            "https://"
        } else {
            "http://"
        };
        let bare = url.replace(scheme, "");
        let mut parts = bare.rsplitn(3, '/');
        let repo = parts.next()?;
        let org = parts.next()?;
        parts.next()?;
        return Some((
            org.to_owned(),
            repo.split('.').next().unwrap_or(repo).to_owned(),
        ));
    };
    Some((org, repo.split('.').next().unwrap_or(repo).to_owned()))
}

fn is_git_repo(path: &Path) -> bool {
    path.join(".git").exists() || (path.join("HEAD").is_file() && path.join("objects").is_dir())
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Folder `git clone` makes for a repository on this machine: the last part of
/// its path without `/.git` or `.git`.
fn clone_folder(repository: &Path) -> String {
    let name = file_name(repository);
    if name == ".git" {
        return repository.parent().map(clone_folder).unwrap_or(name);
    }
    name.strip_suffix(".git").unwrap_or(&name).to_owned()
}

impl AppRef {
    /// Understand a source the way `AppMeta.setup_details` does. `bench` is the
    /// bench the app is going into, or the current folder when there is none yet.
    pub(crate) fn resolve(
        bench: &Path,
        source: &str,
        branch: Option<&str>,
        using_cached: bool,
    ) -> Result<AppRef, OpError> {
        let name = source.trim_end_matches('/');
        if name.is_empty() {
            return Err(OpError::Usage(format!(
                "cannot derive an app name from {source:?}"
            )));
        }
        let mut app = AppRef {
            name: name.to_owned(),
            origin: Origin::NameTag,
            org: String::new(),
            repo: String::new(),
            tag: branch.map(str::to_owned),
            mount_path: mount_path(name),
            app_name: String::new(),
            required_by: None,
            local_resolution: Vec::new(),
        };
        let in_bench = bench.join("apps").join(name);
        if in_bench.exists() {
            app.origin = Origin::InBench;
            app.mount_path = in_bench;
            app.details_from_disk(bench, branch)?;
        } else if app.mount_path.exists() {
            app.origin = Origin::OnDisk;
            app.details_from_disk(bench, branch)?;
        } else if is_file_url(name) {
            // The reference goes on to look the URL up on GitHub as if it were an app's name.
            return Err(OpError::Failed(format!(
                "{} does not exist on this machine.",
                app.mount_path.display()
            )));
        } else if is_git_url(name) {
            app.origin = Origin::Url;
            (app.org, app.repo) = parse_git_url(name).ok_or_else(|| {
                OpError::Failed(format!(
                    "cannot tell the organisation and repository of {name}"
                ))
            })?;
            app.app_name = app.repo.clone();
        } else {
            app.details_from_tag(branch, using_cached)?;
            app.app_name = app.repo.clone();
        }
        Ok(app)
    }

    /// `_setup_details_from_mounted_disk` (`bench/app.py:117-129`).
    fn details_from_disk(&mut self, bench: &Path, branch: Option<&str>) -> Result<(), OpError> {
        if !is_git_repo(&self.mount_path) {
            return Err(OpError::Failed(format!(
                "{} is not a git repository.",
                self.mount_path.display()
            )));
        }
        let in_apps = self.mount_path.parent() == Some(bench.join("apps").as_path());
        self.app_name = if in_apps {
            file_name(&self.mount_path)
        } else {
            clone_folder(&self.mount_path)
        };
        let remotes = capture(
            &self.mount_path,
            "git",
            &["config", "--local", "--get-regexp", r"^remote\..*\.url$"],
        )
        .unwrap_or_default();
        let first = remotes
            .lines()
            .next()
            .and_then(|line| line.split_once(' '))
            .map(|(_, url)| url.trim().to_owned());
        match first {
            Some(url) => {
                // A remote the reference cannot split stops it with a traceback, and one
                // ending in `/.` names nothing; the folder name is enough to go on.
                (self.org, self.repo) = parse_git_url(&url)
                    .filter(|(_, repo)| !repo.is_empty())
                    .unwrap_or_else(|| (String::new(), self.app_name.clone()));
                if branch.is_none() {
                    self.tag = capture(
                        &self.mount_path,
                        "git",
                        &["symbolic-ref", "-q", "--short", "HEAD"],
                    )
                    .ok()
                    .filter(|name| !name.is_empty());
                }
            }
            None => {
                self.org = self
                    .mount_path
                    .parent()
                    .map(|parent| parent.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.repo = self.app_name.clone();
            }
        }
        Ok(())
    }

    /// `fetch_details_from_tag` (`bench/utils/__init__.py:474-493`).
    fn details_from_tag(
        &mut self,
        branch: Option<&str>,
        using_cached: bool,
    ) -> Result<(), OpError> {
        let (path, tag) = match self.name.split('@').collect::<Vec<_>>().as_slice() {
            [path] => (*path, None),
            [path, tag] => (*path, Some(*tag)),
            _ => {
                return Err(OpError::Failed(format!(
                    "cannot read {:?} as an app name with a tag",
                    self.name
                )))
            }
        };
        match path.split('/').collect::<Vec<_>>().as_slice() {
            [org, repo] => {
                self.org = (*org).to_owned();
                self.repo = (*repo).to_owned();
            }
            parts => {
                let repo = parts[0];
                self.repo = repo.to_owned();
                self.org = match ["frappe", "erpnext"]
                    .into_iter()
                    .find(|org| on_github(org, repo))
                {
                    Some(org) => org.to_owned(),
                    None if using_cached => String::new(),
                    None => {
                        return Err(OpError::Failed(format!(
                            "{repo} not found under frappe or erpnext GitHub accounts"
                        )))
                    }
                };
            }
        }
        self.tag = tag
            .filter(|tag| !tag.is_empty())
            .or(branch)
            .map(str::to_owned);
        Ok(())
    }

    /// What `git clone` is given (`bench/app.py:150-164`). A repository on this
    /// machine is given by its full path: the clone runs inside `apps/`, where
    /// a relative path would point somewhere else.
    pub(crate) fn url(&self) -> String {
        match self.origin {
            Origin::Url => self.name.clone(),
            Origin::InBench => self.mount_path.to_string_lossy().into_owned(),
            Origin::OnDisk if is_file_url(&self.name) => self.name.clone(),
            Origin::OnDisk => self.mount_path.to_string_lossy().into_owned(),
            Origin::NameTag => format!("https://github.com/{}/{}.git", self.org, self.repo),
        }
    }

    fn on_this_machine(&self) -> bool {
        matches!(self.origin, Origin::InBench | Origin::OnDisk)
    }
}

// ------------------------------------------------------------------- network

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent("rbench")
        .build()
}

/// Whether `org/repo` exists on GitHub (`bench/utils/__init__.py:454-471`,
/// which asks the API first and the site when the API refuses).
fn on_github(org: &str, repo: &str) -> bool {
    agent()
        .head(&format!("https://github.com/{org}/{repo}"))
        .call()
        .is_ok()
}

pub(crate) fn http_text(url: &str) -> Result<String, String> {
    agent()
        .get(url)
        .call()
        .map_err(|err| format!("{url}: {err}"))?
        .into_string()
        .map_err(|err| format!("{url}: {err}"))
}

// -------------------------------------------------------------- dependencies

/// The list after the first `required_apps = ` in a hooks file
/// (`bench/utils/app.py:202-212`). `None` when there is no such line;
/// `Some(Err)` when the line is not a plain list of strings.
fn required_apps(hooks: &str) -> Option<Result<Vec<String>, ()>> {
    let mut from = 0;
    let value = loop {
        let found = from + hooks[from..].find("required_apps")?;
        let rest = &hooks[found + "required_apps".len()..];
        let after_name = rest.trim_start();
        if after_name.len() < rest.len() {
            if let Some(after_equals) = after_name.strip_prefix('=') {
                let value = after_equals.trim_start();
                if value.len() < after_equals.len() {
                    break value.lines().next().unwrap_or_default();
                }
            }
        }
        from = found + 1;
    };
    Some(string_list(value).ok_or(()))
}

/// A Python list of string literals on one line, with an optional comment after it.
fn string_list(text: &str) -> Option<Vec<String>> {
    let mut rest = text.trim().strip_prefix('[')?.trim_start();
    let mut items = Vec::new();
    loop {
        if let Some(after) = rest.strip_prefix(']') {
            let after = after.trim();
            return (after.is_empty() || after.starts_with('#')).then_some(items);
        }
        let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let end = rest[1..].find(quote)?;
        items.push(rest[1..=end].to_owned());
        rest = rest[end + 2..].trim_start();
        match rest.strip_prefix(',') {
            Some(after) => rest = after.trim_start(),
            None if rest.starts_with(']') => {}
            None => return None,
        }
    }
}

/// Apps named in the app's `required_apps` hook (`bench/app.py:277-290`).
/// For an app on this machine the hooks file is read from its folder; for
/// one on GitHub it is fetched at the tag, or at `develop` without one.
fn dependencies(app: &AppRef) -> Result<Vec<String>, OpError> {
    if app.on_this_machine() {
        let hooks = app.mount_path.join(&app.app_name).join("hooks.py");
        let Ok(text) = fs::read_to_string(&hooks) else {
            return Ok(Vec::new());
        };
        return match required_apps(&text) {
            None => Ok(Vec::new()),
            Some(Ok(list)) => Ok(list),
            Some(Err(())) => Err(OpError::Failed(format!(
                "cannot read required_apps in {}: it is not a plain list of names.",
                hooks.display()
            ))),
        };
    }
    let reference = app.tag.as_deref().unwrap_or("develop");
    let url = format!(
        "https://raw.githubusercontent.com/{}/{}/{reference}/{}/hooks.py",
        app.org, app.repo, app.repo
    );
    Ok(http_text(&url)
        .ok()
        .and_then(|text| required_apps(&text))
        .and_then(Result::ok)
        .unwrap_or_default())
}

/// `make_resolution_plan` (`bench/app.py:608-625`): the app first, then every
/// app it needs, each once. `stack` holds the apps being planned, so two apps
/// that require each other end the walk instead of repeating it forever.
fn make_plan(bench: &Path, app: AppRef, stack: &mut Vec<String>) -> Result<Vec<AppRef>, OpError> {
    let needed = dependencies(&app)?;
    let mut resolution = vec![app];
    stack.push(resolution[0].app_name.clone());
    for name in needed {
        let mut dep = AppRef::resolve(bench, &name, None, false)?;
        dep.required_by = Some(resolution[0].name.clone());
        if resolution
            .iter()
            .any(|known| known.app_name == dep.app_name)
        {
            println!("{} is already resolved skipping", dep.app_name);
            continue;
        }
        if stack.contains(&dep.app_name) {
            continue;
        }
        for found in make_plan(bench, dep, stack)? {
            match resolution
                .iter_mut()
                .find(|known| known.app_name == found.app_name)
            {
                Some(known) => *known = found,
                None => resolution.push(found),
            }
        }
        resolution[0].local_resolution = resolution
            .iter()
            .rev()
            .map(|known| known.app_name.clone())
            .collect();
    }
    stack.pop();
    Ok(resolution)
}

/// Plan `--resolve-deps` and print it as the reference does (`bench/app.py:703-709`).
pub(crate) fn plan_dependencies(bench: &Path, app: &AppRef) -> Result<Vec<AppRef>, OpError> {
    let plan = make_plan(bench, app.clone(), &mut Vec::new())?;
    println!("Following apps will be installed");
    for (index, item) in plan.iter().rev().enumerate() {
        let required_by = item
            .required_by
            .as_ref()
            .map(|by| format!("(required by {by})"))
            .unwrap_or_default();
        println!("{}. {} {required_by}", index + 1, item.name);
    }
    Ok(plan)
}

/// Whether the installed app is on the branch the plan wants
/// (`bench/app.py:808-844`). Only the wording of one message depends on it.
fn installed_is_compatible(bench: &Path, app: &AppRef) -> bool {
    let dir = bench.join("apps").join(&app.app_name);
    let recorded = fs::read_to_string(bench.join("sites").join("apps.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|states| {
            states[&app.app_name]["resolution"]["branch"]
                .as_str()
                .map(|branch| branch.trim().to_owned())
        });
    let Some(installed) =
        recorded.or_else(|| capture(&dir, "git", &["rev-parse", "--abbrev-ref", "HEAD"]).ok())
    else {
        return false;
    };
    match &app.tag {
        Some(tag) => *tag == installed,
        None => capture(
            &dir,
            "git",
            &["config", &format!("branch.{installed}.remote")],
        )
        .and_then(|remote| {
            capture(
                &dir,
                "git",
                &["symbolic-ref", &format!("refs/remotes/{remote}/HEAD")],
            )
        })
        .is_ok_and(|head| head.rsplit('/').next() == Some(installed.as_str())),
    }
}

/// `install_resolved_deps` (`bench/app.py:792-859`). An app that is already
/// in the bench is kept: the reference asks whether to replace it.
fn install_plan(bench: &Path, plan: &[AppRef], request: &Request<'_>) -> Result<(), OpError> {
    for app in plan.iter().rev().filter(|app| app.app_name != "frappe") {
        if bench.join("apps").join(&app.app_name).is_dir() {
            let prefix = if installed_is_compatible(bench, app) {
                "C"
            } else {
                "Inc"
            };
            println!(
                "{prefix}ompatible version of {} is already installed",
                app.app_name
            );
            println!(
                "Keeping the installed {}; remove it with `rbench remove-app {}` to fetch it again.",
                app.app_name, app.app_name
            );
            continue;
        }
        fetch(bench, app, false)?;
        install(
            bench,
            app,
            &InstallOptions {
                skip_assets: request.skip_assets,
                verbose: request.verbose,
                resolved: true,
                using_cached: false,
            },
        )?;
    }
    Ok(())
}

// --------------------------------------------------------------------- steps

/// One `get-app`, as the command line or `init` asks for it.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Request<'a> {
    pub(crate) source: &'a str,
    pub(crate) branch: Option<&'a str>,
    pub(crate) skip_assets: bool,
    pub(crate) verbose: bool,
    pub(crate) overwrite: bool,
    pub(crate) soft_link: bool,
    pub(crate) cache_key: Option<&'a str>,
    pub(crate) compress_artifacts: bool,
    /// `init --ignore-exist`: an app that is already there is left as it is.
    pub(crate) keep_existing: bool,
}

struct InstallOptions {
    skip_assets: bool,
    verbose: bool,
    resolved: bool,
    using_cached: bool,
}

/// `shallow_clone` is on and this is not a release bench (`bench/bench.py:79-86`).
fn shallow_clone(bench: &Path) -> bool {
    fs::read_to_string(bench.join("sites").join("common_site_config.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|config| {
            let on = |key: &str| match config.get(key) {
                Some(Value::Bool(value)) => *value,
                Some(Value::Number(number)) => number.as_f64() != Some(0.0),
                Some(Value::String(text)) => !text.is_empty(),
                _ => false,
            };
            on("shallow_clone") && !on("release_bench")
        })
}

/// `App.get` (`bench/app.py:187-206`): clone into `apps/`, or link the folder there.
fn fetch(bench: &Path, app: &AppRef, soft_link: bool) -> Result<(), OpError> {
    let apps_dir = bench.join("apps");
    println!("Getting {}", app.repo);
    if soft_link {
        let target = app.mount_path.to_string_lossy().into_owned();
        let mut args = vec!["-s", target.as_str()];
        if file_name(&app.mount_path) != app.app_name {
            args.push(&app.app_name);
        }
        return ops::exec(&apps_dir, "ln", &args).map_err(OpError::Failed);
    }
    let url = app.url();
    let mut args = vec!["clone", url.as_str()];
    // The reference builds the line from three slots, so an unused one leaves two spaces.
    let branch = app
        .tag
        .as_ref()
        .map(|tag| format!("--branch {tag}"))
        .unwrap_or_default();
    if let Some(tag) = &app.tag {
        args.extend(["--branch", tag]);
    }
    let shallow = if shallow_clone(bench) {
        args.extend(["--depth", "1"]);
        "--depth 1"
    } else {
        ""
    };
    args.extend(["--origin", "upstream"]);
    let shown = format!("git clone {url} {branch} {shallow} --origin upstream");
    ops::exec_shown(&apps_dir, &shown, "git", &args).map_err(OpError::Failed)
}

fn bench_table(app_dir: &Path, key: &str) -> Option<toml::Table> {
    fs::read_to_string(app_dir.join("pyproject.toml"))
        .ok()?
        .parse::<toml::Table>()
        .ok()?
        .get("tool")?
        .get("bench")?
        .get(key)?
        .as_table()
        .cloned()
}

/// `validate_app_dependencies` (`bench/app.py:314-323, 497-518`): warnings only.
fn warn_about_dependencies(bench: &Path, app: &AppRef) {
    let apps_dir = bench.join("apps");
    let Some(wanted) = bench_table(&apps_dir.join(&app.app_name), "frappe-dependencies") else {
        return;
    };
    for (dep, rule) in &wanted {
        let dep_dir = apps_dir.join(dep);
        if !dep_dir.is_dir() {
            println!("Required frappe-dependency '{dep}' not found.");
            continue;
        }
        let (Some(have), Some(rule)) = (ops::current_version(&dep_dir, dep), rule.as_str()) else {
            continue;
        };
        match crate::more::satisfies(&have, rule) {
            Some(true) => {}
            Some(false) => println!(
                "Installed frappe-dependency '{dep}' version '{have}' does not satisfy required \
                 version '{rule}'. App '{}' might not work as expected.",
                app.name
            ),
            None => println!(
                "App '{}' requires '{dep}{rule}'; rbench cannot check that kind of version rule.",
                app.name
            ),
        }
    }
}

/// `App.install` and `install_app` (`bench/app.py:231-263, 891-974`): Python
/// package, development packages on a developer bench, JS packages, the
/// record in `sites/`, and the assets. Returns the app's name.
fn install(bench: &Path, app: &AppRef, options: &InstallOptions) -> Result<String, OpError> {
    warn_about_dependencies(bench, app);
    let apps_dir = bench.join("apps");
    let folder = apps_dir.join(&app.app_name);
    // The distribution name wins over the folder name (bench/utils/app.py:243-284).
    let name = ops::project_field(&folder, "name").ok_or_else(|| {
        OpError::Failed(
            "Could not determine the package name from pyproject.toml \
             (rbench does not read setup.cfg or setup.py)."
                .to_owned(),
        )
    })?;
    if name != app.app_name {
        fs::rename(&folder, apps_dir.join(&name)).map_err(|e| failed("rename app folder", e))?;
    }
    if !options.resolved && app.app_name != "frappe" {
        println!(
            "Ignoring dependencies of {}. To install dependencies use --resolve-deps",
            app.name
        );
    }
    ops::install_packages(bench, &name, options.verbose, options.using_cached)?;
    ops::sync_states_with(
        bench,
        Some((&name, app.tag.as_deref())),
        &app.local_resolution,
    )?;
    if !options.skip_assets {
        ops::build_assets_with(bench, Some(&name), options.using_cached)?;
    }
    Ok(name)
}

/// Move an app folder to `archived/apps/<app>-<date>` (`bench/app.py:208-229`).
fn archive(bench: &Path, app: &str) -> Result<(), OpError> {
    let archived = bench.join("archived").join("apps");
    fs::create_dir_all(&archived).map_err(|e| failed(archived.display(), e))?;
    let base = format!("{app}-{}", crate::more::today());
    let name = ops::available_folder_name(&base, &archived);
    let from = bench.join("apps").join(app);
    fs::rename(&from, archived.join(&name)).map_err(|e| failed(from.display(), e))?;
    println!("INFO: App moved from apps/{app} to archived/apps/{name}");
    Ok(())
}

fn present(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// What can be told is wrong with a request before anything is fetched.
pub(crate) fn check(
    app: &AppRef,
    request: &Request<'_>,
    resolve_deps: bool,
) -> Result<(), OpError> {
    if request.soft_link && app.origin == Origin::Url {
        return Err(OpError::Usage(format!(
            "--soft-link needs an app folder on this machine, and {} is a URL. Nothing was run.",
            app.name
        )));
    }
    if request.soft_link && !app.on_this_machine() {
        return Err(OpError::Usage(format!(
            "--soft-link needs an app folder on this machine, and there is no folder {}. Nothing was run.",
            app.mount_path.display()
        )));
    }
    if resolve_deps && request.cache_key.is_some() {
        return Err(OpError::Usage(
            "--resolve-deps and --cache-key cannot be used together: the reference never caches an \
             app it installs with its dependencies. Nothing was run."
                .to_owned(),
        ));
    }
    if resolve_deps && request.soft_link {
        return Err(OpError::Usage(
            "--resolve-deps and --soft-link cannot be used together. Nothing was run.".to_owned(),
        ));
    }
    Ok(())
}

/// `get_app` (`bench/app.py:659-789`) inside an existing bench. `plan` is the
/// result of `plan_dependencies` for `--resolve-deps`.
pub(crate) fn get(
    bench: &Path,
    request: &Request<'_>,
    app: AppRef,
    plan: Option<Vec<AppRef>>,
) -> Result<(), OpError> {
    if let Some(plan) = plan {
        return install_plan(bench, &plan, request);
    }
    let mut app = app;
    let folder = bench.join("apps").join(&app.app_name);
    let exists = present(&folder);
    let refuse = |what: &str| {
        OpError::Failed(format!(
            "A directory for the application '{}' already exists{what}. Use --overwrite to move it \
             to archived/apps and fetch the app again. Nothing was changed.",
            app.repo
        ))
    };
    let replaceable = |app: &AppRef| -> Result<(), OpError> {
        if app.mount_path == folder {
            return Err(OpError::Failed(format!(
                "{} is the app's own folder in this bench, so there is nothing to fetch it from. \
                 Nothing was changed.",
                folder.display()
            )));
        }
        Ok(())
    };

    // An archive from an earlier `get-app --cache-key` stands in for the clone
    // (bench/app.py:691-694), for file:// sources only.
    if let Some(key) = request.cache_key.filter(|_| is_file_url(request.source)) {
        if let Some(archive_path) = cache::usable(&app.app_name, key) {
            if exists {
                if !request.overwrite {
                    return Err(refuse(" and the cache holds this app"));
                }
                replaceable(&app)?;
                archive(bench, &app.app_name)?;
            }
            if cache::extract(&archive_path, &bench.join("apps"), &app.app_name) {
                // The source becomes the app's name when the URL ends in it (bench/app.py:445-449).
                let base = request.source.rsplit('/').next().unwrap_or_default();
                if !base.is_empty() && cache::find(base, key).is_some() {
                    app = AppRef::resolve(bench, base, request.branch, true)?;
                }
                install(
                    bench,
                    &app,
                    &InstallOptions {
                        skip_assets: request.skip_assets,
                        verbose: request.verbose,
                        resolved: false,
                        using_cached: true,
                    },
                )?;
                return Ok(());
            }
        }
    }

    if present(&folder) {
        if request.keep_existing {
            println!(
                "apps/{} is already there; it was left as it is.",
                app.app_name
            );
            return Ok(());
        }
        if !request.overwrite {
            return Err(refuse(""));
        }
        replaceable(&app)?;
        archive(bench, &app.app_name)?;
    }
    fetch(bench, &app, request.soft_link)?;
    let name = install(
        bench,
        &app,
        &InstallOptions {
            skip_assets: request.skip_assets,
            verbose: request.verbose,
            resolved: false,
            using_cached: false,
        },
    )?;
    if let Some(key) = request.cache_key {
        cache::store(bench, &name, key, request.compress_artifacts);
    }
    Ok(())
}

// ---------------------------------------------------------------- clone-from

/// `init --clone-from` (`bench/utils/bench.py:526-563`): copy another bench's
/// apps, bring each up to date and install it into the new bench.
pub(crate) fn copy_apps_from(bench: &Path, source: &Path, update: bool) -> Result<(), OpError> {
    let run = |cwd: &Path, program: &str, args: &[&str]| {
        capture(cwd, program, args)
            .map_err(|err| OpError::Failed(format!("{program} {}: {err}", args.join(" "))))
    };
    let target = bench.to_string_lossy().into_owned();
    println!("Copying apps from {}...", source.display());
    run(
        bench,
        "cp",
        &["-R", &source.join("apps").to_string_lossy(), &target],
    )?;
    let node_modules = source.join("node_modules");
    if node_modules.exists() {
        println!("Copying node_modules from {}...", source.display());
        run(
            bench,
            "cp",
            &["-R", &node_modules.to_string_lossy(), &target],
        )?;
    }
    let apps_txt = source.join("sites").join("apps.txt");
    let apps = fs::read_to_string(&apps_txt).map_err(|e| failed(apps_txt.display(), e))?;
    for app in apps.lines().filter(|line| !line.is_empty()) {
        let app_dir = bench.join("apps").join(app);
        let _ = fs::remove_dir_all(app_dir.join(format!("{app}.egg-info")));
        if update && app_dir.join(".git").exists() {
            let remotes = run(&app_dir, "git", &["remote"])?;
            let remote = if remotes.lines().any(|name| name == "upstream") {
                "upstream".to_owned()
            } else {
                remotes.lines().next().unwrap_or_default().to_owned()
            };
            println!("Cleaning up {app}");
            let branch = run(&app_dir, "git", &["rev-parse", "--abbrev-ref", "HEAD"])?;
            run(&app_dir, "git", &["reset", "--hard"])?;
            run(&app_dir, "git", &["pull", "--rebase", &remote, &branch])?;
        }
        ops::install_packages(bench, app, false, false)?;
        ops::sync_states_with(bench, Some((app, None)), &[])?;
    }
    Ok(())
}

// --------------------------------------------------------------------- cache

/// The get-app cache: one tar file per app and key in `~/.cache/bench/apps`,
/// named `<app>.<key>.md5-<md5 of the file>.tar` or `.tgz`
/// (`bench/app.py:325-437, 1093-1145`).
pub(crate) mod cache {
    use super::*;
    use md5::{Digest, Md5};

    const MAX_ENTRIES: u64 = 150_000;
    const MAX_BYTES: u64 = 1_000_000_000;

    #[cfg(test)]
    thread_local! {
        /// Tests keep their archives in a folder of their own instead of the home folder.
        pub(super) static TEST_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
    }

    fn dir() -> Option<PathBuf> {
        #[cfg(test)]
        if let Some(dir) = TEST_DIR.with(|dir| dir.borrow().clone()) {
            fs::create_dir_all(&dir).ok()?;
            return Some(dir);
        }
        let dir = crate::more::cache_dir()?;
        fs::create_dir_all(&dir).ok()?;
        Some(dir)
    }

    fn md5_of(path: &Path) -> std::io::Result<String> {
        let mut file = fs::File::open(path)?;
        let mut hasher = Md5::new();
        let mut buffer = [0u8; 65536];
        loop {
            let read = file.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
        }
        Ok(hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect())
    }

    /// The archive for an app and key, if there is one.
    pub(crate) fn find(app: &str, key: &str) -> Option<PathBuf> {
        let prefix = format!("{app}.{key}.md5-");
        fs::read_dir(dir()?)
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .find(|path| file_name(path).starts_with(&prefix))
    }

    /// The md5 in the name must be the md5 of the file (`bench/app.py:1093-1099`).
    fn hash_matches(path: &Path) -> bool {
        let name = file_name(path);
        let parts: Vec<&str> = name.split('.').collect();
        let Some(recorded) = parts
            .len()
            .checked_sub(2)
            .and_then(|index| parts[index].strip_prefix("md5-"))
        else {
            return false;
        };
        md5_of(path).is_ok_and(|actual| actual == recorded)
    }

    /// The archive, once it has been checked. One that fails a check is
    /// removed, as in the reference (`bench/app.py:1122-1145`).
    pub(crate) fn usable(app: &str, key: &str) -> Option<PathBuf> {
        let path = find(app, key)?;
        let problem = if !path.is_file() {
            "file check"
        } else if !hash_matches(&path) {
            "hash validation"
        } else {
            return Some(path);
        };
        println!(
            "Bench app-cache: {problem} failed for {}, skipping cache",
            path.display()
        );
        let _ = fs::remove_file(&path);
        None
    }

    fn reader(path: &Path) -> std::io::Result<Box<dyn Read>> {
        let file = fs::File::open(path)?;
        Ok(if file_name(path).ends_with(".tgz") {
            Box::new(flate2::read::GzDecoder::new(file))
        } else {
            Box::new(file)
        })
    }

    /// Whether a link stays inside the folder being extracted into.
    pub(super) fn link_stays_inside(entry: &Path, target: &Path, relative_to_entry: bool) -> bool {
        let mut depth: i64 = 0;
        let start = if relative_to_entry {
            entry.parent().unwrap_or(Path::new(""))
        } else {
            Path::new("")
        };
        for part in start.components().chain(target.components()) {
            match part {
                Component::Normal(_) => depth += 1,
                Component::ParentDir => depth -= 1,
                Component::CurDir => {}
                _ => return false,
            }
            if depth < 0 {
                return false;
            }
        }
        true
    }

    /// Extract with the limits and the link rules of the reference
    /// (`bench/utils/__init__.py:616-648`, Python's `data` filter).
    fn unpack(archive: &Path, into: &Path) -> Result<(), String> {
        let mut tar = tar::Archive::new(reader(archive).map_err(|e| e.to_string())?);
        let (mut count, mut size) = (0u64, 0u64);
        for entry in tar.entries().map_err(|e| e.to_string())? {
            let mut entry = entry.map_err(|e| e.to_string())?;
            count += 1;
            size += entry.header().size().unwrap_or(0);
            if count > MAX_ENTRIES {
                return Err(format!("Number of entries exceeds threshold ({count})"));
            }
            if size > MAX_BYTES {
                return Err(format!("Extracted size exceeds threshold ({size})"));
            }
            let path = entry.path().map_err(|e| e.to_string())?.into_owned();
            if path
                .components()
                .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
            {
                return Err(format!("{} would be written outside apps", path.display()));
            }
            let kind = entry.header().entry_type();
            if kind.is_symlink() || kind.is_hard_link() {
                let target = entry
                    .link_name()
                    .map_err(|e| e.to_string())?
                    .map(|target| target.into_owned())
                    .unwrap_or_default();
                if target.is_absolute() {
                    // Links Frappe makes after extraction; the reference skips them.
                    continue;
                }
                if !link_stays_inside(&path, &target, kind.is_symlink()) {
                    return Err(format!("{} links outside apps", path.display()));
                }
            } else if !(kind.is_file() || kind.is_dir()) {
                return Err(format!("{} is not a file, folder or link", path.display()));
            }
            entry.set_preserve_mtime(true);
            if !entry.unpack_in(into).map_err(|e| e.to_string())? {
                return Err(format!("{} would be written outside apps", path.display()));
            }
        }
        Ok(())
    }

    /// `App.get_cached` (`bench/app.py:361-395`). `false` leaves no app folder behind.
    pub(crate) fn extract(archive: &Path, apps_dir: &Path, app: &str) -> bool {
        println!(
            "Bench app-cache: extracting {app} from {}",
            archive.display()
        );
        match unpack(archive, apps_dir) {
            Ok(()) => {
                println!("Bench app-cache: extraction succeeded for {app}");
                true
            }
            Err(problem) => {
                println!("Bench app-cache: extraction failed for {app}");
                eprintln!("rbench: {problem}");
                let _ = fs::remove_dir_all(apps_dir.join(app));
                false
            }
        }
    }

    /// Version rule for frappe in the app's pyproject (`bench/app.py:547-565`).
    fn required_frappe(app_dir: &Path) -> Option<String> {
        let rule = bench_table(app_dir, "frappe-dependencies")
            .and_then(|deps| deps.get("frappe")?.as_str().map(str::to_owned))
            .filter(|rule| !rule.is_empty());
        if rule.is_none() {
            println!(
                "Required frappe version not set in pyproject.toml, \
                 please refer: https://github.com/frappe/bench/issues/1524"
            );
        }
        rule
    }

    /// Frappe 15.12.0 is the first that can build from a cached app
    /// (`bench/app.py:468-494`): a plain version must be at least that, and a
    /// rule must leave 15.12.0 out.
    fn frappe_can_use_cached(app_dir: &Path) -> bool {
        let Some(rule) = required_frappe(app_dir) else {
            return false;
        };
        let plain = rule
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_digit());
        let verdict = if plain {
            crate::more::satisfies(&rule, ">=15.12.0")
        } else {
            crate::more::satisfies("15.12.0", &rule).map(|inside| !inside)
        };
        verdict.unwrap_or_else(|| {
            println!("Bench app-cache: invalid value found for frappe version '{rule}'");
            false
        })
    }

    /// `remove_unused_node_modules` (`bench/app.py:568-605`): `node_modules`
    /// of sub-folders whose build script is a Vite build are not kept.
    fn prune(app_dir: &Path) {
        if !frappe_can_use_cached(app_dir) {
            return;
        }
        let mut folders: Vec<PathBuf> = fs::read_dir(app_dir)
            .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
            .unwrap_or_default();
        folders.sort();
        for folder in folders.into_iter().filter(|path| path.is_dir()) {
            let node_modules = folder.join("node_modules");
            let vite = fs::read_to_string(folder.join("package.json"))
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .is_some_and(|package| {
                    package["scripts"]["build"]
                        .as_str()
                        .is_some_and(|script| script.contains("vite build"))
                });
            if vite && node_modules.is_dir() {
                // The reference prints the path from the bench folder.
                println!(
                    "Bench app-cache: removing apps/{}/{}/node_modules",
                    file_name(app_dir),
                    file_name(&folder)
                );
                let _ = fs::remove_dir_all(&node_modules);
            }
        }
    }

    fn add<W: Write>(tar: &mut tar::Builder<W>, path: &Path, name: &Path) -> std::io::Result<()> {
        let meta = path.symlink_metadata()?;
        if !meta.is_dir() {
            return tar.append_path_with_name(path, name);
        }
        tar.append_dir(name, path)?;
        let mut children: Vec<PathBuf> = fs::read_dir(path)?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(|entry| entry.path())
            .collect();
        children.sort();
        for child in children {
            let child_name = name.join(child.file_name().unwrap_or_default());
            add(tar, &child, &child_name)?;
        }
        Ok(())
    }

    fn write_archive(app_dir: &Path, app: &str, to: &Path, compress: bool) -> std::io::Result<()> {
        let file = fs::File::create(to)?;
        if compress {
            let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::best());
            let mut tar = tar::Builder::new(encoder);
            tar.follow_symlinks(false);
            add(&mut tar, app_dir, Path::new(app))?;
            tar.into_inner()?.finish()?.flush()
        } else {
            let mut tar = tar::Builder::new(file);
            tar.follow_symlinks(false);
            add(&mut tar, app_dir, Path::new(app))?;
            tar.into_inner()?.flush()
        }
    }

    /// `App.set_cache` (`bench/app.py:397-437`). A failure is a warning: the
    /// app itself is installed by now.
    pub(crate) fn store(bench: &Path, app: &str, key: &str, compress: bool) -> bool {
        let app_dir = bench.join("apps").join(app);
        let Some(dir) = dir().filter(|_| app_dir.is_dir()) else {
            return false;
        };
        let extension = if compress { "tgz" } else { "tar" };
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let temporary = dir.join(format!(
            "{app}.{:x}{unique:x}.{extension}",
            std::process::id()
        ));
        println!(
            "Bench app-cache: caching {app}{}",
            if compress { " (compressed)" } else { "" }
        );
        prune(&app_dir);
        let stored = write_archive(&app_dir, app, &temporary, compress).and_then(|()| {
            let hashed = dir.join(format!(
                "{app}.{key}.md5-{}.{extension}",
                md5_of(&temporary)?
            ));
            fs::rename(&temporary, &hashed)?;
            Ok(hashed)
        });
        match stored {
            Ok(hashed) => {
                println!(
                    "Bench app-cache: caching succeeded for {app} as {}",
                    hashed.display()
                );
                true
            }
            Err(problem) => {
                let _ = fs::remove_file(&temporary);
                println!("WARN: Bench app-cache: caching failed for {app} {problem}");
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_workspace::testing::TempBench;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .output()
            .unwrap();
        assert!(status.status.success(), "git {args:?}");
    }

    /// A git repository holding a minimal app, inside the temporary bench's folder.
    fn repo(bench: &TempBench, relative: &str, hooks: &str) -> PathBuf {
        let name = relative.rsplit('/').next().unwrap();
        bench.write(&format!("{relative}/{name}/hooks.py"), hooks);
        bench.write(&format!("{relative}/{name}/modules.txt"), "");
        bench.write(&format!("{relative}/{name}/patches.txt"), "");
        let dir = bench.path(relative);
        git(&dir, &["init", "-q", "-b", "trunk"]);
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "x"]);
        dir
    }

    #[test]
    fn urls_and_name_tags_are_told_apart() {
        assert!(is_git_url("https://github.com/frappe/erpnext"));
        assert!(is_git_url("git@github.com:frappe/erpnext.git"));
        assert!(is_git_url("ssh://git@host/frappe/erpnext"));
        assert!(!is_git_url("frappe/erpnext@version-16"));
        assert!(!is_git_url("file:///srv/erpnext"));
        assert_eq!(
            parse_git_url("https://github.com/frappe/erpnext.git"),
            Some(("frappe".to_owned(), "erpnext".to_owned()))
        );
        assert_eq!(
            parse_git_url("git@gitlab.com:group/sub/app.git"),
            Some(("group/sub".to_owned(), "app".to_owned()))
        );
        assert_eq!(
            parse_git_url("/srv/mirrors/frappe"),
            Some(("mirrors".to_owned(), "frappe".to_owned()))
        );
        assert_eq!(parse_git_url("frappe"), None);
    }

    #[test]
    fn a_name_with_an_organisation_needs_no_lookup() {
        let bench = TempBench::new();
        let app = AppRef::resolve(&bench.root, "acme/widgets@v2", Some("main"), false).unwrap();
        assert_eq!(app.origin, Origin::NameTag);
        assert_eq!(
            (app.org.as_str(), app.repo.as_str(), app.tag.as_deref()),
            ("acme", "widgets", Some("v2"))
        );
        assert_eq!(app.url(), "https://github.com/acme/widgets.git");
        let app = AppRef::resolve(&bench.root, "acme/widgets", Some("main"), false).unwrap();
        assert_eq!(app.tag.as_deref(), Some("main"));
        let app = AppRef::resolve(
            &bench.root,
            "https://example.com/acme/widgets.git/",
            None,
            false,
        )
        .unwrap();
        assert_eq!(
            (app.origin, app.app_name.as_str(), app.tag),
            (Origin::Url, "widgets", None)
        );
    }

    #[test]
    fn a_folder_on_this_machine_gives_its_name_remote_and_branch() {
        let bench = TempBench::new();
        let plain = repo(&bench, "outside/plain", "");
        let source = plain.to_string_lossy().into_owned();
        // An absolute path counts as in the bench, as in the reference.
        let app = AppRef::resolve(&bench.root, &source, None, false).unwrap();
        assert_eq!(app.origin, Origin::InBench);
        assert_eq!(
            (app.app_name.as_str(), app.repo.as_str(), app.tag.clone()),
            ("plain", "plain", None)
        );
        assert_eq!(app.url(), source);

        git(
            &plain,
            &[
                "remote",
                "add",
                "origin",
                "https://example.com/acme/renamed.git",
            ],
        );
        let url = format!("file://{source}");
        let app = AppRef::resolve(&bench.root, &url, None, false).unwrap();
        assert_eq!(app.origin, Origin::OnDisk);
        assert_eq!(
            (app.app_name.as_str(), app.repo.as_str(), app.tag.as_deref()),
            ("plain", "renamed", Some("trunk"))
        );
        assert_eq!(app.url(), url);
        let app = AppRef::resolve(&bench.root, &url, Some("v1"), false).unwrap();
        assert_eq!(app.tag.as_deref(), Some("v1"));

        bench.write("outside/not_git/readme", "");
        let not_git = bench.path("outside/not_git").to_string_lossy().into_owned();
        assert!(AppRef::resolve(&bench.root, &not_git, None, false).is_err());
    }

    #[test]
    fn a_source_folder_ending_in_git_is_found_where_it_was_put() {
        let bench = TempBench::new();
        let _ = fs::create_dir_all(bench.path("apps"));
        repo(&bench, "outside/widgets", "");
        let outside = bench.path("outside");
        // `clone --bare .` leaves a remote whose URL ends in `/.`, which names nothing.
        git(
            &bench.path("outside/widgets"),
            &["clone", "-q", "--bare", ".", "../upstream.git"],
        );
        let bare = outside.join("upstream.git").display().to_string();
        for source in [format!("file://{bare}"), bare] {
            let app = AppRef::resolve(&bench.root, &source, Some("trunk"), false).unwrap();
            assert_eq!(
                (app.app_name.as_str(), app.repo.as_str()),
                ("upstream", "upstream")
            );
            fetch(&bench.root, &app, false).unwrap();
            assert!(bench.path("apps/upstream/widgets/hooks.py").is_file());
            fs::remove_dir_all(bench.path("apps/upstream")).unwrap();
        }

        git(&outside, &["clone", "-q", "widgets", "gadgets.git"]);
        let checkout = format!("file://{}", outside.join("gadgets.git").display());
        let app = AppRef::resolve(&bench.root, &checkout, None, false).unwrap();
        for soft_link in [false, true] {
            fetch(&bench.root, &app, soft_link).unwrap();
            let there = bench.path("apps").join(&app.app_name);
            assert!(there.join("widgets/hooks.py").is_file());
            assert_eq!(there.is_symlink(), soft_link);
            if !soft_link {
                fs::remove_dir_all(&there).unwrap();
            }
        }

        // A folder already in the bench is not cloned, so it keeps its name.
        repo(&bench, "apps/odd.git", "");
        let app = AppRef::resolve(&bench.root, "odd.git", None, false).unwrap();
        assert_eq!(
            (app.origin, app.app_name.as_str()),
            (Origin::InBench, "odd.git")
        );
    }

    #[test]
    fn required_apps_are_read_like_the_reference_reads_them() {
        assert_eq!(required_apps("app_name = 'x'\n"), None);
        assert_eq!(
            required_apps("x = 1\nrequired_apps = [\"frappe/erpnext\", 'hrms']  # both\n"),
            Some(Ok(vec!["frappe/erpnext".to_owned(), "hrms".to_owned()]))
        );
        assert_eq!(required_apps("required_apps = []\n"), Some(Ok(vec![])));
        assert_eq!(
            required_apps("required_apps = ['a',]\n"),
            Some(Ok(vec!["a".to_owned()]))
        );
        // No spaces around the sign: the reference's pattern does not match either.
        assert_eq!(required_apps("required_apps=['a']\n"), None);
        assert_eq!(required_apps("required_apps = get_apps()\n"), Some(Err(())));
    }

    #[test]
    fn the_plan_lists_each_needed_app_once_and_ends_on_a_loop() {
        let bench = TempBench::new();
        repo(&bench, "apps/frappe", "");
        repo(
            &bench,
            "apps/base",
            "required_apps = ['frappe', 'middle']\n",
        );
        repo(
            &bench,
            "apps/middle",
            "required_apps = ['frappe', 'base']\n",
        );
        let top = repo(
            &bench,
            "outside/top",
            "required_apps = ['middle', 'base']\n",
        );
        let url = format!("file://{}", top.display());
        let app = AppRef::resolve(&bench.root, &url, None, false).unwrap();
        let plan = plan_dependencies(&bench.root, &app).unwrap();
        let names: Vec<&str> = plan.iter().map(|app| app.app_name.as_str()).collect();
        assert_eq!(names, ["top", "middle", "frappe", "base"]);
        assert_eq!(
            plan[0].local_resolution,
            ["base", "frappe", "middle", "top"]
        );
        assert_eq!(plan[1].required_by.as_deref(), Some(url.as_str()));
        assert_eq!(plan[3].required_by.as_deref(), Some("middle"));
    }

    #[test]
    fn requests_that_cannot_work_are_refused_first() {
        let bench = TempBench::new();
        let url = AppRef::resolve(&bench.root, "https://example.com/a/b", None, false).unwrap();
        let soft = Request {
            soft_link: true,
            ..Request::default()
        };
        assert_eq!(check(&url, &soft, false).unwrap_err().exit_code(), 2);
        let cached = Request {
            cache_key: Some("k"),
            ..Request::default()
        };
        assert_eq!(check(&url, &cached, true).unwrap_err().exit_code(), 2);
        assert!(check(&url, &cached, false).is_ok());
    }

    #[test]
    fn an_app_goes_into_the_cache_and_comes_back_out() {
        let bench = TempBench::new();
        cache::TEST_DIR.with(|dir| *dir.borrow_mut() = Some(bench.path("cache")));
        bench.write(
            "apps/demo/pyproject.toml",
            "[tool.bench.frappe-dependencies]\nfrappe = \">=16.0.0,<17.0.0\"\n",
        );
        bench.write("apps/demo/demo/hooks.py", "app_name = 'demo'\n");
        bench.write(
            "apps/demo/ui/package.json",
            r#"{"scripts": {"build": "vite build"}}"#,
        );
        bench.write("apps/demo/ui/node_modules/x/index.js", "");
        bench.write(
            "apps/demo/docs/package.json",
            r#"{"scripts": {"build": "tsc"}}"#,
        );
        bench.write("apps/demo/docs/node_modules/y/index.js", "");
        std::os::unix::fs::symlink("demo/hooks.py", bench.path("apps/demo/link")).unwrap();

        for (key, compress, extension) in [("k1", false, "tar"), ("k2", true, "tgz")] {
            assert!(cache::store(&bench.root, "demo", key, compress));
            let archive = cache::usable("demo", key).unwrap();
            assert!(file_name(&archive).ends_with(extension));
            let out = bench.path(&format!("out-{key}"));
            fs::create_dir_all(&out).unwrap();
            assert!(cache::extract(&archive, &out, "demo"));
            assert_eq!(
                fs::read_to_string(out.join("demo/demo/hooks.py")).unwrap(),
                "app_name = 'demo'\n"
            );
            assert_eq!(
                fs::read_link(out.join("demo/link")).unwrap(),
                Path::new("demo/hooks.py")
            );
            // Vite's node_modules were dropped before caching; the others were kept.
            assert!(!out.join("demo/ui/node_modules").exists());
            assert!(out.join("demo/docs/node_modules/y/index.js").is_file());
        }
        assert!(!bench.path("apps/demo/ui/node_modules").exists());

        // A file that no longer matches the md5 in its name is dropped.
        let archive = cache::find("demo", "k1").unwrap();
        fs::OpenOptions::new()
            .append(true)
            .open(&archive)
            .unwrap()
            .write_all(b"x")
            .unwrap();
        assert!(cache::usable("demo", "k1").is_none());
        assert!(!archive.exists());
        assert!(cache::find("demo", "k2").is_some());
    }

    #[test]
    fn links_that_leave_the_folder_are_not_extracted() {
        let inside = |entry: &str, target: &str, symlink: bool| {
            cache::link_stays_inside(Path::new(entry), Path::new(target), symlink)
        };
        assert!(inside("app/a/link", "../b", true));
        assert!(!inside("app/link", "../../etc", true));
        assert!(!inside("app/link", "../x", false));
        assert!(inside("app/link", "app/file", false));
        assert!(!inside("app/link", "/etc/passwd", true));
    }
}
