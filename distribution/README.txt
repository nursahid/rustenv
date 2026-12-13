RustEnv 0.1.0 — the installer
=============================

RustEnv-Setup-0.1.0.exe  is the installer. It has never been run by the person
who built it, and it is not signed, so Windows will ask for confirmation and may
show "unknown publisher" before it starts.

What it does: copies the program into the current user's own program folder
(%LOCALAPPDATA%\Programs\RustEnv), adds a Start-menu entry, offers an optional
desktop shortcut, and does not ask for an administrator password. It is a
per-user install because the panel keeps its settings and its data folder beside
the program, and "Program Files" cannot be written without administrator rights.

The "Web stack" startup group
-----------------------------
The panel opens with a group named Web stack holding Nginx, PHP (8.4), MySQL and
Rust, newest version of each, which one button starts together.

The installer also creates data\nginx\bin, data\php\bin, data\mysql\bin and
data\rust\bin inside the program folder, and copies whatever those folders hold.
What they hold today is the one-line launcher the panel writes itself
(start-nginx.cmd and the like), not the programs.

Be clear about this: no nginx.exe, php.exe, mysqld.exe or cargo.exe is bundled.
This machine never downloaded them, so there was nothing to bundle, and the
installer ships no invented stand-ins. Put the real program in its bin folder and
the panel reports that service as Ready; until then it says Missing, and the
launcher is there waiting for it.

How to build it again
---------------------
From the app folder, three steps:

    cargo build --release
    "C:\Program Files\Inno Setup 7\ISCC.exe" RustEnv.iss

The first step rebuilds the program (and stamps the app's own favicon onto it).
The second writes a fresh installer into this folder. The script is RustEnv.iss,
one level up.
