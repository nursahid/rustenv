// Settings page: 6 tabs (Setting, Module, Models, About, License, Donate).

use crate::app::{default_models_dir, Act, App};
use crate::brand;
use crate::icons;
use crate::model::{Group, SvcState};
use crate::theme;
use crate::ui::widgets::{
    donate_card, field_label, ghost_button, group_name, kv, pill, primary_button, service_card,
    service_matches_filter, setup_card, stat_card, tab_button, title_ink, title_swatch,
    TITLE_INKS,
};
use eframe::egui::{self, RichText, Rounding, Sense, Vec2};

impl App {
    fn setting_tab_labels(&self) -> [(&'static str, &'static str); 6] {
        [
            ("Setting", "Setelan"),
            ("Module", "Modul"),
            ("Models", "Model"),
            ("About", "Tentang"),
            ("License", "Lisensi"),
            ("Donate", "Donasi"),
        ]
    }

    pub fn page_setup(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        ui.label(
            RichText::new(if ind { "Setelan" } else { "Settings" })
                .size(theme::TEXT_2XL)
                .strong()
                .color(pal.text),
        );
        ui.label(
            RichText::new(if ind {
                "Setelan panel, modul layanan, lokasi model, tentang aplikasi, lisensi dan donasi."
            } else {
                "How the panel looks, the service modules, where models live, this app, its licence and how to support it."
            })
            .size(14.0)
            .color(pal.muted),
        );
        ui.add_space(10.0);

        let labels = self.setting_tab_labels();
        let mut pick: Option<usize> = None;
        ui.horizontal(|ui| {
            for (i, (en, id)) in labels.iter().enumerate() {
                let label = if ind { *id } else { *en };
                if tab_button(ui, &pal, label, self.setup_tab == i).clicked() {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            self.setup_tab = i;
        }
        ui.add_space(2.0);
        ui.separator();
        ui.add_space(8.0);

        match self.setup_tab {
            0 => self.setting_general(ui),
            1 => self.setting_modules(ui),
            2 => self.setting_models(ui),
            3 => self.setting_about(ui),
            4 => self.setting_license(ui),
            _ => self.setting_donate(ui),
        }
    }

    fn setting_modules(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let running = self
            .services
            .iter()
            .filter(|s| s.state == SvcState::Running)
            .count();
        let marked: usize = self
            .services
            .iter()
            .map(|s| s.versions.iter().filter(|v| v.installed).count())
            .sum();

        let mut acts: Vec<Act> = Vec::new();
        ui.horizontal(|ui| {
            stat_card(
                ui,
                &pal,
                if ind { "Berjalan" } else { "Running" },
                &running.to_string(),
                pal.ok,
            );
            stat_card(
                ui,
                &pal,
                if ind { "Versi ditandai" } else { "Marked versions" },
                &marked.to_string(),
                pal.accent,
            );
            stat_card(
                ui,
                &pal,
                if ind { "Situs" } else { "Sites" },
                &self.sites.len().to_string(),
                pal.warn,
            );
            stat_card(
                ui,
                &pal,
                if ind { "Kelompok" } else { "Groups" },
                &Group::ALL.len().to_string(),
                pal.muted,
            );
        });
        ui.add_space(12.0);

        let filter = self.filter.to_lowercase();
        let avail = ui.available_width();
        let cols: usize = if avail > 980.0 {
            3
        } else if avail > 640.0 {
            2
        } else {
            1
        };
        let gap = 10.0;
        let card_w = ((avail - 16.0 - gap * (cols as f32 - 1.0)) / cols as f32).max(180.0);

        egui::ScrollArea::both()
            .id_salt("setting_modules")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for &g in &Group::ALL {
                    let list: Vec<usize> = self
                        .services
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| s.group == g && service_matches_filter(s, &filter))
                        .map(|(i, _)| i)
                        .collect();
                    if list.is_empty() {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                        ui.painter()
                            .rect_filled(rect, Rounding::same(7.0), pal.card);
                        icons::paint(ui.painter(), rect.shrink(5.0), icons::for_group(g), pal.muted);
                        ui.add_space(5.0);
                        ui.label(
                            RichText::new(group_name(g, ind))
                                .size(15.5)
                                .strong()
                                .color(pal.text),
                        );
                        ui.label(
                            RichText::new(format!("{}", list.len()))
                                .size(12.6)
                                .color(pal.muted),
                        );
                    });
                    ui.add_space(6.0);
                    for chunk in list.chunks(cols) {
                        ui.horizontal_top(|ui| {
                            for &idx in chunk {
                                service_card(ui, &pal, &self.services[idx], idx, card_w, &mut acts);
                                ui.add_space(gap);
                            }
                        });
                        ui.add_space(6.0);
                    }
                    ui.add_space(14.0);
                }
            });
        for a in acts {
            self.apply(a);
        }
    }

    fn setting_models(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let mut browse: Option<usize> = None;
        let mut save = false;
        let mut reset = false;

        let (ollama_line, ollama_ok) = self.cached_dir_status(&self.models_ollama.clone(), ind);
        let (llama_line, llama_ok) = self.cached_dir_status(&self.models_llamacpp.clone(), ind);

        egui::ScrollArea::vertical()
            .id_salt("setting_models")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                setup_card(ui, &pal, "Ollama", |ui| {
                    field_label(ui, &pal, if ind { "Lokasi folder model" } else { "Models folder" });
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 118.0).max(180.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.models_ollama)
                                .hint_text("ollama")
                                .margin(egui::Margin::symmetric(10.0, 6.0))
                                .desired_width(w),
                        );
                        if ghost_button(ui, &pal, if ind { "Telusuri" } else { "Browse" }).clicked() {
                            browse = Some(0);
                        }
                    });
                    ui.label(
                        RichText::new(&ollama_line)
                            .size(13.1)
                            .color(if ollama_ok { pal.ok } else { pal.muted }),
                    );
                });
                // DOC-09: proper llama.cpp label.
                setup_card(ui, &pal, "llama.cpp", |ui| {
                    field_label(ui, &pal, if ind { "Lokasi folder model" } else { "Models folder" });
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 118.0).max(180.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.models_llamacpp)
                                .hint_text("llamacpp")
                                .margin(egui::Margin::symmetric(10.0, 6.0))
                                .desired_width(w),
                        );
                        if ghost_button(ui, &pal, if ind { "Telusuri" } else { "Browse" }).clicked() {
                            browse = Some(1);
                        }
                    });
                    ui.label(
                        RichText::new(&llama_line)
                            .size(13.1)
                            .color(if llama_ok { pal.ok } else { pal.muted }),
                    );
                });
                setup_card(
                    ui,
                    &pal,
                    if ind { "Cara pakai" } else { "How this is used" },
                    |ui| {
                        ui.label(
                            RichText::new(if ind {
                                "Panel menyimpan folder model tiap penyedia di settings.ini dan memeriksa isinya secara berkala."
                            } else {
                                "The panel stores one model folder per provider in settings.ini and checks its contents periodically."
                            })
                            .size(13.1)
                            .color(pal.muted),
                        );
                    },
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if primary_button(
                        ui,
                        &pal,
                        if ind { "Simpan lokasi" } else { "Save locations" },
                        150.0,
                    )
                    .clicked()
                    {
                        save = true;
                    }
                    if ghost_button(
                        ui,
                        &pal,
                        if ind { "Kembalikan bawaan" } else { "Reset to default" },
                    )
                    .clicked()
                    {
                        reset = true;
                    }
                });
            });
        if let Some(t) = browse {
            self.open_picker(t);
        }
        if reset {
            self.models_ollama = default_models_dir(0);
            self.models_llamacpp = default_models_dir(1);
            save = true;
        }
        if save {
            let ol = self.models_ollama.clone();
            let ll = self.models_llamacpp.clone();
            self.apply_ai_models_dir("ollama", &ol, false);
            self.apply_ai_models_dir("llamacpp", &ll, false);
            self.toast(if ind {
                "Lokasi model disimpan"
            } else {
                "Model folders saved"
            });
        }
    }

    fn setting_about(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        egui::ScrollArea::vertical()
            .id_salt("setting_about")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                setup_card(ui, &pal, "RustEnv", |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                        brand::mark(ui.painter(), rect, &pal);
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("RustEnv 0.1.0")
                                    .size(theme::TEXT_LG)
                                    .strong()
                                    .color(pal.text),
                            );
                            ui.label(
                                RichText::new(if ind {
                                    "Panel Environment Serve Lokal berbasis Rust"
                                } else {
                                    "A local environment server panel, written in Rust"
                                })
                                .size(13.5)
                                .color(pal.muted),
                            );
                        });
                    });
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(if ind {
                            "RustEnv menjalankan dan mengatur layanan yang dipakai untuk mengembangkan situs di komputer ini: web server, database, runtime bahasa, cache, mesin pencari, server email, runtime kontainer dan model AI lokal — lengkap dengan versi, berkas konfigurasi, log, port dan tugas terjadwal."
                        } else {
                            "RustEnv starts and looks after the services that sit behind the websites you work on: web servers, databases, language runtimes, caches, search engines, mail servers, container runtimes and local AI models — with their versions, config files, logs, ports and scheduled jobs."
                        })
                        .size(13.5)
                        .color(pal.text),
                    );
                });
                setup_card(
                    ui,
                    &pal,
                    if ind { "Pembuat" } else { "Made by" },
                    |ui| {
                        ui.label(
                            RichText::new("Nur Sahid, S.P, M.Kom.")
                                .size(15.5)
                                .strong()
                                .color(pal.text),
                        );
                        ui.label(
                            RichText::new(if ind {
                                "Penulis dan pemelihara RustEnv."
                            } else {
                                "Author and maintainer of RustEnv."
                            })
                            .size(13.1)
                            .color(pal.muted),
                        );
                    },
                );
                setup_card(
                    ui,
                    &pal,
                    if ind { "Ringkasan" } else { "At a glance" },
                    |ui| {
                        ui.horizontal(|ui| {
                            kv(
                                ui,
                                &pal,
                                if ind { "Layanan" } else { "Services" },
                                &self.services.len().to_string(),
                            );
                            ui.add_space(26.0);
                            kv(
                                ui,
                                &pal,
                                if ind { "Kelompok" } else { "Groups" },
                                &Group::ALL.len().to_string(),
                            );
                            ui.add_space(26.0);
                            kv(
                                ui,
                                &pal,
                                if ind { "Situs" } else { "Sites" },
                                &self.sites.len().to_string(),
                            );
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            kv(ui, &pal, "UI", "Rust + egui");
                            ui.add_space(26.0);
                            kv(
                                ui,
                                &pal,
                                if ind { "Lisensi" } else { "Licence" },
                                "GPL-3.0-or-later",
                            );
                            ui.add_space(26.0);
                            kv(ui, &pal, if ind { "Versi" } else { "Version" }, "0.1.0");
                        });
                    },
                );
            });
    }

    fn setting_license(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        egui::ScrollArea::vertical()
            .id_salt("setting_license")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                setup_card(
                    ui,
                    &pal,
                    if ind { "Lisensi" } else { "Licence" },
                    |ui| {
                        ui.label(
                            RichText::new("GNU General Public License, version 3 or later")
                                .size(15.5)
                                .strong()
                                .color(pal.text),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(if ind {
                                "RustEnv adalah perangkat lunak bebas. Anda boleh memakainya untuk keperluan apa pun, mempelajari cara kerjanya, mengubahnya sesuai kebutuhan, dan membagikannya kepada orang lain — termasuk versi yang sudah Anda ubah — dengan dua syarat: versi yang dibagikan tetap memakai lisensi yang sama, dan kode sumbernya tetap tersedia bagi siapa pun yang menerimanya."
                            } else {
                                "RustEnv is free software. You may use it for any purpose, study how it works, change it to suit yourself, and pass it on to others — including a version you have changed — on two conditions: what you pass on stays under this same licence, and its source code stays available to whoever receives it."
                            })
                            .size(13.5)
                            .color(pal.text),
                        );
                    },
                );
                setup_card(
                    ui,
                    &pal,
                    if ind { "Empat kebebasan" } else { "The four freedoms" },
                    |ui| {
                        let rows = if ind {
                            [
                                "Memakai program untuk tujuan apa pun.",
                                "Mempelajari cara program bekerja dan mengubahnya.",
                                "Membagikan salinan kepada orang lain.",
                                "Membagikan versi yang sudah diperbaiki, supaya orang lain ikut menikmatinya.",
                            ]
                        } else {
                            [
                                "Run the program for any purpose.",
                                "Study how it works and change it.",
                                "Pass copies on to other people.",
                                "Pass on a version you have improved, so the next person gets it too.",
                            ]
                        };
                        for (i, r) in rows.iter().enumerate() {
                            ui.horizontal(|ui| {
                                pill(ui, &format!("{}", i + 1), pal.accent);
                                ui.label(RichText::new(*r).size(13.5).color(pal.text));
                            });
                            ui.add_space(3.0);
                        }
                    },
                );
                setup_card(
                    ui,
                    &pal,
                    if ind { "Tanpa jaminan" } else { "No warranty" },
                    |ui| {
                        ui.label(
                            RichText::new(if ind {
                                "Program ini dibagikan apa adanya, tanpa jaminan apa pun, termasuk jaminan bahwa ia cocok untuk keperluan tertentu. Pemegang hak cipta tidak bertanggung jawab atas kerugian yang timbul dari pemakaiannya. Baca lisensi lengkapnya sebelum memakainya untuk hal yang penting."
                            } else {
                                "The program comes as it is, with no warranty at all, including that it suits a particular purpose. The copyright holder is not liable for losses that come from using it. Read the full licence before relying on it for anything that matters."
                            })
                            .size(13.5)
                            .color(pal.text),
                        );
                    },
                );
                setup_card(
                    ui,
                    &pal,
                    if ind { "Teks lengkap" } else { "The full text" },
                    |ui| {
                        ui.label(
                            RichText::new(if ind {
                                "Salinan lisensi GNU GPL versi 3 disediakan oleh Free Software Foundation di gnu.org/licenses."
                            } else {
                                "The Free Software Foundation publishes the GNU GPL version 3 at gnu.org/licenses."
                            })
                            .size(13.1)
                            .color(pal.muted),
                        );
                        // DL-05: clickable hyperlink.
                        ui.hyperlink_to(
                            "https://www.gnu.org/licenses/gpl-3.0.html",
                            "https://www.gnu.org/licenses/gpl-3.0.html",
                        );
                    },
                );
            });
    }

    fn setting_donate(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let mut copied: Option<String> = None;
        egui::ScrollArea::vertical()
            .id_salt("setting_donate")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    RichText::new(if ind {
                        "Dukung proyek RustEnv"
                    } else {
                        "Support the RustEnv project"
                    })
                    .size(15.5)
                    .strong()
                    .color(pal.text),
                );
                ui.label(
                    RichText::new(if ind {
                        "RustEnv gratis dan akan tetap gratis. Kalau panel ini menghemat waktu Anda, donasi dipakai untuk biaya pengembangan, pengujian, dan waktu server."
                    } else {
                        "RustEnv is free and stays free. If the panel saves you time, a donation goes towards development, testing and server time."
                    })
                    .size(13.5)
                    .color(pal.muted),
                );
                ui.add_space(10.0);
                donate_card(
                    ui,
                    &pal,
                    ind,
                    "Bank Jago",
                    "542-108403185613",
                    "Nur Sahid",
                    &mut copied,
                );
                donate_card(
                    ui,
                    &pal,
                    ind,
                    "GoPay",
                    "082192029998",
                    "Nur Sahid",
                    &mut copied,
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(if ind {
                        "Terima kasih atas dukungan Anda."
                    } else {
                        "Thank you for the support."
                    })
                    .size(13.1)
                    .color(pal.muted),
                );
            });
        if let Some(v) = copied {
            ui.ctx().output_mut(|o| o.copied_text = v.clone());
            self.toast(if ind {
                "Nomor rekening disalin"
            } else {
                "Account number copied"
            });
        }
    }

    fn setting_general(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ind = self.setup_lang == 1;
        let mut theme_clicked = false;
        let mut save = false;
        let mut bins_changed = false;
        egui::ScrollArea::vertical()
            .id_salt("setting_general")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                setup_card(ui, &pal, if ind { "Tampilan" } else { "Appearance" }, |ui| {
                    ui.horizontal(|ui| {
                        let label = if self.light {
                            if ind { "Mode gelap" } else { "Dark mode" }
                        } else if ind {
                            "Mode terang"
                        } else {
                            "Light mode"
                        };
                        if ghost_button(ui, &pal, label).clicked() {
                            self.light = !self.light;
                            theme_clicked = true;
                        }
                        ui.label(
                            RichText::new(if ind {
                                "Beralih antara palet gelap dan terang."
                            } else {
                                "Switch between the dark and the light palette."
                            })
                            .size(13.5)
                            .color(pal.muted),
                        );
                    });
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(if ind {
                            "Warna judul dialog"
                        } else {
                            "Dialog title colour"
                        })
                        .size(14.0)
                        .color(pal.text),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        for (i, ink) in TITLE_INKS.iter().enumerate() {
                            let c = title_ink(&pal, self.light, i);
                            if title_swatch(ui, c, self.title_color == i).clicked() {
                                self.title_color = i;
                                save = true;
                            }
                            ui.label(
                                RichText::new(if ind { ink.ind } else { ink.en })
                                    .size(12.6)
                                    .color(if self.title_color == i {
                                        c
                                    } else {
                                        pal.muted
                                    }),
                            );
                            ui.add_space(10.0);
                        }
                    });
                    ui.label(
                        RichText::new(if ind {
                            "Dipakai judul setiap dialog: nama Startup Group, pilih folder model, tambah situs dan jadwal baru."
                        } else {
                            "Used for the title of every dialog: Startup Group, models folder picker, Add site and New job."
                        })
                        .size(13.1)
                        .color(pal.muted),
                    );
                });
                setup_card(
                    ui,
                    &pal,
                    if ind {
                        "Folder binary layanan"
                    } else {
                        "Service binaries folder"
                    },
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(if ind { "Folder instalasi" } else { "Install root" })
                                    .size(14.0)
                                    .color(pal.text),
                            );
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.setup_bins_dir)
                                        .margin(egui::Margin::symmetric(10.0, 6.0))
                                        .desired_width(340.0),
                                )
                                .lost_focus()
                            {
                                bins_changed = true;
                                save = true;
                            }
                            if ghost_button(ui, &pal, if ind { "Terapkan" } else { "Apply" })
                                .clicked()
                            {
                                bins_changed = true;
                                save = true;
                            }
                        });
                        ui.label(
                            RichText::new(if ind {
                                "Paket binary layanan yang diinstal akan disimpan ke <folder>/<id>/bin dan otomatis masuk ke daftar binary."
                            } else {
                                "Installed service packages are placed under <folder>/<id>/bin and registered automatically in the binary list."
                            })
                            .size(13.1)
                            .color(pal.muted),
                        );
                    },
                );
                setup_card(ui, &pal, if ind { "Situs" } else { "Sites" }, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Sites folder").size(14.0).color(pal.text));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut self.setup_root)
                                    .margin(egui::Margin::symmetric(10.0, 6.0))
                                    .desired_width(280.0),
                            )
                            .lost_focus()
                        {
                            save = true;
                        }
                    });
                    ui.label(
                        RichText::new("Default root folder used when creating new sites.")
                            .size(13.1)
                            .color(pal.muted),
                    );
                });
                setup_card(ui, &pal, if ind { "Proksi" } else { "Proxy" }, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Host").size(14.0).color(pal.text));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut self.setup_proxy_host)
                                    .hint_text("127.0.0.1")
                                    .margin(egui::Margin::symmetric(10.0, 6.0))
                                    .desired_width(140.0),
                            )
                            .lost_focus()
                        {
                            save = true;
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new("Port").size(14.0).color(pal.text));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut self.setup_proxy_port)
                                    .margin(egui::Margin::symmetric(10.0, 6.0))
                                    .desired_width(70.0),
                            )
                            .lost_focus()
                        {
                            save = true;
                        }
                    });
                    ui.label(
                        RichText::new("Saved in settings.ini for tools that support an HTTP proxy.")
                            .size(13.1)
                            .color(pal.muted),
                    );
                });
                let mut autostart_changed = false;
                setup_card(ui, &pal, if ind { "Saat mulai" } else { "Startup" }, |ui| {
                    if ui
                        .checkbox(
                            &mut self.setup_autostart,
                            if ind {
                                "Auto-start saat login Windows, tampilkan ikon System Tray & jalankan kembali layanan aktif"
                            } else {
                                "Auto-start on Windows login, show System Tray icon & restart last active services"
                            },
                        )
                        .changed()
                    {
                        autostart_changed = true;
                        save = true;
                    }
                });
                if autostart_changed {
                    let ctx = ui.ctx().clone();
                    self.sync_tray_visibility(&ctx);
                }
                setup_card(ui, &pal, if ind { "Bahasa" } else { "Language" }, |ui| {
                    let langs = ["English", "Bahasa Indonesia"];
                    let before = self.setup_lang;
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("lang")
                            .selected_text(langs[self.setup_lang.min(langs.len() - 1)])
                            .show_ui(ui, |ui| {
                                for (i, l) in langs.iter().enumerate() {
                                    ui.selectable_value(&mut self.setup_lang, i, *l);
                                }
                            });
                        ui.label(
                            RichText::new(if ind {
                                "Seluruh jendela berganti bahasa saat dipilih."
                            } else {
                                "The whole window follows the language you pick."
                            })
                            .size(13.5)
                            .color(pal.muted),
                        );
                    });
                    if self.setup_lang != before {
                        save = true;
                    }
                });
                let mut scan_flyenv = false;
                setup_card(
                    ui,
                    &pal,
                    if ind {
                        "Impor dari FlyEnv"
                    } else {
                        "Import from FlyEnv"
                    },
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(if ind {
                                    "Deteksi situs, folder proyek, data database kompatibel, model Ollama, dan setelan AI dari FlyEnv."
                                } else {
                                    "Detect sites, project folders, compatible database data, Ollama models, and AI defaults from FlyEnv."
                                })
                                .size(13.0)
                                .color(pal.muted),
                            );
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if self.flyenv_busy {
                                ui.spinner();
                                ui.label(
                                    RichText::new(if ind {
                                        "Memindahkan folder FlyEnv…"
                                    } else {
                                        "Transferring FlyEnv folders…"
                                    })
                                    .size(12.6)
                                    .color(pal.warn),
                                );
                            } else if ghost_button(
                                ui,
                                &pal,
                                if ind {
                                    "Pindai & Impor FlyEnv"
                                } else {
                                    "Scan & Import FlyEnv"
                                },
                            )
                            .clicked()
                            {
                                scan_flyenv = true;
                            }
                        });
                    },
                );
                if scan_flyenv {
                    if let Some(root) = crate::infra::flyenv::detect_flyenv_root() {
                        let scan = crate::infra::flyenv::scan_flyenv(&root);
                        if scan.has_anything() {
                            self.flyenv_scan = Some(scan);
                            self.flyenv_modal = true;
                        } else {
                            self.toast("FlyEnv folder found, but no importable items detected");
                        }
                    } else {
                        self.toast("FlyEnv data folder not found on this computer");
                    }
                }
                setup_card(
                    ui,
                    &pal,
                    if ind {
                        "Penyimpanan & Clear Cache"
                    } else {
                        "Storage & Clear Cache"
                    },
                    |ui| {
                        ui.label(
                            RichText::new(if ind {
                                "Hapus arsip ZIP/TAR.GZ service, cache npm/pip, Windows Temp, serta riwayat .cargo (build, registry, git — termasuk .cargo\\bin jika service Rust aktif) untuk melegakan drive C:."
                            } else {
                                "Delete service ZIP/TAR.GZ archives, npm/pip caches, Windows Temp, and .cargo history (build, registry, git — plus .cargo\\bin when Rust service is active) to free up drive C:."
                            })
                            .size(12.8)
                            .color(pal.muted),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if self.cache_clearing {
                                ui.spinner();
                                ui.label(
                                    RichText::new(if ind {
                                        "Membersihkan cache…"
                                    } else {
                                        "Clearing cache…"
                                    })
                                    .size(13.0)
                                    .color(pal.muted),
                                );
                            } else if primary_button(ui, &pal, "Clear Cache", 120.0).clicked() {
                                self.cache_clearing = true;
                                let rust_active = self
                                    .services
                                    .iter()
                                    .any(|s| s.id == "rust" && s.state == crate::model::SvcState::Running);
                                let (tx, rx) = std::sync::mpsc::channel();
                                self.cache_clear_rx = Some(rx);
                                std::thread::spawn(move || {
                                    let sum = crate::infra::cache::clear_all_caches(rust_active);
                                    let _ = tx.send(sum);
                                });
                            }
                            if let Some(ref last) = self.last_cache_summary {
                                ui.add_space(8.0);
                                pill(
                                    ui,
                                    &format!(
                                        "{} ({} file)",
                                        crate::infra::cache::format_bytes(last.freed_bytes),
                                        last.files_removed
                                    ),
                                    pal.ok,
                                );
                            }
                        });
                    },
                );
                setup_card(ui, &pal, if ind { "Pembaruan" } else { "Updates" }, |ui| {
                    ui.horizontal(|ui| {
                        pill(
                            ui,
                            &format!("v{}", crate::infra::updater::CURRENT_VERSION),
                            pal.accent,
                        );
                        ui.label(
                            RichText::new("github.com/nursahid/rustenv")
                                .size(13.0)
                                .color(pal.muted),
                        );
                        ui.add_space(8.0);
                        if self.updater.checking || self.updater.downloading {
                            ui.spinner();
                        } else if ghost_button(
                            ui,
                            &pal,
                            if ind {
                                "Periksa pembaruan"
                            } else {
                                "Check for updates"
                            },
                        )
                        .clicked()
                        {
                            let proxy = self.proxy_url();
                            self.updater.check_now(proxy, true);
                        }
                    });
                });
            });
        if bins_changed {
            self.apply_bins_dir();
            self.toast(if ind {
                "Folder binary diperbarui"
            } else {
                "Service binaries folder updated"
            });
        }
        if theme_clicked {
            let ctx = ui.ctx().clone();
            self.set_theme(&ctx);
        } else if save {
            self.save_settings();
        }
    }
}
