// Frame tick: process health, transitions, pending_open, restart_pending,
// background port scan, local-time Cron executor, and AI Chat responses.

use crate::app::{App, LogLevel};
use crate::bins;
use crate::infra::installer::InstallEvent;
use crate::model::{clock_now, local_utc_offset_secs, now_secs, split_time, CronSpec, SvcState};

impl App {
    pub fn tick(&mut self) {
        let now = self.now;
        let mut events: Vec<(LogLevel, String)> = Vec::new();
        let mut started_now: Vec<usize> = Vec::new();
        let mut restart_now: Vec<usize> = Vec::new();
        let mut state_changed = false;

        // 1. Poll real OS child processes for unexpected exits.
        for (id, code) in self.procs.poll_exited() {
            if let Some(s) = self.services.iter_mut().find(|s| s.id == id) {
                if matches!(s.state, SvcState::Running | SvcState::Starting) {
                    s.state = SvcState::Stopped;
                    s.pid = 0;
                    state_changed = true;
                    let msg = format!(
                        "{} process exited (code {})",
                        s.name,
                        code.map(|c| c.to_string())
                            .unwrap_or_else(|| "signal".to_string())
                    );
                    s.log.push(format!("[{}] warn  {}", clock_now(), msg));
                    events.push((LogLevel::Warn, msg));
                }
            }
        }

        // 2. Service state transitions.
        for (idx, s) in self.services.iter_mut().enumerate() {
            match s.state {
                SvcState::Starting if now - s.since > 0.55 => {
                    if self.procs.is_alive(&s.id) || s.pid > 0 {
                        s.state = SvcState::Running;
                        started_now.push(idx);
                        state_changed = true;
                        s.log.push(format!(
                            "[{}] info  {} service running, pid: {}",
                            clock_now(),
                            s.name,
                            s.pid
                        ));
                        events.push((
                            LogLevel::Info,
                            format!("{} service running, pid: {}", s.name, s.pid),
                        ));
                        if let Some(url) = s.gui_url() {
                            s.log.push(format!(
                                "[{}] info  Web UI address: {} (Open web UI above)",
                                clock_now(),
                                url
                            ));
                        }
                    } else {
                        s.state = SvcState::Stopped;
                        s.pid = 0;
                        state_changed = true;
                    }
                }
                SvcState::Stopping if now - s.since > 0.45 => {
                    s.state = SvcState::Stopped;
                    s.pid = 0;
                    state_changed = true;
                    s.log.push(format!(
                        "[{}] info  {} service stopped",
                        clock_now(),
                        s.name
                    ));
                    events.push((LogLevel::Info, format!("{} service stopped", s.name)));
                    if s.restart_pending {
                        s.restart_pending = false;
                        restart_now.push(idx);
                    }
                }
                _ => {}
            }
            if s.log.len() > 300 {
                let drop = s.log.len() - 300;
                s.log.drain(0..drop);
            }
        }

        for (lvl, text) in events {
            self.add_app_log(lvl, &text);
        }

        // LB-03: Process ALL services that finished starting in this frame.
        for idx in started_now {
            if self.pending_open == Some(idx) {
                self.pending_open = None;
                self.finish_open(idx);
            }
        }

        // BL-09: Restart services that just reached Stopped.
        for idx in restart_now {
            self.start_service(idx);
        }

        if state_changed {
            self.save_settings();
        }

        // 3. Poll background port scan (PF-03).
        if let Some(rx) = self.port_scan_rx.take() {
            match rx.try_recv() {
                Ok(rows) => {
                    self.port_rows = rows;
                    self.ports_scanned = true;
                    self.add_app_log(LogLevel::Info, "Listened ports scanned on loopback");
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.port_scan_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.add_app_log(LogLevel::Error, "Port scan worker stopped unexpectedly");
                }
            }
        }

        // 4. Local-time Cron executor (BL-08 / Fase 3 #4).
        let now_min = now_secs() / 60;
        if now_min > self.last_cron_check_min {
            self.last_cron_check_min = now_min;
            let local_epoch = now_min * 60 + local_utc_offset_secs();
            let (_, month, day, hour, minute, dow) = split_time(local_epoch);
            let mut due: Vec<(String, String)> = Vec::new();
            for job in &mut self.cron {
                if !job.enabled || job.last_run_min == now_min {
                    continue;
                }
                if let Ok(spec) = CronSpec::parse(&job.expr) {
                    if spec.matches(minute, hour, day, month, dow) {
                        job.last_run_min = now_min;
                        due.push((job.name.clone(), job.command.clone()));
                    }
                }
            }
            for (name, cmd) in due {
                self.add_app_log(LogLevel::Info, &format!("Cron running '{}': {}", name, cmd));
                self.cron_runner.run(name, cmd);
            }
        }
        for outcome in self.cron_runner.poll() {
            match outcome.result {
                Ok(out) => {
                    if let Some(j) = self.cron.iter_mut().find(|j| j.name == outcome.job_name) {
                        j.last_error = None;
                    }
                    self.add_app_log(
                        LogLevel::Info,
                        &format!("Cron '{}' succeeded: {}", outcome.job_name, out),
                    );
                }
                Err(err) => {
                    if let Some(j) = self.cron.iter_mut().find(|j| j.name == outcome.job_name) {
                        j.last_error = Some(err.clone());
                    }
                    self.add_app_log(
                        LogLevel::Error,
                        &format!("Cron '{}' failed: {}", outcome.job_name, err),
                    );
                }
            }
        }

        // 5. AI Chat streaming response channel (SSE tokens + stats + Disconnected error).
        if let Some(rx) = self.chat_rx.take() {
            let mut keep_rx = true;
            loop {
                match rx.try_recv() {
                    Ok(crate::chat::ChatEvent::Token(tok)) => {
                        if !self.chat_streaming_started {
                            self.chat_streaming_started = true;
                            self.chat.push_back((false, tok, None));
                            while self.chat.len() > 200 {
                                self.chat.pop_front();
                            }
                        } else if let Some(last) = self.chat.back_mut() {
                            last.1.push_str(&tok);
                        }
                    }
                    Ok(crate::chat::ChatEvent::Done {
                        tokens,
                        elapsed_secs,
                    }) => {
                        let tps = if elapsed_secs > 0.01 {
                            tokens as f32 / elapsed_secs
                        } else {
                            0.0
                        };
                        let meta = format!(
                            "{}  ·  {} tokens  ·  {:.1}s  ·  {:.1} tk/s",
                            self.chat_model, tokens, elapsed_secs, tps
                        );
                        if self.chat_streaming_started {
                            if let Some(last) = self.chat.back_mut() {
                                last.2 = Some(meta);
                            }
                        } else {
                            self.chat.push_back((
                                false,
                                "(empty response)".to_string(),
                                Some(meta),
                            ));
                        }
                        self.chat_busy = false;
                        self.chat_streaming_started = false;
                        keep_rx = false;
                        self.add_app_log(LogLevel::Info, "The local model answered");
                        break;
                    }
                    Ok(crate::chat::ChatEvent::Err(problem)) => {
                        self.chat.push_back((
                            false,
                            format!("The model did not answer. {}", problem),
                            None,
                        ));
                        self.chat_busy = false;
                        self.chat_streaming_started = false;
                        keep_rx = false;
                        self.add_app_log(
                            LogLevel::Error,
                            &format!("Chat request failed: {}", problem),
                        );
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.chat_busy = false;
                        self.chat_streaming_started = false;
                        keep_rx = false;
                        self.chat.push_back((
                            false,
                            "Chat request ended unexpectedly (worker thread disconnected)."
                                .to_string(),
                            None,
                        ));
                        self.add_app_log(LogLevel::Error, "Chat worker thread disconnected");
                        break;
                    }
                }
            }
            if keep_rx {
                self.chat_rx = Some(rx);
            }
        }
        // 6. Poll background binary installer & model downloader events.
        let mut installed_any = false;
        let mut auto_start_ids: Vec<String> = Vec::new();
        for ev in self.installer.poll() {
            match ev {
                InstallEvent::Progress { svc_id, msg, pct } => {
                    let is_byte_tick = msg.contains(" MB — ");
                    self.install_status.insert(svc_id.clone(), (msg.clone(), pct));
                    if !is_byte_tick {
                        if let Some(s) = self.services.iter_mut().find(|s| s.id == svc_id) {
                            s.log.push(format!("[{}] info  {}", clock_now(), msg));
                        }
                        self.add_app_log(LogLevel::Info, &msg);
                    }
                }
                InstallEvent::Finished { svc_id, result } => {
                    self.installing.remove(&svc_id);
                    self.install_status.remove(&svc_id);
                    match result {
                        Ok(exe_path) => {
                            installed_any = true;
                            let mut svc_name = svc_id.clone();
                            if let Some(s) = self.services.iter_mut().find(|s| s.id == svc_id) {
                                svc_name = s.name.clone();
                                if let Some(v) = s.versions.get_mut(s.current) {
                                    v.installed = true;
                                }
                                bins::prepare_one(s);
                                s.log.push(format!(
                                    "[{}] info  Ready: {}",
                                    clock_now(),
                                    exe_path.display()
                                ));
                            }
                            self.add_app_log(
                                LogLevel::Info,
                                &format!(
                                    "Installed {} successfully ({})",
                                    svc_name,
                                    exe_path.display()
                                ),
                            );
                            if self.auto_start_after_install.remove(&svc_id) {
                                auto_start_ids.push(svc_id);
                            } else {
                                self.toast(&format!("{} installed and ready", svc_name));
                            }
                        }
                        Err(err) => {
                            self.auto_start_after_install.remove(&svc_id);
                            let mut svc_name = svc_id.clone();
                            if let Some(s) = self.services.iter_mut().find(|s| s.id == svc_id) {
                                svc_name = s.name.clone();
                                s.log.push(format!("[{}] error {}", clock_now(), err));
                            }
                            self.add_app_log(
                                LogLevel::Error,
                                &format!("Install {} failed: {}", svc_name, err),
                            );
                            self.toast(&format!("Install {} failed", svc_name));
                        }
                    }
                }
            }
        }
        if installed_any {
            self.bin_states = bins::scan(&self.services);
            self.bins_cached_at = self.now;
            self.save_settings();
        }
        for id in auto_start_ids {
            if let Some(idx) = self.services.iter().position(|s| s.id == id) {
                self.start_service(idx);
            }
        }

        // 7. Poll background site framework scaffolding (Laravel PHP / Laravel Rust / CodeIgniter 4).
        if let Some(rx) = self.scaffold_rx.take() {
            match rx.try_recv() {
                Ok(Ok(msg)) => {
                    self.add_app_log(LogLevel::Info, &msg);
                    self.toast(&msg);
                }
                Ok(Err(err)) => {
                    self.add_app_log(LogLevel::Error, &format!("Framework install failed: {}", err));
                    self.toast("Framework install failed (see Log)");
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.scaffold_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
            }
        }

        // 9. Poll native Explorer folder browse dialog result.
        if let Some(rx) = self.browse_rx.take() {
            match rx.try_recv() {
                Ok(Some(folder)) => {
                    self.site_draft.root = folder;
                }
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.browse_rx = Some(rx);
                }
            }
        }

        // 10. Poll GitHub release update detector & background downloader.
        for ev in self.updater.poll() {
            match ev {
                crate::infra::updater::UpdateEvent::Available(info) => {
                    self.updater.checking = false;
                    self.add_app_log(
                        LogLevel::Info,
                        &format!(
                            "Update available on GitHub: v{} (current v{})",
                            info.version,
                            crate::infra::updater::CURRENT_VERSION
                        ),
                    );
                    self.updater.available = Some(info);
                    self.updater.prompt_open = true;
                }
                crate::infra::updater::UpdateEvent::UpToDate => {
                    self.updater.checking = false;
                    if self.updater.manual_check {
                        self.toast(&format!(
                            "RustEnv v{} is already up to date",
                            crate::infra::updater::CURRENT_VERSION
                        ));
                    }
                    self.updater.manual_check = false;
                }
                crate::infra::updater::UpdateEvent::CheckFailed(err) => {
                    self.updater.checking = false;
                    if self.updater.manual_check {
                        self.toast(&format!("Update check: {}", err));
                    }
                    self.updater.manual_check = false;
                }
                crate::infra::updater::UpdateEvent::DownloadFinished(res) => {
                    self.updater.downloading = false;
                    match res {
                        Ok(path) => {
                            let ver = self
                                .updater
                                .available
                                .as_ref()
                                .map(|i| i.version.clone())
                                .unwrap_or_else(|| "new".to_string());
                            self.updater.downloaded_path = Some(path.clone());
                            self.add_app_log(
                                LogLevel::Info,
                                &format!(
                                    "Update v{} downloaded to {}",
                                    ver,
                                    path.display()
                                ),
                            );
                            self.toast(&format!(
                                "Update v{} ready — click Install in the top bar",
                                ver
                            ));
                        }
                        Err(err) => {
                            self.add_app_log(LogLevel::Error, &err);
                            self.toast(&err);
                        }
                    }
                }
            }
        }

        // 11. Poll background FlyEnv folder migration worker.
        if let Some(rx) = self.flyenv_rx.take() {
            match rx.try_recv() {
                Ok(Ok(summary)) => {
                    self.flyenv_busy = false;
                    self.add_app_log(LogLevel::Info, &summary);
                    self.toast(&summary);
                }
                Ok(Err(err)) => {
                    self.flyenv_busy = false;
                    self.add_app_log(LogLevel::Error, &err);
                    self.toast(&err);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.flyenv_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.flyenv_busy = false;
                }
            }
        }

        // 12. Poll native Explorer file picker for per-service custom binary path.
        if let Some(rx) = self.svc_bin_browse_rx.take() {
            match rx.try_recv() {
                Ok((svc_id, Some(file_path))) => {
                    bins::set_custom_path(&svc_id, Some(std::path::PathBuf::from(&file_path)));
                    self.svc_bin_draft = file_path.clone();
                    self.svc_bin_for = Some(svc_id.clone());
                    self.bin_states = bins::scan(&self.services);
                    self.bins_cached_at = self.now;
                    self.save_settings();
                    self.toast(&format!("Binary path updated: {}", file_path));
                }
                Ok((_, None)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.svc_bin_browse_rx = Some(rx);
                }
            }
        }

        // 13. Poll background Auto Config worker for Sites.
        if let Some(rx) = self.auto_cfg_rx.take() {
            match rx.try_recv() {
                Ok(Ok(res)) => {
                    self.auto_cfg_busy = None;
                    if res.site_idx < self.sites.len() {
                        self.sites[res.site_idx] = res.updated;
                        self.save_settings();
                        self.reload_nginx_if_running();
                    }
                    self.add_app_log(LogLevel::Info, &res.summary);
                    self.toast(&res.summary);
                }
                Ok(Err(err)) => {
                    self.auto_cfg_busy = None;
                    let msg = format!("Auto Config failed: {}", err);
                    self.add_app_log(LogLevel::Error, &msg);
                    self.toast(&msg);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.auto_cfg_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.auto_cfg_busy = None;
                }
            }
        }

        // 14. Poll background Flutter SDK scanner and Command Center output.
        if let Some(rx) = self.flutter_scan_rx.take() {
            match rx.try_recv() {
                Ok(info) => {
                    self.flutter_info = info;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.flutter_scan_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
            }
        }
        if let Some(rx) = self.flutter_cmd_rx.take() {
            match rx.try_recv() {
                Ok(out) => {
                    self.flutter_cmd_busy = false;
                    let was_fix = out.contains("=== Auto-Fix complete");
                    self.flutter_console = out;
                    if was_fix {
                        self.flutter_env_loaded = false;
                        if let Some(fl) = self.services.iter().find(|s| s.id == "flutter").cloned() {
                            self.trigger_flutter_scan(&fl);
                        }
                        self.toast_with(
                            crate::app::ToastKind::Success,
                            "Flutter SDK, Dart, Channel & ADB auto-fix selesai",
                        );
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.flutter_cmd_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.flutter_cmd_busy = false;
                }
            }
        }

        // 15. Poll native Explorer folder picker for Flutter Environment variables.
        if let Some(rx) = self.flutter_env_browse_rx.take() {
            match rx.try_recv() {
                Ok((env_idx, Some(folder))) if env_idx < 4 => {
                    self.flutter_env_draft[env_idx] = folder;
                }
                Ok(_) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.flutter_env_browse_rx = Some(rx);
                }
            }
        }

        // 16. Poll background Clear Cache worker.
        if let Some(rx) = self.cache_clear_rx.take() {
            match rx.try_recv() {
                Ok(sum) => {
                    self.cache_clearing = false;
                    let freed = crate::infra::cache::format_bytes(sum.freed_bytes);
                    let msg = if self.setup_lang == 1 {
                        format!(
                            "Clear Cache selesai: {} dibebaskan ({} file, {} folder)",
                            freed, sum.files_removed, sum.dirs_removed
                        )
                    } else {
                        format!(
                            "Cache cleared: {} freed ({} files, {} folders)",
                            freed, sum.files_removed, sum.dirs_removed
                        )
                    };
                    self.add_app_log(LogLevel::Info, &msg);
                    self.toast_with(crate::app::ToastKind::Success, &msg);
                    self.last_cache_summary = Some(sum);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.cache_clear_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.cache_clearing = false;
                }
            }
        }
        // 17. Poll background AI model download progress (llama.cpp GGUF / ollama pull).
        while let Ok(ev) = self.model_pull_rx.try_recv() {
            if let Some(svc) = self.services.iter_mut().find(|s| s.id == ev.svc_id) {
                if let Some(m) = svc
                    .models
                    .iter_mut()
                    .find(|m| m.name.eq_ignore_ascii_case(&ev.model_name))
                {
                    m.progress = ev.progress;
                    if let Some(ref res) = ev.done {
                        m.pulling = false;
                        match res {
                            Ok(msg) => {
                                m.installed = true;
                                m.progress = 1.0;
                                svc.log.push(format!("[{}] info  {}", clock_now(), msg));
                            }
                            Err(err) => {
                                m.installed = false;
                                m.progress = 0.0;
                                svc.log.push(format!("[{}] error {}", clock_now(), err));
                            }
                        }
                    }
                }
            }
            if let Some(res) = ev.done {
                match res {
                    Ok(msg) => {
                        self.add_app_log(LogLevel::Info, &msg);
                        self.toast_with(crate::app::ToastKind::Success, &msg);
                        self.sync_models_from_disk();
                    }
                    Err(err) => {
                        self.add_app_log(LogLevel::Error, &err);
                        self.toast_with(crate::app::ToastKind::Error, &err);
                    }
                }
            }
        }
    }
}
