// CLI argument parser (Fase 2 + DL-06).

use crate::app::Page;
use std::path::PathBuf;

#[derive(Default, Debug)]
pub struct CliArgs {
    pub shot: Option<PathBuf>,
    pub export: Option<PathBuf>,
    pub start: Option<Page>,
    pub start_tab: Option<usize>,
    pub start_lang: Option<usize>,
    pub start_db: Option<usize>,
    pub start_atab: Option<usize>,
    pub start_run: Option<String>,
    pub start_active: Option<Vec<String>>,
    pub start_newgroup: bool,
    pub start_in_tray: bool,
    pub start_svc: Option<String>,
    pub start_gui: Option<String>,
    pub unknown: Vec<String>,
}

impl CliArgs {
    pub fn parse<I, S>(iter: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let args: Vec<String> = iter.into_iter().map(|s| s.as_ref().to_string()).collect();
        let mut out = CliArgs::default();
        let mut i = 0;
        while i < args.len() {
            let a = args[i].as_str();
            if a == "--screenshot" && i + 1 < args.len() {
                out.shot = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            } else if let Some(rest) = a.strip_prefix("--screenshot=") {
                out.shot = Some(PathBuf::from(rest));
                i += 1;
            } else if a == "--page" && i + 1 < args.len() {
                let val = args[i + 1].to_lowercase();
                out.start = match val.as_str() {
                    "home" | "beranda" => Some(Page::Home),
                    "console" => Some(Page::Console),
                    "tools" => Some(Page::Tools),
                    "chat" | "aichat" => Some(Page::AiChat),
                    "sites" => Some(Page::Sites),
                    "ports" => Some(Page::Ports),
                    "cron" => Some(Page::Cron),
                    "setup" | "settings" => Some(Page::Setup),
                    "applog" => Some(Page::AppLog),
                    "rustadmin" | "admin" | "db" => Some(Page::RustAdmin),
                    other => {
                        out.unknown.push(format!("--page {}", other));
                        None
                    }
                };
                i += 2;
            } else if a == "--db" && i + 1 < args.len() {
                out.start_db = match args[i + 1].to_lowercase().as_str() {
                    "mysql" => Some(0),
                    "mariadb" | "maria" => Some(1),
                    "postgres" | "postgresql" | "pg" => Some(2),
                    other => {
                        out.unknown.push(format!("--db {}", other));
                        None
                    }
                };
                i += 2;
            } else if a == "--atab" && i + 1 < args.len() {
                out.start_atab = match args[i + 1].to_lowercase().as_str() {
                    "schema" => Some(0),
                    "query" => Some(1),
                    "snapshot" | "snapshots" => Some(2),
                    other => {
                        out.unknown.push(format!("--atab {}", other));
                        None
                    }
                };
                i += 2;
            } else if a == "--run" && i + 1 < args.len() {
                out.start_run = Some(args[i + 1].clone());
                i += 2;
            } else if a == "--newgroup" {
                out.start_newgroup = true;
                i += 1;
            } else if a == "--tray" {
                out.start_in_tray = true;
                i += 1;
            } else if a == "--gui" && i + 1 < args.len() {
                out.start_gui = Some(args[i + 1].trim().to_lowercase());
                i += 2;
            } else if a == "--svc" && i + 1 < args.len() {
                out.start_svc = Some(args[i + 1].trim().to_lowercase());
                i += 2;
            } else if a == "--activate" && i + 1 < args.len() {
                out.start_active = Some(
                    args[i + 1]
                        .split(',')
                        .map(|s| s.trim().to_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect(),
                );
                i += 2;
            } else if a == "--tab" && i + 1 < args.len() {
                out.start_tab = match args[i + 1].to_lowercase().as_str() {
                    "setting" | "setelan" | "general" => Some(0),
                    "module" | "modul" => Some(1),
                    "models" | "model" => Some(2),
                    "about" | "tentang" => Some(3),
                    "license" | "licence" | "lisensi" => Some(4),
                    "donate" | "donasi" => Some(5),
                    other => {
                        out.unknown.push(format!("--tab {}", other));
                        None
                    }
                };
                i += 2;
            } else if a == "--lang" && i + 1 < args.len() {
                out.start_lang = Some(usize::from(args[i + 1].to_lowercase().starts_with("id")));
                i += 2;
            } else if a == "--export-assets" && i + 1 < args.len() {
                out.export = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            } else if let Some(rest) = a.strip_prefix("--export-assets=") {
                out.export = Some(PathBuf::from(rest));
                i += 1;
            } else {
                out.unknown.push(args[i].clone());
                i += 1;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_both_settings_and_setup_and_reports_unknown_flags() {
        let a = CliArgs::parse(["--page", "settings", "--bogus"]);
        assert_eq!(a.start, Some(Page::Setup));
        assert_eq!(a.unknown, vec!["--bogus"]);

        let b = CliArgs::parse(["--page", "setup", "--svc", "n8n"]);
        assert_eq!(b.start, Some(Page::Setup));
        assert_eq!(b.start_svc.as_deref(), Some("n8n"));
        assert!(b.unknown.is_empty());
    }
}
