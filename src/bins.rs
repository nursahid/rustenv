// Every managed service keeps its own folder under the project's `data/` directory:
// `<bins_dir>/<id>/bin/<exe>`, beside its config file and logs.
//
// Resolution is strictly local to RustEnv's configured binaries folder — never
// reading from external folders like FlyEnv or system PATH — so the packaged
// app and Inno Setup installer remain completely self-contained.

use crate::model::{Service, SvcLink};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The program file itself is in `<bins_dir>/<id>/bin/`.
    Ready,
    /// The folder and the launcher are there; the program is not.
    Launcher,
    /// Neither the folder nor the program.
    Missing,
    /// A page of the panel (AI Chat), which has no program at all.
    Page,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Ready => "ready",
            State::Launcher => "launcher only",
            State::Missing => "missing",
            State::Page => "no binary",
        }
    }
}

fn dir_of(s: &Service) -> PathBuf {
    Path::new(&s.bin_path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn exe_name(s: &Service) -> String {
    if !s.exe.is_empty() {
        return s.exe.clone();
    }
    let stem = Path::new(&s.bin_path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| s.id.clone());
    if cfg!(windows) && !stem.contains('.') {
        format!("{}.exe", stem)
    } else {
        stem
    }
}

fn launcher(s: &Service) -> PathBuf {
    dir_of(s).join(format!("start-{}.cmd", s.id))
}

/// Resolve the executable strictly inside RustEnv's own `<bins_dir>/<id>/bin/` folder.
pub fn resolve_program(s: &Service) -> Option<PathBuf> {
    if s.link != SvcLink::Detail {
        return None;
    }
    let local = dir_of(s).join(exe_name(s));
    if local.is_file() {
        Some(local)
    } else {
        None
    }
}

/// What sits in this service's bin folder right now.
pub fn state(s: &Service) -> State {
    if s.link != SvcLink::Detail {
        return State::Page;
    }
    if resolve_program(s).is_some() {
        return State::Ready;
    }
    if launcher(s).is_file() {
        return State::Launcher;
    }
    State::Missing
}

/// The folder this service's program belongs in.
pub fn folder(s: &Service) -> PathBuf {
    dir_of(s)
}

/// The file name the program must have inside that folder.
pub fn program_name(s: &Service) -> String {
    exe_name(s)
}

/// Full path to the service executable inside its bin folder.
pub fn program_path(s: &Service) -> PathBuf {
    dir_of(s).join(exe_name(s))
}

/// The launcher the panel leaves in the bin folder.
pub fn launcher_text(s: &Service) -> String {
    format!(
        "@echo off\r\nrem RustEnv launcher for {name}\r\nrem Put the {name} program in this folder as {exe}, then run this file.\r\nsetlocal\r\nchcp 65001 >NUL\r\n\"%~dp0{exe}\" %*\r\n",
        name = s.name,
        exe = exe_name(s)
    )
}

/// Ensure a single service has its bin folder and an up-to-date launcher.
pub fn prepare_one(s: &Service) -> bool {
    if s.link != SvcLink::Detail {
        return false;
    }
    let dir = dir_of(s);
    let _ = std::fs::create_dir_all(&dir);
    let f = launcher(s);
    let expected = launcher_text(s);
    let needs_write = match std::fs::read_to_string(&f) {
        Ok(existing) => existing != expected,
        Err(_) => true,
    };
    if needs_write {
        std::fs::write(&f, expected).is_ok()
    } else {
        false
    }
}

/// Make sure every service has its bin folder and an up-to-date launcher in it.
pub fn prepare(services: &[Service]) -> (usize, usize) {
    let mut folders = 0;
    let mut written = 0;
    for s in services {
        if s.link != SvcLink::Detail {
            continue;
        }
        let dir = dir_of(s);
        if std::fs::create_dir_all(&dir).is_ok() {
            folders += 1;
        }
        if prepare_one(s) {
            written += 1;
        }
    }
    (folders, written)
}

/// The four counts the Tools page shows.
pub fn tally(states: &[State]) -> (usize, usize, usize, usize) {
    let mut ready = 0;
    let mut launcher_only = 0;
    let mut missing = 0;
    let mut pages = 0;
    for st in states {
        match st {
            State::Ready => ready += 1,
            State::Launcher => launcher_only += 1,
            State::Missing => missing += 1,
            State::Page => pages += 1,
        }
    }
    (ready, launcher_only, missing, pages)
}

pub fn scan(services: &[Service]) -> Vec<State> {
    services.iter().map(state).collect()
}
