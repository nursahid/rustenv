#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

mod admin;
mod app;
mod bins;
mod brand;
mod chat;
mod cli;
mod icons;
mod infra;
mod localserve;
mod model;
mod theme;
mod ui;
mod workbench;

use app::{App, Page};
use cli::CliArgs;
use eframe::egui;
use model::SvcState;

/// The window icon, loaded from embedded PNG bytes so it works on any machine
/// without depending on CARGO_MANIFEST_DIR (DL-01).
fn window_icon() -> Option<egui::IconData> {
    let picture = image::load_from_memory(localserve::EMBED_ICON_PNG)
        .ok()?
        .to_rgba8();
    let (width, height) = picture.dimensions();
    Some(egui::IconData {
        rgba: picture.into_raw(),
        width,
        height,
    })
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(mut path) = app::settings_path() {
            path.set_file_name("crash.log");
            let msg = format!("{}\n", info);
            let _ = std::fs::write(&path, msg);
        }
        default_hook(info);
    }));
}

fn main() -> eframe::Result<()> {
    install_panic_hook();
    let parsed = CliArgs::parse(std::env::args().skip(1));
    for bad in &parsed.unknown {
        eprintln!("rustenv: ignoring unrecognized argument '{}'", bad);
    }

    if let Some(dir) = parsed.export {
        match brand::write_assets(&dir) {
            Ok(made) => println!(
                "wrote {} file(s) to {}: {}",
                made.len(),
                dir.display(),
                made.join(", ")
            ),
            Err(e) => eprintln!("could not write the icons: {}", e),
        }
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([960.0, 600.0])
        .with_title("RustEnv");
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    if parsed.shot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    } else if parsed.start_in_tray {
        viewport = viewport.with_visible(false);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "RustEnv",
        options,
        Box::new(move |cc| {
            let mut app = App::new(cc, parsed.shot);
            if let Some(p) = parsed.start {
                app.page = p;
            }
            if let Some(t) = parsed.start_tab {
                app.setup_tab = t;
            }
            if let Some(l) = parsed.start_lang {
                app.setup_lang = l;
            }
            if let Some(p) = parsed.start_db {
                app.admin_provider = p;
                app.page = Page::RustAdmin;
            }
            if let Some(t) = parsed.start_atab {
                if app.admin_provider == 1 {
                    app.mariadb_console.tab = t;
                } else {
                    app.mysql_console.tab = t;
                }
            }
            if let Some(cmd) = parsed.start_run {
                let p = app.admin_provider;
                app.admin_run(p, &cmd);
            }
            if let Some(ids) = parsed.start_active {
                for s in app.services.iter_mut() {
                    if ids.iter().any(|x| x == &s.id) {
                        s.state = SvcState::Running;
                    }
                }
            }
            if let Some(id) = parsed.start_svc {
                if let Some(i) = app.services.iter().position(|s| s.id == id) {
                    app.page = Page::Service(i);
                }
            }
            if let Some(id) = parsed.start_gui {
                if let Some(i) = app.services.iter().position(|s| s.id == id) {
                    app.page = Page::Service(i);
                    app.gui_hint = Some(i);
                }
            }
            if parsed.start_newgroup {
                app.open_group_dialog(None);
            }
            if parsed.start_in_tray {
                app.hidden_to_tray = true;
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod stack_tests {
    use crate::app::{default_startup_groups, settings::top_up_web_stack, StartupGroup};
    use crate::model::{self, port_is_open_timeout, Pal};
    use crate::ui::widgets::{title_ink, TITLE_INKS};
    use eframe::egui::Color32;

    #[test]
    fn a_silent_port_is_not_listening_and_a_bound_one_is() {
        use std::net::TcpListener;
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a loopback listener");
        let port = listener.local_addr().expect("a local address").port();
        assert!(port_is_open_timeout(port, 400), "a bound port answers");
        drop(listener);
        assert!(
            !port_is_open_timeout(port, 400),
            "a closed port does not"
        );
        assert!(
            !port_is_open_timeout(0, 400),
            "port 0 is never a service's page"
        );
    }

    #[test]
    fn web_stack_holds_four_real_services() {
        let groups = default_startup_groups();
        let web = groups
            .iter()
            .find(|g| g.name == "Web stack")
            .expect("the panel seeds a Web stack group");
        let want = ["nginx", "php", "mysql", "rust"];
        assert_eq!(web.ids.len(), want.len());
        for id in want {
            assert!(web.ids.iter().any(|x| x == id), "Web stack holds {id}");
        }
        let services = model::default_services();
        for id in &web.ids {
            assert!(
                services.iter().any(|s| &s.id == id),
                "{id} is a service the panel knows"
            );
        }
    }

    #[test]
    fn php_starts_at_84() {
        let php = model::default_services()
            .into_iter()
            .find(|s| s.id == "php")
            .expect("PHP is a service");
        assert_eq!(php.versions[0].label, "8.4.0");
        assert_eq!(php.current, 0);
        assert_eq!(php.versions[php.current].label, "8.4.0");
    }

    #[test]
    fn an_old_web_stack_gains_rust_and_nothing_else_moves() {
        let mut groups = vec![
            StartupGroup {
                name: "Web stack".to_string(),
                ids: vec!["nginx".into(), "php".into(), "mysql".into()],
            },
            StartupGroup {
                name: "My servers".to_string(),
                ids: vec!["nginx".into(), "php".into(), "mysql".into()],
            },
            StartupGroup {
                name: "web stack".to_string(),
                ids: vec!["nginx".into(), "mysql".into(), "redis".into()],
            },
        ];
        top_up_web_stack(&mut groups);
        assert_eq!(groups[0].ids, vec!["nginx", "php", "mysql", "rust"]);
        assert_eq!(groups[1].ids, vec!["nginx", "php", "mysql"]);
        assert_eq!(groups[2].ids, vec!["nginx", "mysql", "redis"]);
        top_up_web_stack(&mut groups);
        assert_eq!(groups[0].ids.iter().filter(|x| *x == "rust").count(), 1);
    }

    #[test]
    fn new_services_sit_in_the_named_groups() {
        let services = model::default_services();
        let find = |id: &str| {
            services
                .iter()
                .find(|s| s.id == id)
                .unwrap_or_else(|| panic!("{id} is a service"))
        };
        for id in ["n8n", "hermes", "openclaw"] {
            assert_eq!(find(id).group, model::Group::Ai, "{id} sits in AI");
            assert!(!find(id).versions.is_empty(), "{id} lists versions");
        }
        for id in ["flutter", "gradle"] {
            assert_eq!(
                find(id).group,
                model::Group::Lang,
                "{id} sits in Language & Runtime"
            );
            assert!(!find(id).versions.is_empty(), "{id} lists versions");
        }
        assert_eq!(find("n8n").port, 5678);
        assert_eq!(find("openclaw").port, 18789);
        assert_eq!(find("gradle").port, 0);
        assert_eq!(find("gradle").port_label(), "no port");
    }

    #[test]
    fn n8n_offers_its_editor_and_gradle_offers_nothing() {
        let services = model::default_services();
        let find = |id: &str| {
            services
                .iter()
                .find(|s| s.id == id)
                .unwrap_or_else(|| panic!("{id} is a service"))
        };
        assert_eq!(
            find("n8n").gui_url().as_deref(),
            Some("http://127.0.0.1:5678/")
        );
        assert_eq!(
            find("openclaw").gui_url().as_deref(),
            Some("http://127.0.0.1:18789/")
        );
        assert_eq!(
            find("llamacpp").gui_url().as_deref(),
            Some("http://127.0.0.1:8080/")
        );
        assert!(find("gradle").gui_url().is_none());
        assert!(find("mysql").gui_url().is_none());
    }

    #[test]
    fn title_inks_are_six_and_visible_on_both_palettes() {
        assert_eq!(TITLE_INKS.len(), 6);
        let lum = |c: Color32| {
            0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32
        };
        for light in [false, true] {
            let pal = if light { Pal::light() } else { Pal::dark() };
            for i in 0..TITLE_INKS.len() {
                let ink = title_ink(&pal, light, i);
                let gap = (lum(pal.panel) - lum(ink)).abs();
                assert!(gap > 60.0, "choice {i} on light={light} has contrast {gap}");
            }
        }
    }
}
