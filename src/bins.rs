// Every managed service keeps its own folder under `data/`: a `bin` folder for
// the program, beside the config file and the logs. On start the panel makes
// sure that folder exists and leaves a launcher in it, the way the original
// keeps a `start-<id>.cmd` beside each program.
//
// A folder and a launcher are not a program. So the panel counts three states
// apart and never calls a launcher an installed binary.

use crate::model::{Service, SvcLink};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The program file itself is in the bin folder.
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
    let stem = Path::new(&s.bin_path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| s.id.clone());
    if cfg!(windows) {
        format!("{}.exe", stem)
    } else {
        stem
    }
}

fn launcher(s: &Service) -> PathBuf {
    dir_of(s).join(format!("start-{}.cmd", s.id))
}

/// What sits in this service's bin folder right now.
pub fn state(s: &Service) -> State {
    if s.link != SvcLink::Detail {
        return State::Page;
    }
    let dir = dir_of(s);
    if dir.join(exe_name(s)).is_file() || dir.join(&s.id).is_file() {
        return State::Ready;
    }
    if launcher(s).is_file() {
        return State::Launcher;
    }
    State::Missing
}

/// The folder this service's program belongs in. The install step shows this
/// path and can open it, so a person can put the real program there.
pub fn folder(s: &Service) -> PathBuf {
    dir_of(s)
}

/// The file name the program must have inside that folder.
pub fn program_name(s: &Service) -> String {
    exe_name(s)
}

/// The launcher the panel leaves in the bin folder. It runs the program that
/// belongs beside it, so dropping the real file in makes it work.
pub fn launcher_text(s: &Service) -> String {
    format!(
        "@echo off\r\nrem RustEnv launcher for {name}\r\nrem Put the {name} program in this folder as {exe}, then run this file.\r\nsetlocal\r\nchcp 65001 >NUL\r\n\"%~dp0{exe}\" %*\r\n",
        name = s.name,
        exe = exe_name(s)
    )
}

/// Make sure every service has its bin folder and a launcher in it. Writes
/// only what is missing, so calling it on every start changes nothing after
/// the first one. Returns (folders made or already there, launchers written).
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
        let f = launcher(s);
        if !f.is_file() && std::fs::write(&f, launcher_text(s)).is_ok() {
            written += 1;
        }
    }
    (folders, written)
}

/// The three counts the Tools page shows.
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
