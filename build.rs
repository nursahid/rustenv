// Picks one UI font for the app and copies it into the build folder so it can
// be compiled into the executable with include_bytes!.
//
// Search order: a font the person drops into app/assets/fonts, OpenSans where
// Windows keeps installed fonts, the humanist sans that ships beside this
// project, and finally the system UI font. If nothing is found the app keeps
// egui's built-in font, so the build never fails over a font.

use std::path::PathBuf;

fn main() {
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_else(|_| ".".to_string()));
    let man = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string()));

    let mut wanted: Vec<PathBuf> = Vec::new();

    // 1. a font the person put next to the code
    wanted.push(man.join("assets").join("fonts").join("OpenSans-Regular.ttf"));
    wanted.push(man.join("assets").join("OpenSans-Regular.ttf"));

    // 2. OpenSans where Windows installs fonts for the current user and for all
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        wanted.push(
            PathBuf::from(&local)
                .join("Microsoft")
                .join("Windows")
                .join("Fonts")
                .join("OpenSans-Regular.ttf"),
        );
    }
    if let Ok(win) = std::env::var("WINDIR") {
        wanted.push(PathBuf::from(&win).join("Fonts").join("OpenSans-Regular.ttf"));
    }

    // 3. the humanist sans kept beside this project, as a stand-in
    wanted.push(PathBuf::from(
        "F:/rust-testing/rustmin-server/crates/slopp/assets/fonts/IBMPlexSans-Regular.ttf",
    ));

    // 4. the font Windows itself draws its menus with
    if let Ok(win) = std::env::var("WINDIR") {
        wanted.push(PathBuf::from(&win).join("Fonts").join("segoeui.ttf"));
    }

    let mut picked: Option<(PathBuf, Vec<u8>)> = None;
    for candidate in &wanted {
        if let Ok(bytes) = std::fs::read(candidate) {
            if bytes.len() > 2048 {
                picked = Some((candidate.clone(), bytes));
                break;
            }
        }
    }

    let target = out.join("ui-font.ttf");
    match picked {
        Some((path, bytes)) => {
            if let Err(e) = std::fs::write(&target, &bytes) {
                println!("cargo:warning=rustenv: could not store the UI font ({e})");
            }
            println!(
                "cargo:warning=rustenv: UI font embedded from {} ({} bytes)",
                path.display(),
                bytes.len()
            );
        }
        None => {
            let _ = std::fs::write(&target, b"");
            println!("cargo:warning=rustenv: no UI font found, the built-in one is used");
        }
    }

    println!("cargo:rerun-if-changed=build.rs");

    // The window icon: paint the same drawing the app's own favicon holds onto
    // the executable, so the file shows a picture in Explorer instead of the
    // blank default Windows program icon. Windows reads a program's pictures
    // from its resources, so a two-line resource script is written here and
    // handed to the Windows SDK's resource compiler, whose output the linker
    // folds into the program. No crate is added and nothing goes online.
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os == "windows" {
        let ico = man.join("assets").join("brand").join("favicon.ico");
        println!("cargo:rerun-if-changed={}", ico.display());
        if !ico.is_file() {
            println!("cargo:warning=rustenv: no favicon.ico, the program gets the default icon");
            return;
        }
        match find_rc() {
            Some(rc) => {
                let script = out.join("window-icon.rc");
                let text = format!(
                    "1 ICON \"{}\"\n",
                    ico.display().to_string().replace('\\', "\\\\")
                );
                let res = out.join("window-icon.res");
                if let Err(e) = std::fs::write(&script, text.as_bytes()) {
                    println!("cargo:warning=rustenv: could not write the icon script ({e})");
                    return;
                }
                let _ = std::fs::remove_file(&res);
                let run = std::process::Command::new(&rc)
                    .arg("/nologo")
                    .arg("/fo")
                    .arg(&res)
                    .arg(&script)
                    .output();
                match run {
                    Ok(o) if o.status.success() && res.is_file() => {
                        println!("cargo:rustc-link-arg-bins={}", res.display());
                        println!(
                            "cargo:warning=rustenv: executable icon taken from {} through {}",
                            ico.display(),
                            rc.display()
                        );
                    }
                    Ok(o) => println!(
                        "cargo:warning=rustenv: the icon was not made ({})",
                        String::from_utf8_lossy(&o.stderr).trim().replace('\n', " ")
                    ),
                    Err(e) => println!("cargo:warning=rustenv: could not run the resource compiler ({e})"),
                }
            }
            None => println!(
                "cargo:warning=rustenv: no Windows resource compiler found, so the program keeps the default icon"
            ),
        }
    }
}

/// Find the Windows SDK's resource compiler. It sits under the Windows Kits
/// folder in a folder named after the SDK version, so every version is tried
/// and the newest wins; a copy on PATH is used first when there is one.
fn find_rc() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    for root in ["PROGRAMFILES(X86)", "PROGRAMFILES", "ProgramFiles(x86)"] {
        if let Ok(base) = std::env::var(root) {
            let bin = PathBuf::from(base).join("Windows Kits").join("10").join("bin");
            let mut versions: Vec<PathBuf> = Vec::new();
            if let Ok(entries) = std::fs::read_dir(&bin) {
                for entry in entries.flatten() {
                    let dir = entry.path();
                    if dir.is_dir() && dir.join("x64").join("rc.exe").is_file() {
                        versions.push(dir);
                    }
                }
            }
            versions.sort();
            versions.reverse();
            for v in versions {
                candidates.push(v.join("x64").join("rc.exe"));
            }
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let exe = dir.join("rc.exe");
            if exe.is_file() {
                candidates.push(exe);
            }
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}
