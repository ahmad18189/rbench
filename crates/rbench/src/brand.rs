//! How rbench looks in a terminal: the banner, the accent colour and the
//! settings that change them.
//!
//! Nothing here applies when output is not a terminal, so piped output,
//! scripts and the comparisons with stock Bench see plain text.
//!
//! Settings, lowest to highest priority: the defaults, the `[ui]` table of
//! `~/.config/rbench/config.toml` (or `$XDG_CONFIG_HOME/rbench/config.toml`,
//! or the file named by `RBENCH_CONFIG`), then the environment: `NO_COLOR`,
//! `RBENCH_COLOR=auto|always|never`, `RBENCH_BANNER=0|1`.

use std::io::IsTerminal;
use std::path::PathBuf;

/// Rust's own orange, used where Bench's output would use Frappe blue.
pub const RUST_ORANGE: (u8, u8, u8) = (0xCE, 0x42, 0x2B);
const DEFAULT_TAGLINE: &str = "Rust Bench for Frappe";

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub color: bool,
    pub banner: bool,
    pub accent: (u8, u8, u8),
    pub tagline: String,
    /// Where the settings file is looked for, and whether it was read.
    pub config_path: Option<PathBuf>,
    pub config_found: bool,
}

#[derive(Debug, Default, PartialEq)]
struct Settings {
    color: Option<String>,
    banner: Option<bool>,
    accent: Option<(u8, u8, u8)>,
    tagline: Option<String>,
}

pub fn parse_hex(text: &str) -> Option<(u8, u8, u8)> {
    let hex = text.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let part = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).ok();
    Some((part(0..2)?, part(2..4)?, part(4..6)?))
}

/// The `[ui]` table of a settings file. Unknown keys and wrong types are
/// reported, never silently ignored.
fn parse_settings(text: &str) -> Result<Settings, String> {
    let table: toml::Table = text.parse().map_err(|e| format!("{e}"))?;
    let mut settings = Settings::default();
    let Some(ui) = table.get("ui") else {
        return Ok(settings);
    };
    let ui = ui.as_table().ok_or("[ui] must be a table")?;
    for (key, value) in ui {
        match key.as_str() {
            "color" => {
                let mode = value.as_str().ok_or("ui.color must be a string")?;
                if !["auto", "always", "never"].contains(&mode) {
                    return Err(format!(
                        "ui.color must be auto, always or never, not {mode}"
                    ));
                }
                settings.color = Some(mode.to_owned());
            }
            "banner" => {
                settings.banner = Some(value.as_bool().ok_or("ui.banner must be true or false")?)
            }
            "accent" => {
                let text = value
                    .as_str()
                    .ok_or("ui.accent must be a string like \"#CE422B\"")?;
                settings.accent = Some(
                    parse_hex(text)
                        .ok_or_else(|| format!("ui.accent must look like #CE422B, not {text}"))?,
                );
            }
            "tagline" => {
                settings.tagline = Some(
                    value
                        .as_str()
                        .ok_or("ui.tagline must be a string")?
                        .to_owned(),
                )
            }
            other => return Err(format!("unknown setting ui.{other}")),
        }
    }
    Ok(settings)
}

fn config_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("RBENCH_CONFIG").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(path));
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("rbench").join("config.toml"))
}

fn resolve(settings: Settings, env: impl Fn(&str) -> Option<String>, is_terminal: bool) -> Theme {
    let mode = env("RBENCH_COLOR")
        .filter(|mode| ["auto", "always", "never"].contains(&mode.as_str()))
        .or(settings.color)
        .unwrap_or_else(|| "auto".to_owned());
    let color = match mode.as_str() {
        "always" => true,
        "never" => false,
        // https://no-color.org: any non-empty value turns colour off.
        _ => is_terminal && env("NO_COLOR").is_none_or(|value| value.is_empty()),
    };
    let banner = match env("RBENCH_BANNER").as_deref() {
        Some("1") => true,
        Some("0") => false,
        _ => settings.banner.unwrap_or(true) && is_terminal,
    };
    Theme {
        color,
        banner,
        accent: settings.accent.unwrap_or(RUST_ORANGE),
        tagline: settings
            .tagline
            .unwrap_or_else(|| DEFAULT_TAGLINE.to_owned()),
        config_path: None,
        config_found: false,
    }
}

impl Theme {
    /// The theme for standard output. A settings file that cannot be read is
    /// reported once on stderr and the defaults are used.
    pub fn for_stdout() -> Theme {
        let path = config_path();
        let text = path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok());
        let settings = match text.as_deref().map(parse_settings) {
            Some(Ok(settings)) => settings,
            Some(Err(message)) => {
                let shown = path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                eprintln!("rbench: ignoring {shown}: {message}");
                Settings::default()
            }
            None => Settings::default(),
        };
        let mut theme = resolve(
            settings,
            |name| std::env::var(name).ok(),
            std::io::stdout().is_terminal(),
        );
        theme.config_found = text.is_some();
        theme.config_path = path;
        theme
    }

    fn accent(&self, text: &str) -> String {
        if !self.color {
            return text.to_owned();
        }
        let (r, g, b) = self.accent;
        format!("\x1b[1;38;2;{r};{g};{b}m{text}\x1b[0m")
    }

    fn dim(&self, text: &str) -> String {
        if self.color {
            format!("\x1b[2m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }

    /// The mark (a bench: backrest, seat, legs) with the name beside it.
    pub fn banner(&self, version: &str, target: &str) -> String {
        if !self.banner {
            return String::new();
        }
        let name = format!("{} {version}", self.accent("rbench"));
        format!(
            "\n  {}   {name}\n  {}   {}\n  {}   {}\n\n",
            self.accent("▄▄▄▄▄▄▄▄▄"),
            self.accent("▀█▀▀▀▀▀█▀"),
            self.tagline,
            self.accent(" █     █ "),
            self.dim(&format!("works like bench {target}")),
        )
    }

    /// Help text with its section headings in the accent colour.
    pub fn help(&self, text: &str) -> String {
        if !self.color {
            return text.to_owned();
        }
        let mut out = String::with_capacity(text.len() + 64);
        for line in text.split_inclusive('\n') {
            let body = line.trim_end_matches('\n');
            let heading = !body.starts_with(' ') && body.ends_with(':') && !body.contains("  ");
            if let Some(rest) = body.strip_prefix("Usage:") {
                out += &self.accent("Usage:");
                out += rest;
            } else if heading {
                out += &self.accent(body);
            } else {
                out += body;
            }
            if line.ends_with('\n') {
                out.push('\n');
            }
        }
        out
    }

    /// `rbench self theme`: the settings in effect and how to change them.
    pub fn describe(&self) -> String {
        let (r, g, b) = self.accent;
        let file = match (&self.config_path, self.config_found) {
            (Some(path), true) => format!("{} (read)", path.display()),
            (Some(path), false) => format!("{} (not there; defaults in use)", path.display()),
            (None, _) => "none (no home folder)".to_owned(),
        };
        format!(
            "Settings file: {file}\n\n\
             \x20 color    {}\n\
             \x20 banner   {}\n\
             \x20 accent   {}\n\
             \x20 tagline  {}\n\n\
             To change them, put this in the settings file:\n\n\
             \x20 [ui]\n\
             \x20 color = \"auto\"        # auto, always or never\n\
             \x20 banner = true\n\
             \x20 accent = \"#CE422B\"    # any colour as #RRGGBB\n\
             \x20 tagline = \"{DEFAULT_TAGLINE}\"\n\n\
             The environment wins over the file: NO_COLOR=1, RBENCH_COLOR=auto|always|never,\n\
             RBENCH_BANNER=0|1. Colour and banner only ever appear on a terminal, never in\n\
             piped output.\n",
            if self.color { "on" } else { "off" },
            if self.banner { "on" } else { "off" },
            self.accent(&format!("#{r:02X}{g:02X}{b:02X}")),
            self.tagline,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        }
    }

    #[test]
    fn piped_output_is_plain_and_has_no_banner() {
        let theme = resolve(Settings::default(), env(&[]), false);
        assert!(!theme.color && !theme.banner);
        assert_eq!(theme.banner("0.1.0", "5.31.1"), "");
        assert_eq!(
            theme.help("Usage: rbench\n\nOptions:\n  --help\n"),
            "Usage: rbench\n\nOptions:\n  --help\n"
        );
    }

    #[test]
    fn terminal_gets_rust_orange_unless_told_otherwise() {
        let theme = resolve(Settings::default(), env(&[]), true);
        assert!(theme.color && theme.banner);
        assert!(theme.banner("0.1.0", "5.31.1").contains("38;2;206;66;43m"));
        assert!(!resolve(Settings::default(), env(&[("NO_COLOR", "1")]), true).color);
        assert!(!resolve(Settings::default(), env(&[("RBENCH_COLOR", "never")]), true).color);
        assert!(
            resolve(
                Settings::default(),
                env(&[("RBENCH_COLOR", "always"), ("NO_COLOR", "1")]),
                false
            )
            .color
        );
        assert!(!resolve(Settings::default(), env(&[("RBENCH_BANNER", "0")]), true).banner);
    }

    #[test]
    fn settings_file_changes_accent_and_tagline_and_env_wins() {
        let settings = parse_settings("[ui]\ncolor = \"never\"\nbanner = false\naccent = \"#0089FF\"\ntagline = \"Acme ERP\"\n").unwrap();
        let theme = resolve(
            settings,
            env(&[("RBENCH_COLOR", "always"), ("RBENCH_BANNER", "1")]),
            false,
        );
        assert!(theme.color && theme.banner);
        assert_eq!(theme.accent, (0x00, 0x89, 0xFF));
        assert!(theme.banner("0.1.0", "5.31.1").contains("Acme ERP"));
    }

    #[test]
    fn bad_settings_are_reported() {
        assert!(parse_settings("[ui]\naccent = \"orange\"\n")
            .unwrap_err()
            .contains("#CE422B"));
        assert!(parse_settings("[ui]\ncolour = \"auto\"\n")
            .unwrap_err()
            .contains("unknown setting ui.colour"));
        assert!(parse_settings("[ui]\ncolor = \"sometimes\"\n").is_err());
        assert_eq!(parse_settings("").unwrap(), Settings::default());
    }

    #[test]
    fn only_headings_are_coloured_in_help() {
        let theme = resolve(
            Settings::default(),
            env(&[("RBENCH_COLOR", "always")]),
            false,
        );
        let text = theme.help("Usage: rbench x\n\n  Text ending in colon:\nOptions:\n  --a  b\n");
        assert!(text.starts_with("\x1b[1;38;2;206;66;43mUsage:\x1b[0m rbench x\n"));
        assert!(text.contains("\n  Text ending in colon:\n"));
        assert!(text.contains("\x1b[1;38;2;206;66;43mOptions:\x1b[0m\n"));
    }
}
