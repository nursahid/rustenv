// rustadmin.test — database management (BL-12 separate MySQL/MariaDB state, BL-13 PG validation).

use crate::admin;
use crate::app::{Act, App, Page};
use crate::model::port_is_open;
use crate::theme;
use crate::ui::widgets::{
    admin_field, admin_grid, empty_state, ghost_button, pill, primary_button, setup_card,
    stat_card, tab_button,
};
use eframe::egui::{self, Align, Color32, Layout, RichText, Rounding, Stroke, Vec2};

impl App {
    pub fn page_rustadmin(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let providers = [
            admin::Dialect::MySql,
            admin::Dialect::MariaDb,
            admin::Dialect::Postgres,
        ];
        let mut provider = self.admin_provider.min(2);
        let mut back = false;
        let mut reload = false;
        let mut start: Option<usize> = None;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("rustadmin.test")
                        .size(theme::TEXT_2XL)
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(
                        "Database management powered by sql-web (assets/sources/sql-web) · MySQL, MariaDB, PostgreSQL & SQLite.",
                    )
                    .size(13.5)
                    .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, &pal, "All sites").clicked() {
                    back = true;
                }
                if ghost_button(ui, &pal, "Reload schema").clicked() {
                    reload = true;
                }
            });
        });
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            for (i, d) in providers.iter().enumerate() {
                if tab_button(ui, &pal, d.label(), provider == i).clicked() {
                    provider = i;
                }
                ui.add_space(4.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let d = providers[provider];
                let port = self.service_port(d.service_id());
                let running = self.svc_running(d.service_id());
                let word = if running {
                    format!("{} running · port {}", d.label(), port)
                } else {
                    format!("{} is stopped", d.label())
                };
                pill(ui, &word, if running { pal.ok } else { pal.muted });
            });
        });
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);

        let d = providers[provider];
        let port = self.service_port(d.service_id());
        let running = self.svc_running(d.service_id());
        let svc = self.svc_index(d.service_id());

        let default_db_url = match provider {
            0 => format!("mysql://root@127.0.0.1:{}/mysql", port),
            1 => format!("mysql://root@127.0.0.1:{}/mysql", port),
            _ => format!("postgres://postgres@127.0.0.1:{}/postgres", port),
        };
        if self.sqlweb_url_draft.is_empty()
            || (self.sqlweb_url_draft.starts_with("mysql://root@127.0.0.1:")
                && provider == 2)
            || (self.sqlweb_url_draft.starts_with("postgres://postgres@127.0.0.1:")
                && provider != 2)
        {
            self.sqlweb_url_draft = default_db_url.clone();
        }

        let sqlweb_has_bin = crate::infra::sqlweb::SqlWebManager::find_exe().is_some();
        let sqlweb_running = self.sqlweb.is_running();
        let sqlweb_building = self.sqlweb.building;
        let sqlweb_active_url = self.sqlweb.active_url.clone();
        let mut want_launch_sqlweb = false;
        let mut want_stop_sqlweb = false;
        let mut want_open_sqlweb = false;
        let mut want_build_sqlweb = false;

        setup_card(ui, &pal, "sql-web Database Manager (assets/sources/sql-web)", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Database URL").size(12.5).color(pal.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut self.sqlweb_url_draft)
                        .hint_text(&default_db_url)
                        .margin(egui::Margin::symmetric(10.0, 6.0))
                        .desired_width(320.0),
                );
                ui.add_space(6.0);
                ui.label(RichText::new("Password").size(12.5).color(pal.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut self.sqlweb.password)
                        .margin(egui::Margin::symmetric(10.0, 6.0))
                        .desired_width(96.0),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if sqlweb_running {
                        if ghost_button(ui, &pal, "Stop").clicked() {
                            want_stop_sqlweb = true;
                        }
                        if primary_button(ui, &pal, "Open sql-web", 112.0).clicked() {
                            want_open_sqlweb = true;
                        }
                    } else if sqlweb_building {
                        ui.spinner();
                        ui.label(RichText::new("Building sql-web…").size(12.5).color(pal.warn));
                    } else if sqlweb_has_bin {
                        if primary_button(ui, &pal, "Launch sql-web", 122.0).clicked() {
                            want_launch_sqlweb = true;
                        }
                    } else if primary_button(ui, &pal, "Build sql-web", 116.0).clicked() {
                        want_build_sqlweb = true;
                    }
                });
            });
            if let Some(ref url) = sqlweb_active_url {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "sql-web running at {}  ·  login password: {}",
                        url, self.sqlweb.password
                    ))
                    .size(12.0)
                    .color(pal.ok),
                );
            } else if let Some(ref err) = self.sqlweb.last_error {
                ui.add_space(4.0);
                ui.label(RichText::new(err).size(12.0).color(pal.danger));
            }
        });
        ui.add_space(8.0);

        if want_build_sqlweb {
            match self.sqlweb.start_build() {
                Ok(()) => self.toast("Building sql-web from assets/sources/sql-web…"),
                Err(e) => self.toast(&e),
            }
        }
        if want_launch_sqlweb {
            let db_url = self.sqlweb_url_draft.trim().to_string();
            match self.sqlweb.launch(&db_url, 8089) {
                Ok(url) => {
                    self.toast(&format!(
                        "sql-web running at {} (password: {})",
                        url, self.sqlweb.password
                    ));
                }
                Err(e) => self.toast(&e),
            }
        }
        if want_open_sqlweb {
            if let Some(ref url) = sqlweb_active_url {
                let _ = crate::infra::os_open::open_in_browser(url);
            }
        }
        if want_stop_sqlweb {
            self.sqlweb.stop();
            self.toast("sql-web stopped");
        }

        egui::ScrollArea::vertical()
            .id_salt("rustadmin_body")
            .show(ui, |ui| {
                if !running {
                    empty_state(
                        ui,
                        &pal,
                        &format!("{} is not running", d.label()),
                        &format!(
                            "rustadmin.test opens the {} console once the service is started.",
                            d.label()
                        ),
                    );
                    ui.add_space(8.0);
                    if let Some(i) = svc {
                        ui.horizontal(|ui| {
                            if primary_button(ui, &pal, &format!("Start {}", d.label()), 150.0)
                                .clicked()
                            {
                                start = Some(i);
                            }
                            ui.label(
                                RichText::new(format!(
                                    "Starts {} on port {} (requires binary in data/{}/bin).",
                                    d.label(),
                                    port,
                                    d.service_id()
                                ))
                                .size(12.5)
                                .color(pal.muted),
                            );
                        });
                    }
                } else if provider == 2 {
                    self.admin_postgres(ui);
                } else {
                    self.admin_console(ui, provider);
                }
            });

        self.admin_provider = provider;
        if back {
            self.page = Page::Sites;
        }
        if reload {
            if provider == 1 {
                self.mariadb_store = admin::Store::new(admin::Dialect::MariaDb);
                self.mariadb_console.result = None;
                self.mariadb_console.push_log("schema reread".to_string());
            } else if provider == 0 {
                self.mysql_store = admin::Store::new(admin::Dialect::MySql);
                self.mysql_console.result = None;
                self.mysql_console.push_log("schema reread".to_string());
            } else {
                self.pg_store = admin::Store::new(admin::Dialect::Postgres);
                self.pg_result = None;
            }
        }
        if let Some(i) = start {
            self.apply(Act::Start(i));
        }
    }

    fn admin_console(&mut self, ui: &mut egui::Ui, provider: usize) {
        let pal = self.pal;
        let (store, console) = if provider == 1 {
            (&self.mariadb_store, &self.mariadb_console)
        } else {
            (&self.mysql_store, &self.mysql_console)
        };
        let d = store.dialect;
        let svc_port = self.service_port(d.service_id());
        let ms = console.ms;

        let mut tab = console.tab.min(2);
        let mut page = console.page;
        let mut cmd = console.cmd.clone();
        let mut hist_at = console.hist_at;
        let hist = console.history.clone();
        let log = console.log.clone();
        let result = console.result.clone();
        let sel = console.sel.unwrap_or(0);

        let mut submit: Option<String> = None;
        let mut pick: Option<usize> = None;
        let mut add = false;
        let mut remove: Option<usize> = None;
        let mut rollback: Option<usize> = None;
        let mut copy_csv: Option<String> = None;

        ui.horizontal(|ui| {
            stat_card(ui, &pal, "Tables", &store.tables().to_string(), pal.text);
            stat_card(ui, &pal, "Views", &store.views().to_string(), pal.text);
            stat_card(ui, &pal, "Rows", &store.total_rows().to_string(), pal.text);
            stat_card(
                ui,
                &pal,
                "Snapshots",
                &store.snapshots.len().to_string(),
                pal.text,
            );
            stat_card(
                ui,
                &pal,
                "Server",
                &format!("{}@127.0.0.1:{}", d.user(), svc_port),
                pal.muted,
            );
        });
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            for (i, l) in ["Schema", "Query", "Snapshot"].iter().enumerate() {
                if tab_button(ui, &pal, l, tab == i).clicked() {
                    tab = i;
                }
                ui.add_space(4.0);
            }
        });
        ui.add_space(8.0);

        egui::Frame::none()
            .fill(pal.card)
            .rounding(Rounding::same(9.0))
            .stroke(Stroke::new(1.0_f32, pal.border))
            .inner_margin(egui::Margin::symmetric(12.0, 9.0))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} console · sample database {}",
                        d.label(),
                        d.database()
                    ))
                    .size(11.4)
                    .strong()
                    .color(pal.muted),
                );
                for line in log.iter().skip(log.len().saturating_sub(4)) {
                    ui.label(RichText::new(line).size(11.8).color(pal.muted));
                }
                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 92.0).max(220.0);
                    let te = ui.add(
                        egui::TextEdit::singleline(&mut cmd)
                            .hint_text("show * · show orders · select * from orders limit 3 · add · rollback 1")
                            .margin(egui::Margin::symmetric(10.0, 6.0))
                            .desired_width(w),
                    );
                    if te.has_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::ArrowUp))
                        && !hist.is_empty()
                    {
                        let at = hist_at.saturating_sub(1).min(hist.len() - 1);
                        hist_at = at;
                        cmd = hist[at].clone();
                    }
                    if te.has_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::ArrowDown))
                        && !hist.is_empty()
                    {
                        hist_at = (hist_at + 1).min(hist.len());
                        cmd = if hist_at < hist.len() {
                            hist[hist_at].clone()
                        } else {
                            String::new()
                        };
                    }
                    if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        submit = Some(cmd.clone());
                    }
                    if ghost_button(ui, &pal, "Run").clicked() {
                        submit = Some(cmd.clone());
                    }
                });
            });
        ui.add_space(10.0);

        match tab {
            0 => {
                let cur = sel.min(store.relations.len().saturating_sub(1));
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(212.0);
                        ui.label(
                            RichText::new(if d == admin::Dialect::MariaDb {
                                "MARIA SCHEMA"
                            } else {
                                "SCHEMA"
                            })
                            .size(11.0)
                            .strong()
                            .color(pal.muted),
                        );
                        ui.add_space(4.0);
                        for (i, r) in store.relations.iter().enumerate() {
                            let label = format!("{}  {}", if r.view { "view" } else { "tbl" }, r.name);
                            let active = i == cur;
                            let resp = ui.add(
                                egui::Button::new(
                                    RichText::new(label)
                                        .size(13.0)
                                        .color(if active { pal.text } else { pal.muted }),
                                )
                                .fill(if active { pal.card2 } else { Color32::TRANSPARENT })
                                .stroke(if active {
                                    Stroke::new(1.0_f32, pal.border)
                                } else {
                                    Stroke::NONE
                                })
                                .rounding(Rounding::same(theme::RADIUS_SM))
                                .min_size(Vec2::new(200.0, 27.0)),
                            );
                            if resp.clicked() {
                                pick = Some(i);
                            }
                        }
                    });
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        if let Some(r) = store.relations.get(cur) {
                            egui::Frame::none()
                                .fill(pal.card)
                                .rounding(Rounding::same(9.0))
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .inner_margin(egui::Margin::symmetric(13.0, 10.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&r.name)
                                            .size(16.0)
                                            .strong()
                                            .color(pal.text),
                                    );
                                    ui.label(
                                        RichText::new(&r.definition).size(12.3).color(pal.muted),
                                    );
                                    ui.add_space(8.0);
                                    for c in &r.columns {
                                        ui.horizontal(|ui| {
                                            let mark = c.key.badge();
                                            if !mark.is_empty() {
                                                pill(
                                                    ui,
                                                    mark,
                                                    if c.key == admin::Key::Primary {
                                                        pal.accent
                                                    } else {
                                                        pal.warn
                                                    },
                                                );
                                            } else {
                                                ui.add_space(26.0);
                                            }
                                            ui.label(
                                                RichText::new(&c.name).size(13.4).color(pal.text),
                                            );
                                            ui.label(
                                                RichText::new(&c.ty)
                                                    .size(12.3)
                                                    .color(pal.muted),
                                            );
                                            if !c.key.note().is_empty() {
                                                ui.label(
                                                    RichText::new(c.key.note())
                                                        .size(11.6)
                                                        .color(pal.muted),
                                                );
                                            }
                                        });
                                        ui.add_space(3.0);
                                    }
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "{} rows · {}",
                                            r.rows.len(),
                                            if r.view { "read only view" } else { "table" }
                                        ))
                                        .size(12.3)
                                        .color(pal.muted),
                                    );
                                });
                        }
                    });
                });
            }
            1 => match &result {
                None => empty_state(
                    ui,
                    &pal,
                    "Nothing run yet",
                    "Type a SELECT in the console above: select * from orders order by total desc limit 5",
                ),
                Some(q) => {
                    let pages = q.page_count(6);
                    let now = page.min(pages - 1);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&q.note).size(12.8).color(pal.muted));
                        if ms > 0.0 {
                            ui.label(
                                RichText::new(format!("· {:.1} ms", ms))
                                    .size(12.0)
                                    .color(pal.muted),
                            );
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ghost_button(ui, &pal, "Copy CSV").clicked() {
                                copy_csv = Some(admin::to_csv(q));
                            }
                            if ghost_button(ui, &pal, "Next").clicked() && now + 1 < pages {
                                page = now + 1;
                            }
                            ui.label(
                                RichText::new(format!("page {} of {}", now + 1, pages))
                                    .size(12.3)
                                    .color(pal.muted),
                            );
                            if ghost_button(ui, &pal, "Prev").clicked() && now > 0 {
                                page = now - 1;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    egui::Frame::none()
                        .fill(pal.card)
                        .rounding(Rounding::same(9.0))
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                        .show(ui, |ui| {
                            admin_grid(ui, &pal, "db_result", &q.columns, q.slice(now, 6));
                        });
                }
            },
            _ => {
                ui.horizontal(|ui| {
                    if primary_button(ui, &pal, "Add snapshot", 130.0).clicked() {
                        add = true;
                    }
                    ui.label(
                        RichText::new(format!(
                            "{} snapshots · sample schema snapshot",
                            store.snapshots.len()
                        ))
                        .size(12.5)
                        .color(pal.muted),
                    );
                });
                ui.add_space(8.0);
                if store.snapshots.is_empty() {
                    empty_state(
                        ui,
                        &pal,
                        "No snapshot yet",
                        "Add a snapshot, then use rollback 1 or remove 1 in the console.",
                    );
                } else {
                    for (i, s) in store.snapshots.iter().enumerate() {
                        egui::Frame::none()
                            .fill(pal.card)
                            .rounding(Rounding::same(8.0))
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{}  {}", i + 1, s.name))
                                            .size(13.6)
                                            .strong()
                                            .color(pal.text),
                                    );
                                    ui.label(
                                        RichText::new(&s.label).size(12.3).color(pal.muted),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ghost_button(ui, &pal, "Remove").clicked() {
                                            remove = Some(i);
                                        }
                                        if ghost_button(ui, &pal, "Rollback").clicked() {
                                            rollback = Some(i);
                                        }
                                    });
                                });
                            });
                        ui.add_space(5.0);
                    }
                }
            }
        }

        let console_mut = if provider == 1 {
            &mut self.mariadb_console
        } else {
            &mut self.mysql_console
        };
        console_mut.tab = tab;
        console_mut.page = page;
        console_mut.cmd = cmd;
        console_mut.hist_at = hist_at;
        if let Some(i) = pick {
            console_mut.sel = Some(i);
            console_mut.tab = 0;
        }
        if let Some(c) = copy_csv {
            ui.ctx().output_mut(|o| o.copied_text = c);
            self.toast = Some(("Copied the rows as CSV".to_string(), self.now));
        }
        if add {
            self.admin_add_snapshot(provider);
        }
        if let Some(i) = rollback {
            self.admin_rollback(provider, i);
        }
        if let Some(i) = remove {
            let (store, console) = if provider == 1 {
                (&mut self.mariadb_store, &mut self.mariadb_console)
            } else {
                (&mut self.mysql_store, &mut self.mysql_console)
            };
            match store.remove_snapshot(i) {
                Some(name) => {
                    console.push_log(format!("removed {}", name));
                    self.toast = Some((format!("Removed {}", name), self.now));
                }
                None => console.push_log("no snapshot there".to_string()),
            }
        }
        if let Some(c) = submit {
            self.admin_run(provider, &c);
        }
    }

    pub fn admin_add_snapshot(&mut self, provider: usize) {
        let (store, console) = if provider == 1 {
            (&mut self.mariadb_store, &mut self.mariadb_console)
        } else {
            (&mut self.mysql_store, &mut self.mysql_console)
        };
        let n = store.add_snapshot();
        let rows = store.snapshots.last().map(|s| s.total).unwrap_or(0);
        console.push_log(format!("snapshot snap-{} taken, {} rows", n, rows));
        console.tab = 2;
        self.toast = Some((format!("Snapshot snap-{} taken", n), self.now));
    }

    pub fn admin_rollback(&mut self, provider: usize, zero_based: usize) {
        let (store, console) = if provider == 1 {
            (&mut self.mariadb_store, &mut self.mariadb_console)
        } else {
            (&mut self.mysql_store, &mut self.mysql_console)
        };
        match store.restore(zero_based) {
            Some((name, rows)) => {
                console.push_log(format!("rolled back to {} · {} rows", name, rows));
                console.tab = 2;
                self.toast = Some((format!("Rolled back to {}", name), self.now));
            }
            None => console.push_log("no snapshot there".to_string()),
        }
    }

    pub fn admin_run(&mut self, provider: usize, cmd: &str) {
        let text = cmd.trim().trim_end_matches(';').trim().to_string();
        if text.is_empty() {
            return;
        }
        let (store, console) = if provider == 1 {
            (&mut self.mariadb_store, &mut self.mariadb_console)
        } else {
            (&mut self.mysql_store, &mut self.mysql_console)
        };
        console.push_history(text.clone());
        console.cmd.clear();
        console.push_log(format!("> {}", text));

        let low = text.to_ascii_lowercase();
        if low == "help" || low == "?" {
            console.push_log(
                "show * · show <table> · select <cols> from <table> [where …] [order by …] [limit n] · add · rollback <n> · remove <n> · clear"
                    .to_string(),
            );
            return;
        }
        if low == "clear" {
            console.log.clear();
            return;
        }
        if low == "show *" || low == "show tables" || low == "show all" {
            let names: Vec<String> = store
                .relations
                .iter()
                .map(|r| format!("{}{}", r.name, if r.view { " (view)" } else { "" }))
                .collect();
            console.push_log(format!(
                "{} tables, {} views: {}",
                store.tables(),
                store.views(),
                names.join(", ")
            ));
            console.tab = 0;
            return;
        }
        if let Some(rest) = low.strip_prefix("show ") {
            let name = rest.trim();
            match store
                .relations
                .iter()
                .position(|r| r.name.eq_ignore_ascii_case(name))
            {
                Some(i) => {
                    let r = &store.relations[i];
                    let cols: Vec<String> = r
                        .columns
                        .iter()
                        .map(|c| {
                            if c.key.badge().is_empty() {
                                format!("{} {}", c.name, c.ty)
                            } else {
                                format!("{} {} [{}]", c.name, c.ty, c.key.badge())
                            }
                        })
                        .collect();
                    console.push_log(format!(
                        "{} {} ({} rows): {}",
                        if r.view { "view" } else { "table" },
                        r.name,
                        r.rows.len(),
                        cols.join(", ")
                    ));
                    console.sel = Some(i);
                    console.tab = 0;
                }
                None => console.push_log(format!("ERROR 1146 (42S02): no table named `{}`", name)),
            }
            return;
        }
        if low == "add" || low == "snapshot" {
            self.admin_add_snapshot(provider);
            return;
        }
        if let Some(rest) = low.strip_prefix("rollback ") {
            let n: usize = rest.trim().parse().unwrap_or(0);
            self.admin_rollback(provider, n.saturating_sub(1));
            return;
        }
        if let Some(rest) = low.strip_prefix("remove ") {
            let n: usize = rest.trim().parse().unwrap_or(0);
            match store.remove_snapshot(n.saturating_sub(1)) {
                Some(name) => {
                    console.push_log(format!("removed {}", name));
                    console.tab = 2;
                }
                None => console.push_log("no snapshot there".to_string()),
            }
            return;
        }
        if low == "next" {
            console.page += 1;
            console.tab = 1;
            return;
        }
        if low == "prev" {
            console.page = console.page.saturating_sub(1);
            console.tab = 1;
            return;
        }
        if low.starts_with("select") {
            let started = std::time::Instant::now();
            match admin::run_select(store, &text) {
                Ok(q) => {
                    let ms = started.elapsed().as_secs_f64() * 1000.0;
                    console.ms = ms;
                    console.push_log(format!("{} rows returned in {:.2} ms", q.rows.len(), ms));
                    if let Some(first) = q.rows.first() {
                        console.push_log(format!("first row: {}", first.join(" | ")));
                    }
                    console.result = Some(q);
                    console.page = 0;
                    console.tab = 1;
                }
                Err(e) => {
                    console.push_log(format!("! {}", e));
                    console.tab = 1;
                }
            }
            return;
        }
        console.push_log(format!(
            "`{}` is not a command here — type help for the list",
            text
        ));
    }

    fn admin_postgres(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut name = self.pg_name.clone();
        let mut host = self.pg_host.clone();
        let mut port = self.pg_port.clone();
        let mut user = self.pg_user.clone();
        let mut pass = self.pg_pass.clone();
        let mut db = self.pg_db.clone();
        let mut sql = self.pg_sql.clone();
        let connected = self.pg_connected;
        let mut want_connect = false;
        let mut want_disconnect = false;
        let mut run = false;
        let mut database = self.pg_database;
        let mut page = self.pg_page;
        let mut copy: Option<String> = None;
        let error = self.pg_error.clone();
        let result = self.pg_result.clone();
        let ms = self.pg_ms;
        let store: &admin::Store = &self.pg_store;

        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(320.0);
                setup_card(ui, &pal, "Connection", |ui| {
                    admin_field(ui, &pal, "Name", &mut name, false);
                    admin_field(ui, &pal, "Host", &mut host, false);
                    admin_field(ui, &pal, "Port", &mut port, false);
                    admin_field(ui, &pal, "User", &mut user, false);
                    admin_field(ui, &pal, "Password", &mut pass, true);
                    admin_field(ui, &pal, "Service database", &mut db, false);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if connected {
                            if ghost_button(ui, &pal, "Disconnect").clicked() {
                                want_disconnect = true;
                            }
                            pill(ui, "connected (sample)", pal.ok);
                        } else if primary_button(ui, &pal, "Connect", 110.0).clicked() {
                            want_connect = true;
                        }
                    });
                    if let Some(e) = &error {
                        ui.add_space(4.0);
                        ui.label(RichText::new(e).size(12.3).color(pal.warn));
                    }
                });
                ui.add_space(8.0);

                if connected {
                    setup_card(ui, &pal, "Databases", |ui| {
                        for (i, d) in store.dialect.databases().iter().enumerate() {
                            let active = i == database;
                            let resp = ui.add(
                                egui::Button::new(
                                    RichText::new(format!("db  {}", d))
                                        .size(13.0)
                                        .color(if active { pal.text } else { pal.muted }),
                                )
                                .fill(if active { pal.card2 } else { Color32::TRANSPARENT })
                                .stroke(Stroke::NONE)
                                .rounding(Rounding::same(theme::RADIUS_SM))
                                .min_size(Vec2::new(270.0, 26.0)),
                            );
                            if resp.clicked() {
                                database = i;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    setup_card(ui, &pal, "Tables", |ui| {
                        for r in &store.relations {
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    if r.view { "view" } else { "tbl" },
                                    r.name
                                ))
                                .size(12.8)
                                .color(pal.muted),
                            );
                        }
                    });
                }
            });

            ui.add_space(12.0);
            ui.vertical(|ui| {
                setup_card(ui, &pal, "SQL editor", |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut sql)
                            .desired_rows(4)
                            .margin(egui::Margin::symmetric(10.0, 8.0))
                            .desired_width(f32::INFINITY)
                            .hint_text("select * from invoices order by amount desc"),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, &pal, "Run", 92.0).clicked() {
                            run = true;
                        }
                        if ghost_button(ui, &pal, "Copy CSV").clicked() {
                            if let Some(q) = &result {
                                copy = Some(admin::to_csv(q));
                            }
                        }
                        if ms > 0.0 {
                            ui.label(
                                RichText::new(format!("{:.2} ms", ms))
                                    .size(12.0)
                                    .color(pal.muted),
                            );
                        }
                    });
                });
                ui.add_space(8.0);
                match &result {
                    None => empty_state(
                        ui,
                        &pal,
                        "No result yet",
                        if connected {
                            "Press Run to read the rows of the sample schema."
                        } else {
                            "Connect first, then press Run."
                        },
                    ),
                    Some(q) => {
                        let pages = q.page_count(6);
                        let now = page.min(pages - 1);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&q.note).size(12.8).color(pal.muted));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ghost_button(ui, &pal, "Next").clicked() && now + 1 < pages {
                                    page = now + 1;
                                }
                                ui.label(
                                    RichText::new(format!("page {} of {}", now + 1, pages))
                                        .size(12.3)
                                        .color(pal.muted),
                                );
                                if ghost_button(ui, &pal, "Prev").clicked() && now > 0 {
                                    page = now - 1;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        egui::Frame::none()
                            .fill(pal.card)
                            .rounding(Rounding::same(9.0))
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                            .show(ui, |ui| {
                                admin_grid(ui, &pal, "pg_result", &q.columns, q.slice(now, 6));
                            });
                    }
                }
            });
        });

        self.pg_name = name;
        self.pg_host = host;
        self.pg_port = port;
        self.pg_user = user;
        self.pg_pass = pass;
        self.pg_db = db;
        self.pg_sql = sql;
        self.pg_database = database;
        self.pg_page = page;
        if let Some(c) = copy {
            ui.ctx().output_mut(|o| o.copied_text = c);
            self.toast = Some(("Copied the rows as CSV".to_string(), self.now));
        }
        if want_disconnect {
            self.pg_connected = false;
            self.pg_result = None;
            self.pg_error = None;
        }
        if want_connect {
            // BL-13: Validate host, port, and database before connecting.
            let h = self.pg_host.trim();
            let d = self.pg_db.trim();
            let p_num = self.pg_port.trim().parse::<u16>().ok().filter(|&p| p > 0);
            if h.is_empty() || d.is_empty() {
                self.pg_error = Some("Host and database are required".to_string());
            } else if let Some(p_num) = p_num {
                let listening = (h == "127.0.0.1" || h.eq_ignore_ascii_case("localhost"))
                    && port_is_open(p_num);
                if listening {
                    self.pg_connected = true;
                    self.pg_error = None;
                    self.pg_page = 0;
                    self.toast = Some((
                        format!(
                            "Port {}:{} is listening (sample schema active)",
                            h, p_num
                        ),
                        self.now,
                    ));
                } else {
                    self.pg_error = Some(format!(
                        "Nothing is listening on {}:{} yet",
                        h, p_num
                    ));
                }
            } else {
                self.pg_error = Some("Port must be a number between 1 and 65535".to_string());
            }
        }
        if run {
            if !self.pg_connected {
                self.pg_error = Some("Connect first before running a query".to_string());
            } else {
                let started = std::time::Instant::now();
                match admin::run_select(&self.pg_store, &self.pg_sql) {
                    Ok(q) => {
                        let ms = started.elapsed().as_secs_f64() * 1000.0;
                        self.pg_ms = ms;
                        self.pg_result = Some(q);
                        self.pg_page = 0;
                        self.pg_error = None;
                    }
                    Err(e) => {
                        self.pg_ms = 0.0;
                        self.pg_error = Some(e);
                    }
                }
            }
        }
    }
}
