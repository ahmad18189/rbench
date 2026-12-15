//! Site selection (CLI-04), mirroring `get_sites` in the reference helper.

use crate::{Error, Workspace};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteSource {
    /// `--site <name>`
    Flag,
    /// `--site all`
    AllFlag,
    /// `FRAPPE_SITE`
    Environment,
    /// `default_site` in `common_site_config.json`
    DefaultSite,
    /// Nothing selected. The context stays empty; no site is ever guessed.
    None,
}

impl SiteSource {
    pub fn as_str(self) -> &'static str {
        match self {
            SiteSource::Flag => "flag",
            SiteSource::AllFlag => "flag_all",
            SiteSource::Environment => "environment",
            SiteSource::DefaultSite => "default_site",
            SiteSource::None => "none",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteSelection {
    pub sites: Vec<String>,
    pub source: SiteSource,
    /// Set when only the unsupported `currentsite.txt` names a site.
    pub warning: Option<String>,
}

/// Precedence: explicit `--site` (including `all`), then `FRAPPE_SITE`, then
/// `default_site`. Empty strings count as unset. Names are not validated here,
/// matching the reference; the command that runs decides what an unknown site means.
pub fn select_sites(
    workspace: &Workspace,
    flag: Option<&str>,
    env_site: Option<&str>,
) -> Result<SiteSelection, Error> {
    let chosen = |sites: Vec<String>, source| SiteSelection {
        sites,
        source,
        warning: None,
    };
    let flag = flag.filter(|s| !s.is_empty());
    let env_site = env_site.filter(|s| !s.is_empty());

    if flag == Some("all") {
        return Ok(chosen(workspace.sites()?, SiteSource::AllFlag));
    }
    if let Some(site) = flag {
        return Ok(chosen(vec![site.to_owned()], SiteSource::Flag));
    }
    if let Some(site) = env_site {
        return Ok(chosen(vec![site.to_owned()], SiteSource::Environment));
    }
    if let Some(site) = workspace.default_site()? {
        return Ok(chosen(vec![site], SiteSource::DefaultSite));
    }
    let warning = workspace.legacy_currentsite().map(|site| {
        format!(
            "WARNING: currentsite.txt is not supported anymore for setting default site. \
             Use following command to set it as default site.\n$ bench use {site}"
        )
    });
    Ok(SiteSelection {
        sites: Vec::new(),
        source: SiteSource::None,
        warning,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempBench;

    fn bench_with_two_sites() -> (TempBench, Workspace) {
        let bench = TempBench::new();
        bench.add_site("a.localhost").add_site("b.localhost");
        let ws = Workspace::discover(&bench.root).unwrap();
        (bench, ws)
    }

    #[test]
    fn flag_beats_environment_beats_default() {
        let (bench, ws) = bench_with_two_sites();
        bench.write(
            "sites/common_site_config.json",
            r#"{"default_site": "a.localhost"}"#,
        );

        let s = select_sites(&ws, Some("flag.localhost"), Some("env.localhost")).unwrap();
        assert_eq!(
            (s.sites, s.source),
            (vec!["flag.localhost".to_owned()], SiteSource::Flag)
        );

        let s = select_sites(&ws, None, Some("env.localhost")).unwrap();
        assert_eq!(
            (s.sites, s.source),
            (vec!["env.localhost".to_owned()], SiteSource::Environment)
        );

        let s = select_sites(&ws, Some(""), Some("")).unwrap();
        assert_eq!(
            (s.sites, s.source),
            (vec!["a.localhost".to_owned()], SiteSource::DefaultSite)
        );
    }

    #[test]
    fn all_expands_to_every_site() {
        let (_bench, ws) = bench_with_two_sites();
        let s = select_sites(&ws, Some("all"), Some("env.localhost")).unwrap();
        assert_eq!(s.sites, ["a.localhost", "b.localhost"]);
        assert_eq!(s.source, SiteSource::AllFlag);
    }

    #[test]
    fn no_selection_never_guesses_the_first_site() {
        let (_bench, ws) = bench_with_two_sites();
        let s = select_sites(&ws, None, None).unwrap();
        assert!(s.sites.is_empty());
        assert_eq!(s.source, SiteSource::None);
        assert_eq!(s.warning, None);
    }

    #[test]
    fn legacy_currentsite_only_warns() {
        let (bench, ws) = bench_with_two_sites();
        bench.write("sites/currentsite.txt", "a.localhost\n");
        let s = select_sites(&ws, None, None).unwrap();
        assert!(s.sites.is_empty());
        assert!(s.warning.unwrap().contains("bench use a.localhost"));
    }
}
