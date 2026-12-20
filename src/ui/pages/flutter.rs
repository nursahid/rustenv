// Flutter "General" dashboard tab: 5 KPI status cards, SDK Details, Environment,
// Doctor Snapshot, Command Center (Flutter SDK / Pub Tools / Build / Quality / Doctor),
// and live Console Output.

use crate::app::App;
use crate::bins;
use crate::infra::flutter::{self, DoctorStatus};
use crate::model::{Pal, Service, SvcState};
use crate::ui::widgets::{ghost_button, pill, primary_button};
use eframe::egui::{self, Align, Align2, Color32, FontId, Layout, RichText, Rounding, Sense, Stroke, Vec2};

impl App {
    pub fn active_rustenv_java_home(&self) -> Option<std::path::PathBuf> {
        let java_svc = self.services.iter().find(|sv| sv.id == "java")?;
        if !matches!(java_svc.state, SvcState::Running | SvcState::Starting) {
            return None;
        }
        let exe = bins::program_path(java_svc);
        if !exe.is_file() {
            return None;
        }
        exe.parent()
            .and_then(|d| d.parent())
            .map(|p| p.to_path_buf())
    }

    pub fn trigger_flutter_scan(&mut self, s: &Service) {
        if self.flutter_scan_rx.is_some() {
            return;
        }
        let exe = bins::program_path(s);
        let java_home = self.active_rustenv_java_home();
        let (tx, rx) = std::sync::mpsc::channel();
        self.flutter_scan_rx = Some(rx);
        std::thread::spawn(move || {
            let info = flutter::scan_flutter_info(&exe, java_home.as_deref());
            let _ = tx.send(info);
        });
    }

    pub fn trigger_flutter_cmd(&mut self, s: &Service, program: &str, args: &[&str]) {
        if self.flutter_cmd_rx.is_some() {
            self.toast("A Flutter command is already running…");
            return;
        }
        let exe = bins::program_path(s);
        let java_home = self.active_rustenv_java_home();
        let prog = program.to_string();
        let arg_vec: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
        self.flutter_cmd_busy = true;
        self.flutter_console = format!("$ {} {}\nRunning…\n", prog, arg_vec.join(" "));
        let (tx, rx) = std::sync::mpsc::channel();
        self.flutter_cmd_rx = Some(rx);
        std::thread::spawn(move || {
            let out = flutter::run_flutter_command(&exe, &prog, &arg_vec, java_home.as_deref());
            let _ = tx.send(out);
        });
    }

    pub fn trigger_flutter_fix(&mut self, s: &Service) {
        if self.flutter_cmd_rx.is_some() {
            self.toast("A Flutter command is already running…");
            return;
        }
        let exe = bins::program_path(s);
        let java_home = self.active_rustenv_java_home();
        self.flutter_cmd_busy = true;
        self.flutter_console =
            "=== Running Flutter Auto-Fix (SDK, Dart, Channel & ADB)... ===\n".to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.flutter_cmd_rx = Some(rx);
        std::thread::spawn(move || {
            let out = flutter::run_flutter_fix(&exe, java_home.as_deref());
            let _ = tx.send(out);
        });
    }

    pub fn tab_flutter_general(&mut self, ui: &mut egui::Ui, s: &Service) {
        let pal = self.pal;
        if !self.flutter_info.scanned && self.flutter_scan_rx.is_none() {
            self.trigger_flutter_scan(s);
        }

        let mut info = self.flutter_info.clone();
        if let Some(jh) = self.active_rustenv_java_home() {
            info.java_home = jh.display().to_string();
        }
        if !self.flutter_env_loaded && info.scanned {
            let clean = |v: &str| if v == "—" { String::new() } else { v.to_string() };
            self.flutter_env_draft = [
                clean(&info.android_home),
                clean(&info.android_sdk_root),
                clean(&info.java_home),
                clean(&info.flutter_root),
            ];
            self.flutter_env_loaded = true;
        }
        let scanning = self.flutter_scan_rx.is_some();
        let mut do_refresh = false;
        let mut do_auto_fix = false;
        let mut save_env_all = false;
        let mut browse_env_idx: Option<usize> = None;
        let mut run_cmd: Option<(&str, Vec<&str>)> = None;

        // ── Row 1: 5 Status KPI Cards ────────────────────────────────────────
        let avail_w = ui.available_width().max(640.0);
        let kpi_gap = 10.0_f32;
        let kpi_w = ((avail_w - kpi_gap * 4.0) / 5.0).max(116.0);

        let flutter_ok = !info.flutter_ver.is_empty();
        let dart_ok = !info.dart_ver.is_empty();
        let chan_ok = !info.channel.is_empty();
        let total_doc = info.doctor_ok + info.doctor_warn + info.doctor_err;
        let sdk_ok = (info.android_home != "—" && !info.android_home.is_empty()) || info.doctor_ok > 0;
        let sdk_val = if total_doc > 0 {
            format!("{}/{} ready", info.doctor_ok, total_doc)
        } else if info.android_home != "—" && !info.android_home.is_empty() {
            "SDK ready".to_string()
        } else if scanning {
            "Scanning…".to_string()
        } else {
            "Not ready".to_string()
        };
        let adb_ok = info.adb_devices > 0 || info.adb_ready;
        let adb_val = if info.adb_devices > 0 {
            format!("{} connected", info.adb_devices)
        } else if info.adb_ready {
            "ADB ready (0)".to_string()
        } else {
            "No devices".to_string()
        };

        let kpis: [(&str, String, bool); 5] = [
            (
                "FLUTTER",
                if flutter_ok {
                    info.flutter_ver.clone()
                } else if scanning {
                    "…".to_string()
                } else {
                    s.version().to_string()
                },
                flutter_ok,
            ),
            (
                "DART",
                if dart_ok {
                    info.dart_ver.clone()
                } else if scanning {
                    "…".to_string()
                } else {
                    "—".to_string()
                },
                dart_ok,
            ),
            (
                "CHANNEL",
                if chan_ok {
                    info.channel.clone()
                } else if scanning {
                    "…".to_string()
                } else {
                    "—".to_string()
                },
                chan_ok,
            ),
            ("ANDROID SDK", sdk_val, sdk_ok),
            ("ADB DEVICES", adb_val, adb_ok),
        ];

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = kpi_gap;
            for (label, val, ok) in &kpis {
                kpi_card(ui, &pal, kpi_w, label, val, *ok);
            }
        });
        ui.add_space(12.0);

        // ── Row 2: Two-Column Body (Left Details + Right Command Center/Console) ─
        let split_gap = 12.0_f32;
        let left_w = (avail_w * 0.27).clamp(245.0, 310.0);
        let right_w = (avail_w - left_w - split_gap).max(380.0);

        egui::ScrollArea::vertical()
            .id_salt("flutter_general_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = split_gap;

                    // ── LEFT COLUMN ──────────────────────────────────────────
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(left_w);

                            // Card 1: SDK Details
                            section_card(ui, &pal, left_w, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("SDK Details")
                                            .size(13.8)
                                            .strong()
                                            .color(pal.text),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if link_action(
                                            ui,
                                            &pal,
                                            if scanning { "Scanning…" } else { "Refresh" },
                                        )
                                        .clicked()
                                        {
                                            do_refresh = true;
                                        }
                                    });
                                });
                                ui.add_space(8.0);
                                fn dash(v: &str) -> &str {
                                    if v.is_empty() { "—" } else { v }
                                }
                                detail_kv(ui, &pal, "Flutter", dash(&info.flutter_ver));
                                detail_kv(ui, &pal, "Dart", dash(&info.dart_ver));
                                detail_kv_pill(
                                    ui,
                                    &pal,
                                    "Channel",
                                    dash(&info.channel),
                                    if chan_ok { pal.ok } else { pal.muted },
                                );
                                detail_kv(ui, &pal, "Source", dash(&info.source));
                                detail_kv(
                                    ui,
                                    &pal,
                                    "Search Dirs",
                                    if info.scanned { "scanned" } else { "pending" },
                                );
                                detail_kv(ui, &pal, "Engine", dash(&info.engine));
                                detail_kv(ui, &pal, "Build Date", dash(&info.build_date));
                                detail_kv(ui, &pal, "Binary", dash(&info.binary));
                            });
                            ui.add_space(10.0);

                            // Card 2: Environment (compact read-only by default, Edit toggles inputs + Browse)
                            section_card(ui, &pal, left_w, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Environment")
                                            .size(13.8)
                                            .strong()
                                            .color(pal.text),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if self.flutter_env_editing {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Save")
                                                            .size(11.6)
                                                            .strong()
                                                            .color(pal.ok),
                                                    )
                                                    .fill(pal.ok.gamma_multiply(0.14))
                                                    .stroke(Stroke::new(
                                                        1.0_f32,
                                                        pal.ok.gamma_multiply(0.55),
                                                    ))
                                                    .rounding(Rounding::same(6.0)),
                                                )
                                                .on_hover_text(
                                                    "Simpan semua variabel Environment ke Windows User Environment",
                                                )
                                                .clicked()
                                            {
                                                save_env_all = true;
                                            }
                                            if link_action(ui, &pal, "Cancel").clicked() {
                                                self.flutter_env_editing = false;
                                                self.flutter_env_loaded = false;
                                            }
                                        } else if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Edit")
                                                        .size(11.6)
                                                        .strong()
                                                        .color(pal.accent),
                                                )
                                                .fill(pal.accent.gamma_multiply(0.14))
                                                .stroke(Stroke::new(
                                                    1.0_f32,
                                                    pal.accent.gamma_multiply(0.5),
                                                ))
                                                .rounding(Rounding::same(6.0)),
                                            )
                                            .on_hover_text("Edit Flutter & Android Environment variables")
                                            .clicked()
                                        {
                                            let clean = |v: &str| {
                                                if v == "—" { String::new() } else { v.to_string() }
                                            };
                                            self.flutter_env_draft = [
                                                clean(&info.android_home),
                                                clean(&info.android_sdk_root),
                                                clean(&info.java_home),
                                                clean(&info.flutter_root),
                                            ];
                                            self.flutter_env_editing = true;
                                        }
                                    });
                                });
                                ui.add_space(8.0);
                                let env_keys = [
                                    "ANDROID_HOME",
                                    "ANDROID_SDK_ROOT",
                                    "JAVA_HOME",
                                    "FLUTTER_ROOT",
                                ];
                                if !self.flutter_env_editing {
                                    detail_kv(ui, &pal, "ANDROID_HOME", &info.android_home);
                                    detail_kv(ui, &pal, "ANDROID_SDK_ROOT", &info.android_sdk_root);
                                    detail_kv(ui, &pal, "JAVA_HOME", &info.java_home);
                                    detail_kv(ui, &pal, "FLUTTER_ROOT", &info.flutter_root);
                                } else {
                                    let inner_w = (left_w - 28.0).max(160.0);
                                    let in_w = (inner_w - 38.0).max(100.0);
                                    for (ei, key) in env_keys.iter().enumerate() {
                                        ui.label(
                                            RichText::new(*key)
                                                .size(11.0)
                                                .strong()
                                                .color(pal.muted),
                                        );
                                        ui.add_space(2.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            let resp = ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.flutter_env_draft[ei],
                                                )
                                                .hint_text("Not set")
                                                .margin(egui::Margin::symmetric(6.0, 4.0))
                                                .desired_width(in_w),
                                            );
                                            if resp.lost_focus()
                                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                            {
                                                save_env_all = true;
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("\u{f07c}")
                                                            .font(FontId::new(
                                                                11.5,
                                                                egui::FontFamily::Name(
                                                                    "fa-solid".into(),
                                                                ),
                                                            ))
                                                            .color(pal.text),
                                                    )
                                                    .fill(pal.card2)
                                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                                    .rounding(Rounding::same(6.0))
                                                    .min_size(Vec2::new(26.0, 24.0)),
                                                )
                                                .on_hover_text(format!("Browse folder for {}", key))
                                                .clicked()
                                            {
                                                browse_env_idx = Some(ei);
                                            }
                                        });
                                        ui.add_space(6.0);
                                    }
                                }
                            });
                            ui.add_space(10.0);

                            // Card 3: Doctor Snapshot
                            section_card(ui, &pal, left_w, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Doctor Snapshot")
                                            .size(13.8)
                                            .strong()
                                            .color(pal.text),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if link_action(ui, &pal, "Refresh").clicked() {
                                            do_refresh = true;
                                        }
                                    });
                                });
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    pill(ui, &format!("{} OK", info.doctor_ok), pal.ok);
                                    pill(ui, &format!("{} Warn", info.doctor_warn), pal.warn);
                                    pill(ui, &format!("{} Error", info.doctor_err), pal.danger);
                                });
                                ui.add_space(8.0);
                                if info.doctor_items.is_empty() {
                                    ui.label(
                                        RichText::new(if scanning {
                                            "Running flutter doctor…"
                                        } else {
                                            "No doctor output yet. Click Refresh."
                                        })
                                        .size(12.2)
                                        .color(pal.muted),
                                    );
                                } else {
                                    for item in &info.doctor_items {
                                        let (glyph, col) = match item.status {
                                            DoctorStatus::Ok => ("\u{f058}", pal.ok),
                                            DoctorStatus::Warn => ("\u{f06a}", pal.warn),
                                            DoctorStatus::Error => ("\u{f057}", pal.danger),
                                        };
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            ui.label(
                                                RichText::new(glyph)
                                                    .font(FontId::new(
                                                        12.5,
                                                        egui::FontFamily::Name("fa-solid".into()),
                                                    ))
                                                    .color(col),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&item.text)
                                                        .size(12.2)
                                                        .color(pal.text),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_text(&item.text);
                                        });
                                        ui.add_space(4.0);
                                    }
                                }
                            });
                        },
                    );

                    // ── RIGHT COLUMN ─────────────────────────────────────────
                    ui.allocate_ui_with_layout(
                        Vec2::new(right_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(right_w);

                            // Card 1: Command Center
                            section_card(ui, &pal, right_w, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Command Center")
                                            .size(13.8)
                                            .strong()
                                            .color(pal.text),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if self.flutter_cmd_busy {
                                            pill(ui, "Running…", pal.warn);
                                            ui.spinner();
                                        } else {
                                            pill(ui, "Idle", pal.muted);
                                        }
                                    });
                                });
                                ui.add_space(10.0);

                                // Sub-tabs with blue underline
                                let subtabs = [
                                    "Flutter SDK",
                                    "Pub Tools",
                                    "Build",
                                    "Quality",
                                    "Doctor",
                                ];
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 18.0;
                                    for (ti, lbl) in subtabs.iter().enumerate() {
                                        let active = self.flutter_cmd_tab == ti;
                                        let resp = ui.add(
                                            egui::Button::new(
                                                RichText::new(*lbl)
                                                    .size(13.0)
                                                    .strong()
                                                    .color(if active {
                                                        pal.accent
                                                    } else {
                                                        pal.muted
                                                    }),
                                            )
                                            .fill(Color32::TRANSPARENT)
                                            .stroke(Stroke::NONE),
                                        );
                                        if active {
                                            let r = resp.rect;
                                            ui.painter().line_segment(
                                                [
                                                    egui::pos2(r.min.x, r.max.y + 3.0),
                                                    egui::pos2(r.max.x, r.max.y + 3.0),
                                                ],
                                                Stroke::new(2.0_f32, pal.accent),
                                            );
                                        }
                                        if resp.clicked() {
                                            self.flutter_cmd_tab = ti;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                ui.separator();
                                ui.add_space(10.0);

                                match self.flutter_cmd_tab {
                                    0 => {
                                        ui.label(
                                            RichText::new("Upgrade Flutter and manage channels.")
                                                .size(12.6)
                                                .color(pal.muted),
                                        );
                                        ui.add_space(8.0);
                                        ui.horizontal_wrapped(|ui| {
                                            if primary_button(ui, &pal, "flutter upgrade", 124.0)
                                                .clicked()
                                            {
                                                run_cmd = Some(("flutter", vec!["upgrade"]));
                                            }
                                            if ghost_button(ui, &pal, "List channels").clicked() {
                                                run_cmd = Some(("flutter", vec!["channel"]));
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Fix SDK & ADB")
                                                            .size(12.2)
                                                            .strong()
                                                            .color(pal.ok),
                                                    )
                                                    .fill(pal.ok.gamma_multiply(0.14))
                                                    .stroke(Stroke::new(
                                                        1.0_f32,
                                                        pal.ok.gamma_multiply(0.55),
                                                    ))
                                                    .rounding(Rounding::same(6.0)),
                                                )
                                                .on_hover_text(
                                                    "Auto-fix Dart, Channel, PATH (WHERE/Git), & restart ADB server",
                                                )
                                                .clicked()
                                            {
                                                do_auto_fix = true;
                                            }
                                        });
                                        ui.add_space(10.0);
                                        ui.label(
                                            RichText::new("Switch channel:")
                                                .size(12.2)
                                                .color(pal.muted),
                                        );
                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            for ch in ["stable", "beta", "master"] {
                                                if ghost_button(ui, &pal, ch).clicked() {
                                                    run_cmd = Some(("flutter", vec!["channel", ch]));
                                                }
                                            }
                                        });
                                    }
                                    1 => {
                                        ui.label(
                                            RichText::new("Manage Dart & Flutter packages.")
                                                .size(12.6)
                                                .color(pal.muted),
                                        );
                                        ui.add_space(8.0);
                                        ui.horizontal_wrapped(|ui| {
                                            if primary_button(ui, &pal, "flutter pub get", 120.0)
                                                .clicked()
                                            {
                                                run_cmd = Some(("flutter", vec!["pub", "get"]));
                                            }
                                            if ghost_button(ui, &pal, "pub upgrade").clicked() {
                                                run_cmd = Some(("flutter", vec!["pub", "upgrade"]));
                                            }
                                            if ghost_button(ui, &pal, "pub outdated").clicked() {
                                                run_cmd = Some(("flutter", vec!["pub", "outdated"]));
                                            }
                                            if ghost_button(ui, &pal, "cache repair").clicked() {
                                                run_cmd =
                                                    Some(("flutter", vec!["pub", "cache", "repair"]));
                                            }
                                        });
                                    }
                                    2 => {
                                        ui.label(
                                            RichText::new("Build release & debug targets.")
                                                .size(12.6)
                                                .color(pal.muted),
                                        );
                                        ui.add_space(8.0);
                                        ui.horizontal_wrapped(|ui| {
                                            if primary_button(ui, &pal, "build apk", 96.0).clicked()
                                            {
                                                run_cmd = Some(("flutter", vec!["build", "apk"]));
                                            }
                                            if ghost_button(ui, &pal, "build appbundle").clicked() {
                                                run_cmd =
                                                    Some(("flutter", vec!["build", "appbundle"]));
                                            }
                                            if ghost_button(ui, &pal, "build web").clicked() {
                                                run_cmd = Some(("flutter", vec!["build", "web"]));
                                            }
                                            if ghost_button(ui, &pal, "build windows").clicked() {
                                                run_cmd =
                                                    Some(("flutter", vec!["build", "windows"]));
                                            }
                                            if ghost_button(ui, &pal, "flutter clean").clicked() {
                                                run_cmd = Some(("flutter", vec!["clean"]));
                                            }
                                        });
                                    }
                                    3 => {
                                        ui.label(
                                            RichText::new("Analyze, format, and test your Flutter codebase.")
                                                .size(12.6)
                                                .color(pal.muted),
                                        );
                                        ui.add_space(8.0);
                                        ui.horizontal_wrapped(|ui| {
                                            if primary_button(ui, &pal, "flutter analyze", 120.0)
                                                .clicked()
                                            {
                                                run_cmd = Some(("flutter", vec!["analyze"]));
                                            }
                                            if ghost_button(ui, &pal, "dart format .").clicked() {
                                                run_cmd = Some(("dart", vec!["format", "."]));
                                            }
                                            if ghost_button(ui, &pal, "flutter test").clicked() {
                                                run_cmd = Some(("flutter", vec!["test"]));
                                            }
                                            if ghost_button(ui, &pal, "dart fix --dry-run")
                                                .clicked()
                                            {
                                                run_cmd =
                                                    Some(("dart", vec!["fix", "--dry-run"]));
                                            }
                                        });
                                    }
                                    _ => {
                                        ui.label(
                                            RichText::new(
                                                "Diagnose Flutter toolchain, Android licenses, and devices.",
                                            )
                                            .size(12.6)
                                            .color(pal.muted),
                                        );
                                        ui.add_space(8.0);
                                        ui.horizontal_wrapped(|ui| {
                                            if primary_button(ui, &pal, "flutter doctor -v", 128.0)
                                                .clicked()
                                            {
                                                run_cmd = Some(("flutter", vec!["doctor", "-v"]));
                                            }
                                            if ghost_button(ui, &pal, "flutter devices").clicked() {
                                                run_cmd = Some(("flutter", vec!["devices"]));
                                            }
                                            if ghost_button(ui, &pal, "flutter emulators").clicked()
                                            {
                                                run_cmd = Some(("flutter", vec!["emulators"]));
                                            }
                                            if ghost_button(ui, &pal, "flutter --version").clicked()
                                            {
                                                run_cmd = Some(("flutter", vec!["--version"]));
                                            }
                                            if ghost_button(ui, &pal, "Fix SDK & ADB").clicked() {
                                                do_auto_fix = true;
                                            }
                                        });
                                    }
                                }
                            });
                            ui.add_space(12.0);

                            // Card 2: Console Output (dark terminal box)
                            let term_bg = Color32::from_rgb(0x11, 0x13, 0x18);
                            let term_hdr = Color32::from_rgb(0x17, 0x1a, 0x22);
                            egui::Frame::none()
                                .fill(term_bg)
                                .rounding(Rounding::same(10.0))
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .inner_margin(egui::Margin::ZERO)
                                .show(ui, |ui| {
                                    ui.set_width(right_w);
                                    egui::Frame::none()
                                        .fill(term_hdr)
                                        .rounding(Rounding {
                                            nw: 10.0,
                                            ne: 10.0,
                                            sw: 0.0,
                                            se: 0.0,
                                        })
                                        .inner_margin(egui::Margin::symmetric(14.0, 9.0))
                                        .show(ui, |ui| {
                                            ui.set_width((right_w - 28.0).max(200.0));
                                            ui.horizontal(|ui| {
                                                let (dot_r, _) = ui.allocate_exact_size(
                                                    Vec2::splat(10.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().circle_filled(
                                                    dot_r.center(),
                                                    4.0,
                                                    if self.flutter_cmd_busy {
                                                        pal.warn
                                                    } else {
                                                        pal.ok
                                                    },
                                                );
                                                ui.label(
                                                    RichText::new("Console Output")
                                                        .size(12.8)
                                                        .strong()
                                                        .color(pal.text),
                                                );
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        if link_action(ui, &pal, "Clear").clicked()
                                                        {
                                                            self.flutter_console.clear();
                                                        }
                                                        ui.add_space(10.0);
                                                        if link_action(ui, &pal, "Copy").clicked() {
                                                            let out = if self
                                                                .flutter_console
                                                                .is_empty()
                                                            {
                                                                "Ready. Run a command above to see output here."
                                                            } else {
                                                                self.flutter_console.as_str()
                                                            };
                                                            ui.output_mut(|o| {
                                                                o.copied_text = out.to_string()
                                                            });
                                                            self.toast("Console output copied");
                                                        }
                                                    },
                                                );
                                            });
                                        });

                                    egui::Frame::none()
                                        .fill(term_bg)
                                        .inner_margin(egui::Margin::same(14.0))
                                        .show(ui, |ui| {
                                            egui::ScrollArea::vertical()
                                                .id_salt("flutter_console_scroll")
                                                .min_scrolled_height(310.0)
                                                .max_height(360.0)
                                                .auto_shrink([false, false])
                                                .show(ui, |ui| {
                                                    let body = if self.flutter_console.is_empty() {
                                                        "Ready. Run a command above to see output here."
                                                    } else {
                                                        self.flutter_console.as_str()
                                                    };
                                                    ui.label(
                                                        RichText::new(body)
                                                            .monospace()
                                                            .size(12.5)
                                                            .color(Color32::from_rgb(
                                                                0xd8, 0xe0, 0xee,
                                                            )),
                                                    );
                                                });
                                        });
                                });
                        },
                    );
                });
            });

        if let Some(ei) = browse_env_idx {
            let init = self.flutter_env_draft[ei].trim().to_string();
            let (tx, rx) = std::sync::mpsc::channel();
            self.flutter_env_browse_rx = Some(rx);
            std::thread::spawn(move || {
                let picked = crate::infra::os_open::browse_folder_native(&init);
                let _ = tx.send((ei, picked));
            });
        }
        if save_env_all {
            let env_keys = ["ANDROID_HOME", "ANDROID_SDK_ROOT", "JAVA_HOME", "FLUTTER_ROOT"];
            let mut errs = Vec::new();
            for (ei, key) in env_keys.iter().enumerate() {
                if let Err(e) =
                    crate::infra::env_path::set_user_env_var(key, &self.flutter_env_draft[ei])
                {
                    errs.push(e);
                }
            }
            if errs.is_empty() {
                self.flutter_env_editing = false;
                self.flutter_env_loaded = false;
                self.toast_with(
                    crate::app::ToastKind::Success,
                    "Environment Flutter berhasil diubah",
                );
                self.trigger_flutter_scan(s);
            } else {
                self.toast_with(crate::app::ToastKind::Error, &errs[0]);
            }
        }
        if do_auto_fix {
            self.trigger_flutter_fix(s);
        }
        if do_refresh {
            self.flutter_env_loaded = false;
            self.trigger_flutter_scan(s);
        }
        if let Some((prog, args)) = run_cmd {
            self.trigger_flutter_cmd(s, prog, &args);
        }
    }
}

fn kpi_card(ui: &mut egui::Ui, pal: &Pal, width: f32, label: &str, value: &str, ok: bool) {
    let accent = if ok { pal.ok } else { pal.danger };
    let h = 66.0_f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(9.0), pal.card);
    ui.painter().rect_stroke(
        rect,
        Rounding::same(9.0),
        Stroke::new(1.0_f32, accent.gamma_multiply(0.45)),
    );
    // Crisp bottom colored bar matching the reference design
    let bar = egui::Rect::from_min_max(
        egui::pos2(rect.min.x + 2.0, rect.max.y - 2.5),
        egui::pos2(rect.max.x - 2.0, rect.max.y),
    );
    ui.painter().rect_filled(bar, Rounding::same(2.0), accent);

    // Circular check / X icon on the left
    let circle_c = egui::pos2(rect.min.x + 24.0, rect.center().y);
    ui.painter()
        .circle_filled(circle_c, 13.0, accent.gamma_multiply(0.18));
    ui.painter().text(
        circle_c,
        Align2::CENTER_CENTER,
        if ok { "\u{f00c}" } else { "\u{f00d}" },
        FontId::new(12.0, egui::FontFamily::Name("fa-solid".into())),
        accent,
    );

    // Label + value
    ui.painter().text(
        egui::pos2(rect.min.x + 48.0, rect.min.y + 22.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(10.0),
        pal.muted,
    );
    ui.painter().text(
        egui::pos2(rect.min.x + 48.0, rect.min.y + 42.0),
        Align2::LEFT_CENTER,
        value,
        FontId::proportional(14.5),
        pal.text,
    );
}

fn section_card(ui: &mut egui::Ui, pal: &Pal, width: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(pal.card)
        .rounding(Rounding::same(10.0))
        .stroke(Stroke::new(1.0_f32, pal.border))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_width((width - 28.0).max(160.0));
            add_contents(ui);
        });
}

fn link_action(ui: &mut egui::Ui, pal: &Pal, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(12.2).color(pal.muted))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE),
    )
}

fn detail_kv(ui: &mut egui::Ui, pal: &Pal, key: &str, val: &str) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(98.0, 20.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(98.0);
                ui.label(RichText::new(key).size(12.0).color(pal.muted));
            },
        );
        ui.add(
            egui::Label::new(RichText::new(val).size(12.2).strong().color(pal.text)).truncate(),
        )
        .on_hover_text(val);
    });
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter()
        .rect_filled(r, 0.0, pal.border.gamma_multiply(0.35));
    ui.add_space(4.0);
}

fn detail_kv_pill(ui: &mut egui::Ui, pal: &Pal, key: &str, val: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(98.0, 22.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(98.0);
                ui.label(RichText::new(key).size(12.0).color(pal.muted));
            },
        );
        pill(ui, val, color);
    });
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter()
        .rect_filled(r, 0.0, pal.border.gamma_multiply(0.35));
    ui.add_space(4.0);
}
