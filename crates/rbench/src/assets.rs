//! `rbench self assets`: one manifest of what the asset builds left behind (ENV-05).
//!
//! The builds themselves stay Frappe's: `rbench build` hands over to
//! `frappe.commands.utils.build` (`frappe:frappe/commands/utils.py:51-110`), which bundles
//! every app with esbuild and runs the apps' own frontend builds. Nothing in the reference
//! says afterwards what was built or whether it is whole: `assets.json` maps bundle names
//! to hashed files, and each app frontend (ERPNext banking, the CRM frontend, the HRMS
//! frontend and roster) has its own `index.html` that names its hashed scripts. This
//! module reads both, checks that every named file exists, and can write the result as
//! one file, `sites/assets/rbench-manifest.json`, and check the disk against it later.
//! It never runs a build and writes nothing unless `--write` is given.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use bench_workspace::Workspace;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::admin::{check, Check, Level};

pub const MANIFEST: &str = "rbench-manifest.json";

/// Everything `rbench self assets` found: the manifest and the checks on it.
pub struct Report {
    pub manifest: Value,
    pub checks: Vec<Check>,
}

fn digest(path: &Path) -> Option<(String, u64)> {
    let data = fs::read(path).ok()?;
    let hash = Sha256::digest(&data);
    let hex = hash.iter().map(|b| format!("{b:02x}")).collect();
    Some((hex, data.len() as u64))
}

/// `/assets/app/x.js?v=1` as a path under `sites/assets`, or None for anything else.
fn local(assets: &Path, url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("/assets/")?;
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    if rest.is_empty() || rest.split('/').any(|part| part == "..") {
        return None;
    }
    Some(assets.join(rest))
}

/// Values of `src="…"` and `href="…"` in an HTML page that point into `/assets/`.
fn page_imports(html: &str) -> Vec<String> {
    let mut found = Vec::new();
    for attribute in ["src=\"", "href=\""] {
        let mut rest = html;
        while let Some(at) = rest.find(attribute) {
            rest = &rest[at + attribute.len()..];
            let Some(end) = rest.find('"') else { break };
            let value = &rest[..end];
            if value.starts_with("/assets/") && !found.iter().any(|f| f == value) {
                found.push(value.to_owned());
            }
            rest = &rest[end..];
        }
    }
    found.sort();
    found
}

/// Every file below `dir`, links followed, `node_modules` left out, relative to `base`.
fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if name == "node_modules" {
            continue;
        }
        if path.is_dir() {
            walk(base, &path, out);
        } else if let Ok(relative) = path.strip_prefix(base) {
            out.push(relative.to_string_lossy().into_owned());
        }
    }
}

/// Whether the app's own `package.json` declares a `build` script, which is what Frappe's
/// build runs for an app frontend.
fn has_build_script(app_dir: &Path) -> bool {
    fs::read_to_string(app_dir.join("package.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|package| package["scripts"]["build"].is_string())
}

fn entry(assets: &Path, url: &str) -> Option<Value> {
    let (sha256, bytes) = digest(&local(assets, url)?)?;
    Some(json!({ "file": url, "sha256": sha256, "bytes": bytes }))
}

/// Read the bench's built assets. Reads only.
pub fn inspect(workspace: &Workspace) -> Report {
    let root = workspace.root();
    let assets = root.join("sites").join("assets");
    // The apps the bench says it has, in its order (`sites/apps.txt`).
    let apps: Vec<String> = fs::read_to_string(root.join("sites").join("apps.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    let mut checks = Vec::new();
    let mut manifest_apps: BTreeMap<String, Value> = BTreeMap::new();

    // Bundles: assets.json and assets-rtl.json, name -> /assets/<app>/dist/...
    let mut bundles: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
    let mut missing = Vec::new();
    let mut maps_read = 0;
    for (file, suffix) in [("assets.json", ""), ("assets-rtl.json", " (rtl)")] {
        let Ok(text) = fs::read_to_string(assets.join(file)) else {
            continue;
        };
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) else {
            checks.push(check(
                file,
                Level::Fail,
                "is not a JSON object",
                "Run the build again: rbench build",
            ));
            continue;
        };
        maps_read += 1;
        for (name, target) in map {
            let Some(url) = target.as_str() else { continue };
            let app = url
                .strip_prefix("/assets/")
                .and_then(|rest| rest.split('/').next())
                .unwrap_or("?")
                .to_owned();
            match entry(&assets, url) {
                Some(value) => {
                    bundles
                        .entry(app)
                        .or_default()
                        .insert(format!("{name}{suffix}"), value);
                }
                None => missing.push(format!("{name}{suffix} -> {url}")),
            }
        }
    }
    let bundle_count: usize = bundles.values().map(BTreeMap::len).sum();
    if maps_read == 0 {
        checks.push(check(
            "bundles",
            Level::Fail,
            "sites/assets/assets.json is missing: no build has finished on this bench",
            "Build the assets: rbench build",
        ));
    } else if missing.is_empty() {
        checks.push(check(
            "bundles",
            Level::Ok,
            format!("{bundle_count} bundles named in assets.json, every file present"),
            "",
        ));
    } else {
        checks.push(check(
            "bundles",
            Level::Fail,
            format!(
                "{} of {} bundles point at a file that is not there: {}",
                missing.len(),
                bundle_count + missing.len(),
                missing
                    .iter()
                    .take(3)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
            "Run the build again: rbench build",
        ));
    }

    for app in &apps {
        let dir = assets.join(app);
        let mut record = serde_json::Map::new();
        if !dir.exists() {
            if root
                .join("apps")
                .join(app)
                .join(app)
                .join("public")
                .is_dir()
            {
                checks.push(check(
                    &format!("{app}: link"),
                    Level::Fail,
                    format!("sites/assets/{app} is missing or a broken link"),
                    "Run the build again: rbench build",
                ));
            }
            continue;
        }
        if let Some(map) = bundles.remove(app) {
            record.insert("bundles".to_owned(), json!(map));
        }

        // Frontends: a folder directly under the app's assets with its own index.html.
        let mut frontends = BTreeMap::new();
        let mut folders: Vec<_> = fs::read_dir(&dir)
            .map(|entries| entries.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        folders.sort();
        for folder in folders {
            let page = folder.join("index.html");
            let (Some(name), Ok(html)) = (
                folder.file_name().map(|n| n.to_string_lossy().into_owned()),
                fs::read_to_string(&page),
            ) else {
                continue;
            };
            let label = format!("{app}/{name}");
            let mut imports = Vec::new();
            let mut absent = Vec::new();
            for url in page_imports(&html) {
                match entry(&assets, &url) {
                    Some(value) => imports.push(value),
                    None => absent.push(url),
                }
            }
            if absent.is_empty() {
                checks.push(check(
                    &label,
                    Level::Ok,
                    format!(
                        "index.html and the {} files it loads are present",
                        imports.len()
                    ),
                    "",
                ));
            } else {
                checks.push(check(
                    &label,
                    Level::Fail,
                    format!(
                        "index.html loads {} files that are not there: {}",
                        absent.len(),
                        absent
                            .iter()
                            .take(3)
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    format!("Build that app again: rbench build --app {app}"),
                ));
            }
            let page_url = format!("/assets/{app}/{name}/index.html");
            frontends.insert(
                name,
                json!({ "entry": entry(&assets, &page_url), "imports": imports, "missing": absent }),
            );
        }
        if frontends.is_empty() && has_build_script(&root.join("apps").join(app)) {
            checks.push(check(
                &format!("{app}: frontend"),
                Level::Warn,
                "package.json has a build script, but no built frontend (a folder with index.html) is in its assets",
                format!("If the app has a frontend, its build did not finish: rbench build --app {app}"),
            ));
        }
        if !frontends.is_empty() {
            record.insert("frontends".to_owned(), json!(frontends));
        }

        // Every built file, so a later check can tell what changed.
        let mut names = Vec::new();
        walk(&assets, &dir.join("dist"), &mut names);
        if let Some(Value::Object(map)) = record.get("frontends") {
            for name in map.keys() {
                walk(&assets, &dir.join(name), &mut names);
            }
        }
        names.sort();
        let files: BTreeMap<String, String> = names
            .into_iter()
            .filter_map(|name| Some((format!("/assets/{name}"), digest(&assets.join(&name))?.0)))
            .collect();
        record.insert("files".to_owned(), json!(files));
        manifest_apps.insert(app.clone(), Value::Object(record));
    }

    let manifest = json!({ "schema": 1, "apps": manifest_apps });
    Report { manifest, checks }
}

fn files_of(manifest: &Value) -> BTreeMap<String, String> {
    let mut all = BTreeMap::new();
    if let Some(apps) = manifest["apps"].as_object() {
        for app in apps.values() {
            if let Some(files) = app["files"].as_object() {
                for (name, sha) in files {
                    all.insert(name.clone(), sha.as_str().unwrap_or_default().to_owned());
                }
            }
        }
    }
    all
}

fn sample(names: &[&String]) -> String {
    let shown: Vec<_> = names.iter().take(3).map(|n| n.as_str()).collect();
    let more = names.len().saturating_sub(shown.len());
    if more == 0 {
        shown.join(", ")
    } else {
        format!("{} and {more} more", shown.join(", "))
    }
}

/// Compare what is on disk now with the manifest written earlier.
pub fn compare(workspace: &Workspace, now: &Value) -> Check {
    let path = workspace.root().join("sites").join("assets").join(MANIFEST);
    let Some(written) = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    else {
        return check(
            "manifest",
            Level::Fail,
            format!("sites/assets/{MANIFEST} is missing or unreadable"),
            "Write it after a build: rbench self assets --write",
        );
    };
    let (before, after) = (files_of(&written), files_of(now));
    let gone: Vec<_> = before.keys().filter(|k| !after.contains_key(*k)).collect();
    let new: Vec<_> = after.keys().filter(|k| !before.contains_key(*k)).collect();
    let changed: Vec<_> = before
        .iter()
        .filter(|(k, v)| after.get(*k).is_some_and(|a| a != *v))
        .map(|(k, _)| k)
        .collect();
    if gone.is_empty() && new.is_empty() && changed.is_empty() {
        return check(
            "manifest",
            Level::Ok,
            format!("all {} built files match the manifest", before.len()),
            "",
        );
    }
    let mut parts = Vec::new();
    for (label, names) in [("missing", &gone), ("changed", &changed), ("new", &new)] {
        if !names.is_empty() {
            parts.push(format!("{} {label} ({})", names.len(), sample(names)));
        }
    }
    check(
        "manifest",
        Level::Fail,
        format!("built files differ from the manifest: {}", parts.join("; ")),
        "If a build ran since, write the manifest again: rbench self assets --write",
    )
}

/// Write the manifest next to the assets it describes, replacing the file in one step.
pub fn write(workspace: &Workspace, manifest: &Value) -> Result<PathBuf, String> {
    let path = workspace.root().join("sites").join("assets").join(MANIFEST);
    let text = serde_json::to_string_pretty(manifest).map_err(|err| err.to_string())?;
    crate::cfglock::write(&path, &format!("{text}\n"))
        .map_err(|err| format!("cannot write {}: {err}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_workspace::testing::TempBench;

    fn built() -> (TempBench, Workspace) {
        let bench = TempBench::new();
        bench.write("sites/apps.txt", "frappe\nshop\n");
        let assets = bench.path("sites/assets");
        for (path, content) in [
            ("frappe/dist/js/desk.bundle.AAAA1111.js", "desk"),
            ("shop/dist/js/shop.bundle.BBBB2222.js", "shop"),
            (
                "shop/frontend/index.html",
                r#"<script type="module" src="/assets/shop/frontend/assets/index-CCCC3333.js"></script>
<link rel="stylesheet" href="/assets/shop/frontend/assets/index-DDDD4444.css?v=2"><a href="https://example.com/x">x</a>"#,
            ),
            ("shop/frontend/assets/index-CCCC3333.js", "app"),
            ("shop/frontend/assets/index-DDDD4444.css", "css"),
            ("shop/node_modules/x/index.html", "not ours"),
        ] {
            let file = assets.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        fs::write(
            assets.join("assets.json"),
            r#"{"desk.bundle.js": "/assets/frappe/dist/js/desk.bundle.AAAA1111.js",
                "shop.bundle.js": "/assets/shop/dist/js/shop.bundle.BBBB2222.js"}"#,
        )
        .unwrap();
        let workspace = Workspace::discover(&bench.root).unwrap();
        (bench, workspace)
    }

    fn failures(checks: &[Check]) -> Vec<&str> {
        checks
            .iter()
            .filter(|c| c.level == Level::Fail)
            .map(|c| c.name.as_str())
            .collect()
    }

    #[test]
    fn a_whole_build_gives_a_manifest_with_bundles_frontends_and_digests() {
        let (_bench, workspace) = built();
        let report = inspect(&workspace);
        assert!(
            failures(&report.checks).is_empty(),
            "{:?}",
            failures(&report.checks)
        );
        let shop = &report.manifest["apps"]["shop"];
        // sha256 of the four bytes "shop"
        assert_eq!(
            shop["bundles"]["shop.bundle.js"]["sha256"],
            "8d9001d32c6a703d95921a77115050f33dd823d3f1730bd35215dcbecad6dc20"
        );
        assert_eq!(shop["bundles"]["shop.bundle.js"]["bytes"], 4);
        assert_eq!(
            shop["frontends"]["frontend"]["imports"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        // dist and the frontend, not node_modules
        assert_eq!(shop["files"].as_object().unwrap().len(), 4);
        assert!(report.manifest["apps"]["frappe"]["frontends"].is_null());
    }

    #[test]
    fn a_missing_bundle_or_frontend_script_fails() {
        let (_bench, workspace) = built();
        let assets = workspace.root().join("sites").join("assets");
        fs::remove_file(assets.join("frappe/dist/js/desk.bundle.AAAA1111.js")).unwrap();
        fs::remove_file(assets.join("shop/frontend/assets/index-CCCC3333.js")).unwrap();
        let report = inspect(&workspace);
        assert_eq!(failures(&report.checks), ["bundles", "shop/frontend"]);
    }

    #[test]
    fn a_build_script_without_a_built_frontend_is_a_warning() {
        let (bench, workspace) = built();
        bench.write(
            "apps/frappe/package.json",
            r#"{"scripts": {"build": "vite build"}}"#,
        );
        bench.write(
            "apps/shop/package.json",
            r#"{"scripts": {"build": "vite build"}}"#,
        );
        let report = inspect(&workspace);
        let warned: Vec<_> = report
            .checks
            .iter()
            .filter(|c| c.level == Level::Warn)
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(warned, ["frappe: frontend"]);
    }

    #[test]
    fn no_build_is_a_failure_and_nothing_is_written() {
        let bench = TempBench::new();
        bench.write("sites/apps.txt", "frappe\n");
        let workspace = Workspace::discover(&bench.root).unwrap();
        let report = inspect(&workspace);
        assert_eq!(failures(&report.checks), ["bundles"]);
        assert!(!bench.path("sites/assets").join(MANIFEST).exists());
    }

    #[test]
    fn check_reports_missing_changed_and_new_files() {
        let (_bench, workspace) = built();
        let assets = workspace.root().join("sites").join("assets");
        assert_eq!(
            compare(&workspace, &inspect(&workspace).manifest).level,
            Level::Fail
        );
        write(&workspace, &inspect(&workspace).manifest).unwrap();
        assert_eq!(
            compare(&workspace, &inspect(&workspace).manifest).level,
            Level::Ok
        );

        fs::write(
            assets.join("shop/dist/js/shop.bundle.BBBB2222.js"),
            "edited",
        )
        .unwrap();
        fs::write(assets.join("shop/dist/js/extra.js"), "new").unwrap();
        fs::remove_file(assets.join("shop/frontend/assets/index-DDDD4444.css")).unwrap();
        let result = compare(&workspace, &inspect(&workspace).manifest);
        assert_eq!(result.level, Level::Fail);
        for word in ["1 missing", "1 changed", "1 new"] {
            assert!(result.detail.contains(word), "{}", result.detail);
        }
    }

    #[test]
    fn only_paths_under_assets_are_followed() {
        let assets = Path::new("/b/sites/assets");
        assert_eq!(
            local(assets, "/assets/a/x.js?v=1"),
            Some(assets.join("a/x.js"))
        );
        assert_eq!(local(assets, "/assets/../../etc/passwd"), None);
        assert_eq!(local(assets, "https://example.com/assets/x.js"), None);
    }
}
