// Settings persistence (BL-07, LB-04, DOC-09, Fase 3 #5).

use crate::app::{App, StartupGroup};
use crate::model::{CronJob, Pal, Site, SvcState};
use crate::theme;
use crate::ui::widgets::TITLE_INKS;
use eframe::egui;
use std::path::PathBuf;

pub fn default_startup_groups() -> Vec<StartupGroup> {
    vec![
        StartupGroup {
            name: "Web stack".to_string(),
            ids: vec![
                "nginx".to_string(),
                "php".to_string(),
                "mysql".to_string(),
                "rust".to_string(),
            ],
        },
        StartupGroup {
            name: "Data & cache".to_string(),
            ids: vec![
                "postgresql".to_string(),
                "redis".to_string(),
                "mailpit".to_string(),
            ],
        },
        StartupGroup {
            name: "Local AI".to_string(),
            ids: vec!["ollama".to_string(), "llamacpp".to_string()],
        },
    ]
}

pub fn top_up_web_stack(groups: &mut [StartupGroup]) {
    for g in groups.iter_mut() {
        let three = ["nginx", "php", "mysql"]
            .iter()
            .all(|want| g.ids.iter().any(|x| x == want));
        if g.name.eq_ignore_ascii_case("web stack") && three && !g.ids.iter().any(|x| x == "rust") {
            g.ids.push("rust".to_string());
        }
    }
}

pub fn default_models_dir(target: usize) -> String {
    if target != 0 {
        crate::model::default_models_dir_path("llamacpp")
            .display()
            .to_string()
    } else {
        crate::model::default_models_dir_path("ollama")
            .display()
            .to_string()
    }
}

pub fn settings_path() -> Option<PathBuf> {
    let base = std::env::var("APPDATA")
        .ok()
        .or_else(|| std::env::var("HOME").ok())?;
    Some(PathBuf::from(base).join("RustEnv").join("settings.ini"))
}

fn sanitize(s: &str) -> String {
    s.replace(['|', '\r', '\n'], " ").trim().to_string()
}

impl App {
    pub fn serialize_settings(&self) -> String {
        let mut body = format!(
            "lang={}\nlight={}\ntitle_color={}\nmodels_ollama={}\nmodels_llamacpp={}\nsetup_root={}\nbins_dir={}\nproxy_host={}\nproxy_port={}\nautostart={}\nflyenv_prompted={}\nchat_provider={}\nchat_model={}\n",
            self.setup_lang,
            self.light,
            self.title_color,
            sanitize(&self.models_ollama),
            sanitize(&self.models_llamacpp),
            sanitize(&self.setup_root),
            sanitize(&self.setup_bins_dir),
            sanitize(&self.setup_proxy_host),
            sanitize(&self.setup_proxy_port),
            self.setup_autostart,
            self.flyenv_prompted,
            sanitize(&self.chat_provider),
            sanitize(&self.chat_model),
        );
        let running: Vec<&str> = self
            .services
            .iter()
            .filter(|s| s.state == SvcState::Running)
            .map(|s| s.id.as_str())
            .collect();
        body.push_str(&format!("last_running={}\n", running.join(",")));

        for g in &self.home_groups {
            body.push_str(&format!("group={}|{}\n", sanitize(&g.name), g.ids.join(",")));
        }
        for s in &self.sites {
            body.push_str(&format!(
                "site={}|{}|{}|{}|{}|{}|{}|{}\n",
                sanitize(&s.domain),
                sanitize(&s.root),
                s.port,
                sanitize(&s.server),
                s.ssl,
                s.enabled,
                sanitize(&s.remark),
                sanitize(&s.proxy_pass),
            ));
        }
        for c in &self.cron {
            body.push_str(&format!(
                "cron={}|{}|{}|{}\n",
                sanitize(&c.name),
                sanitize(&c.expr),
                sanitize(&c.command),
                c.enabled,
            ));
        }
        for svc in &self.services {
            let inst: Vec<String> = svc
                .versions
                .iter()
                .enumerate()
                .filter(|(_, v)| v.installed)
                .map(|(idx, _)| idx.to_string())
                .collect();
            if svc.current != 0 || !inst.is_empty() {
                body.push_str(&format!(
                    "svc_ver={}|{}|{}\n",
                    svc.id,
                    svc.current,
                    inst.join(",")
                ));
            }
        }
        for (svc_id, path) in crate::bins::all_custom_paths() {
            body.push_str(&format!(
                "svc_bin={}|{}\n",
                sanitize(&svc_id),
                sanitize(&path.display().to_string())
            ));
        }
        body
    }

    pub fn save_settings(&self) {
        if let Some(p) = settings_path() {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(p, self.serialize_settings());
        }
        crate::infra::tray::sync_windows_autostart(self.setup_autostart);
    }

    pub fn apply_settings_text(&mut self, text: &str) {
        let mut loaded_groups: Vec<StartupGroup> = Vec::new();
        let mut loaded_sites: Vec<Site> = Vec::new();
        let mut loaded_cron: Vec<CronJob> = Vec::new();
        let mut saw_sites = false;
        let mut migrated_legacy = false;

        for line in text.lines() {
            let mut it = line.splitn(2, '=');
            let key = it.next().unwrap_or("").trim();
            let val = it.next().unwrap_or("").trim();
            match key {
                "lang" => self.setup_lang = val.parse().unwrap_or(0).min(1),
                "light" => self.light = val == "true",
                "theme" => self.light = val.eq_ignore_ascii_case("light"),
                "title_color" => {
                    self.title_color = val.parse().unwrap_or(0).min(TITLE_INKS.len() - 1);
                }
                "models_ollama" => {
                    let low = val.to_ascii_lowercase();
                    let stale = low.ends_with("\\data\\ollama\\models")
                        || low.ends_with("/data/ollama/models")
                        || low.ends_with("\\.ollama\\models")
                        || low.ends_with("/.ollama/models");
                    if stale {
                        migrated_legacy = true;
                    } else if !val.is_empty() {
                        self.models_ollama = val.to_string();
                    }
                }
                "models_llamacpp" | "models_llmcp" => {
                    let low = val.to_ascii_lowercase();
                    let stale = low.contains("llm.cp")
                        || low.ends_with("\\data\\llamacpp\\models")
                        || low.ends_with("/data/llamacpp/models")
                        || low.ends_with("\\binary\\llamacpp\\models")
                        || low.ends_with("/binary/llamacpp/models");
                    if stale {
                        migrated_legacy = true;
                    } else if !val.is_empty() {
                        self.models_llamacpp = val.to_string();
                    }
                }
                "setup_root" => {
                    if !val.is_empty() {
                        self.setup_root = val.to_string();
                    }
                }
                "bins_dir" => {
                    let low = val.to_ascii_lowercase();
                    let stale_target = low.contains("\\target\\release\\data")
                        || low.contains("\\target\\debug\\data")
                        || low.contains("/target/release/data")
                        || low.contains("/target/debug/data")
                        || low.ends_with("\\data")
                        || low.ends_with("/data");
                    if !val.is_empty() && !stale_target {
                        self.setup_bins_dir = val.to_string();
                    }
                }
                "proxy_host" => self.setup_proxy_host = val.to_string(),
                "proxy_port" => {
                    if !val.is_empty() {
                        self.setup_proxy_port = val.to_string();
                    }
                }
                "autostart" => self.setup_autostart = val == "true",
                "flyenv_prompted" => self.flyenv_prompted = val == "true",
                "chat_provider" => {
                    if !val.is_empty() {
                        self.chat_provider = val.to_string();
                    }
                }
                "chat_model" => {
                    if !val.is_empty() {
                        self.chat_model = val.to_string();
                    }
                }
                "last_running" => {
                    self.last_running_saved = val
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
                "group" => {
                    if let Some((name, ids)) = val.split_once('|') {
                        let ids: Vec<String> = ids
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        if !name.trim().is_empty() && !ids.is_empty() {
                            loaded_groups.push(StartupGroup {
                                name: name.trim().to_string(),
                                ids,
                            });
                        }
                    }
                }
                "site" => {
                    saw_sites = true;
                    let parts: Vec<&str> = val.split('|').collect();
                    if parts.len() >= 6 {
                        if let Ok(port) = parts[2].parse::<u16>() {
                            loaded_sites.push(Site {
                                domain: parts[0].to_string(),
                                root: parts[1].to_string(),
                                port,
                                server: parts[3].to_string(),
                                ssl: parts[4] == "true",
                                enabled: parts[5] == "true",
                                remark: parts.get(6).copied().unwrap_or("").to_string(),
                                proxy_pass: parts.get(7).copied().unwrap_or("").to_string(),
                            });
                        }
                    }
                }
                "cron" => {
                    let parts: Vec<&str> = val.split('|').collect();
                    if parts.len() >= 4 {
                        loaded_cron.push(CronJob {
                            name: parts[0].to_string(),
                            expr: parts[1].to_string(),
                            command: parts[2].to_string(),
                            enabled: parts[3] == "true",
                            last_run_min: 0,
                            last_error: None,
                        });
                    }
                }
                "svc_ver" => {
                    let parts: Vec<&str> = val.split('|').collect();
                    if parts.len() >= 3 {
                        if let Some(svc) = self.services.iter_mut().find(|s| s.id == parts[0]) {
                            if let Ok(cur) = parts[1].parse::<usize>() {
                                if cur < svc.versions.len() {
                                    svc.current = cur;
                                }
                            }
                            for idx_str in parts[2].split(',') {
                                if let Ok(vi) = idx_str.trim().parse::<usize>() {
                                    if let Some(v) = svc.versions.get_mut(vi) {
                                        v.installed = true;
                                    }
                                }
                            }
                        }
                    }
                }
                "svc_bin" => {
                    if let Some((id, path)) = val.split_once('|') {
                        if !id.is_empty() && !path.is_empty() {
                            let low = path.to_ascii_lowercase().replace('/', "\\");
                            let legacy_data_bin = low.contains("\\rustenv\\data\\")
                                || low.contains("\\target\\release\\data\\")
                                || low.contains("\\target\\debug\\data\\");
                            if legacy_data_bin {
                                migrated_legacy = true;
                            } else {
                                crate::bins::set_custom_path(id, Some(PathBuf::from(path)));
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        if !loaded_groups.is_empty() {
            self.home_groups = loaded_groups;
        }
        top_up_web_stack(&mut self.home_groups);
        if saw_sites {
            self.sites = loaded_sites;
        }
        if migrated_legacy {
            self.save_settings();
        }
        if !loaded_cron.is_empty() {
            self.cron = loaded_cron;
        }

        // Propagate active AI models directories globally and keep ollama.conf / llamacpp.conf in sync.
        crate::model::set_models_dir_override("ollama", &self.models_ollama);
        crate::model::set_models_dir_override("llamacpp", &self.models_llamacpp);
        for svc in &mut self.services {
            if svc.id == "ollama" {
                svc.config = crate::model::update_ai_conf_models_dir(
                    "ollama",
                    &svc.config,
                    &self.models_ollama,
                );
            } else if svc.id == "llamacpp" {
                svc.config = crate::model::update_ai_conf_models_dir(
                    "llamacpp",
                    &svc.config,
                    &self.models_llamacpp,
                );
            }
        }
    }

    pub fn load_settings(&mut self, ctx: &egui::Context) {
        let Some(p) = settings_path() else { return };
        let Ok(text) = std::fs::read_to_string(p) else {
            return;
        };
        self.apply_settings_text(&text);
        if self.light {
            self.pal = Pal::light();
            theme::apply(ctx, &self.pal, true);
        }
    }
}
