# RustEnv — how this rebuild works

This file explains, in plain words, what the program in this folder does and how each part of it
works. Numbers in it either come from reading the original FlyEnv (named where that is so) or are
this rebuild's own choices; where something is a guess, it says so. Every number also lives in
`mechanics.json`, one entry per name.

---

## 1. What this is

RustEnv is a panel that manages local development services — web servers, databases, language
runtimes, local AI models — from one window: a list on the left, a page for the chosen service on the
right, and a Start / Stop button per service. It is a clean-room rebuild of **FlyEnv**, written in
Rust with the egui toolkit (eframe), with no crates added beyond the ones the window already needs.

What the original turned out to be matters for what "rebuild" means here, and is section 22.

## 2. Building and running it

```
cargo build              # debug program
cargo build --release    # the program the installer ships
cargo test               # the tests that run without a window
```

The built program takes these flags, which exist so a picture and a sentence can be produced without
anyone clicking:

| flag | what it does |
| --- | --- |
| `--screenshot <file>` | draws one frame, writes it to that PNG, prints the layout line, exits |
| `--page <name>` | opens a page: `home`, `console`, `sites`, `tools`, `settings` (or `setup`), `ports`, `cron`, `applog`, `chat`, `admin` |
| `--svc <id>` | opens the page of one service (e.g. `--svc n8n`) |
| `--activate <id>` | starts that service and lets the start animation finish before the shot |
| `--gui <id>` | opens a service's page **with its install step showing** (ask #15) |

Every screenshot run ends by printing one line, which is the machine-readable check that the window
fits:

```
layout: content 1280x820 inside 1280x820
```

## 3. The window, and why that line exists

The window is **1280 x 820** logical pixels. The line above reports how much the app actually drew,
and must never be taller than the window: when it read `1280x822 inside 1280x820` the sidebar was
overflowing by two pixels and its last row was being clipped (that is exactly the complaint that
started the ask-#13 change).

Two things make the number repeatable: the frame is drawn once, with fixed content, and nothing in it
depends on the clock, on a random number, or on how long a machine took. Memory is shown to the nearest
half gigabyte and uptime in whole hours for the same reason — a screenshot taken twice should be the
same picture twice.

## 4. The sidebar

A 276 px column, top to bottom:

* the product mark (gradient tile, "RustEnv", version);
* the group list — **15 groups** (`Group::ALL` in `src/model.rs`: Web Server, Database Server, Language & Runtime, Cache & Message Queue, Search Engine, DNS Server, FTP Server, Email Server, Object Storage, Network Tunnel, Service Governance, Container Runtime, AI Coding, AI, Other) — each a header with a count, then that group's services as rows;
* two rows that are menus, not services: **Tools** and **Settings**, Settings last.

The service list scrolls inside a fixed height that subtracts a **124 px** reserve, which is the room
the Tools and Settings block needs (it used to subtract 190 px for two full-width buttons as well, and
was about five pixels short; ask #13 removed the buttons and the reserve shrank).

There are **no** full-width "Start all services" / "Stop all" buttons any more. Both actions still
exist: the small start/stop buttons on the SERVICES header of the Console page, and a startup group on
Home starts a named set in one go.

Rows are 40 px tall, labels 16 px, the icon tile 24 px, group headers 26 px with 13.5 px labels.

## 5. The catalogue: 47 services

Each service is a record in `src/model.rs` built by `svc(...)`: id, name, group, glyph, accent colour,
one or two ports, a list of versions, and a link saying what its detail page can do (`SvcLink::Detail`,
`SvcLink::Chat`, or a page). Groups hold: AI **5** (Ollama, llama.cpp, n8n, Hermes, OpenClaw);
Language & Runtime **12**; then the database, server and search groups; Other holds Git and AI Chat.
Tools and Settings are **not** services any more (ask #8).

Versions are data: a service simply lists strings like `8.4.0`, and the first is the newest and the one
shown and "installed" by default. The panel never verifies a version string against a real program,
because none is downloaded (section 7).

## 6. Ports

A service's card names its port, and every non-zero port in `default_services()` is **unique** (enforced by unit test `all_nonzero_service_ports_are_unique`). Ports: Nginx **80**, Apache **8081**, Caddy **8082**, FrankenPHP **8083**, PHP **9001**, MinIO **9000**, MySQL **3306**, MariaDB **3307**, PostgreSQL **5432**, Redis **6379**, Ollama **11434**, llama.cpp **8080**, n8n **5678**, OpenClaw **18789**, Flutter **8181**, MailPit **1025**. Toolchains without a fixed server port (Node, Python, Go, Java, Rust, Ruby, Deno, Bun, .NET, Gradle, Git, Hermes) use **0** so the card reads "no port".

## 7. Real process execution & honest binary states

Pressing Start only launches a service when its real executable (`Service::exe`, e.g. `mysqld.exe`, `nginx.exe`, `php-cgi.exe`, `llama-server.exe`) exists in `<exe_dir>/data/<id>/bin/`. If the binary is missing, the panel refuses to fake a Running state and logs a clear warning. When present, `src/infra/process.rs` spawns the real child process, captures stdout/stderr to `data/<id>/logs/<id>.log`, tracks its real OS PID, and polls `try_wait()` so unexpected exits immediately return the service to `Stopped`.

| state | meaning |
| --- | --- |
| `Ready` | the real program file (`Service::exe`) is in `data/<id>/bin/` |
| `Launcher` | the folder and `start-<id>.cmd` are there, the program is not |
| `Missing` | neither |
| `Page` | a page of the panel (AI Chat) that has no program at all |

Launchers are created lazily on first start of a service (or all at once via **Tools → Prepare every bin folder**). **Nothing is ever downloaded.**

## 8. Start, stop, and Console

Start and Stop animate briefly (~550 ms / ~450 ms) around real process spawn/termination. Restart cleanly stops the process first (`restart_pending`) and starts it again once it reaches `Stopped`. The Console's **Running** tab shows services currently in `SvcState::Running`; loopback port probing runs on a background thread (`Act::Scan`) so the UI never blocks.

## 9. Home

Opens first. A four-card strip, then eight summary rows read from the operating system on every frame:
Windows version, processor, cores, RAM installed, RAM in use, uptime, machine name, user. RAM to the
nearest half gigabyte, uptime in whole hours (determinism, section 3). The four Windows calls
(`GlobalMemoryStatusEx`, `GetTickCount64`, `RtlGetVersion`, environment variables) are declared by hand
so no crate is added.

Below that, **Startup Groups**: named lists of service ids that start together. Three are seeded —
Web stack (nginx, php, mysql, rust), Data & cache, Local AI — and any of them can be created, edited,
removed, or started in one click. They are saved in `settings.ini` as `group=<name>|<ids>` lines. This
is this rebuild's own design; a search of the original found no "Startup Groups" string in it.

## 10. Console

Two tabs: **Services** and **Running**. Under either tab the cards are grouped under the sidebar's own
group headings with a count each, so the Console reads like the sidebar and no card is orphaned.

## 11. Sites

A list of local sites (domain, root folder, port, web server, SSL). Adding or toggling a site writes/removes its virtual host `.conf` file under `data/<server>/vhost/<domain>.conf`. RustEnv never silently edits the OS `hosts` file without administrator rights; the UI states this explicitly.

## 12. AI Chat

A chat page for a local model server with a **Provider & Model selector** in the header and **full multi-turn conversation history** (`messages` array) sent via `POST /v1/chat/completions`. Chunked responses are decoded on raw bytes (`&[u8]`) so split multi-byte UTF-8 sequences never panic, HTTP non-2xx statuses are surfaced cleanly, `null` content never steals adjacent JSON keys, and UTF-16 surrogate pairs decode properly.

## 13. Admin (database pages)

MySQL, MariaDB and PostgreSQL tabs: connect form, database tree, SQL editor, paged result grid
(**6 rows** a page) and CSV export. MySQL and MariaDB only open while their service runs, and the
ports are the ones in section 6. No database driver crate was added, so these pages are the shape and
the flow of the reference projects (`DataBaseManager`, `rs-postgres`), not a working client.

## 14. Settings, and where things are kept

Six tabs. Language is English or Indonesian, and the choice is remembered. Settings live in
`%APPDATA%\RustEnv\settings.ini` — plain `key=value` lines, written when something changes:

* `lang`, `light` (also reads `theme=light|dark`), `title_color=0..5`, `setup_root`, `proxy_host`, `proxy_port`, `autostart`, `chat_provider`, `chat_model`, `last_running`;
* the model folders (`models_ollama`, `models_llamacpp`), startup groups (`group=`), sites (`site=`), cron jobs (`cron=`), and per-service chosen/marked versions (`svc_ver=`).

About and Donate sit at the end; the two donation accounts are the person's own and are not read from
anywhere.

## 15. Dialogs, and the title ink

All dialogs (Startup Group picker, models folder picker, Add site, New job, and now the install step of
ask #15) are drawn the same way: `egui::Window` with `.title_bar(false)` and their own 30 px header, so
the title is painted in an ink the person chooses rather than the theme's body colour.

The choice is one of six — Terang/Bright, Aksen/Accent, Kuning/Amber, Biru/Sky, Ungu/Violet,
Merah/Rose — each with a bright value for the dark room and a deep one for the light room, offered as
clickable chips in Settings → Setting → Appearance and saved as `title_color`. Bright in dark mode
follows the palette's own text colour, so the shipped default still tracks a theme change.

Two things make the title crisp rather than smeared: it is drawn with `Align2::LEFT_CENTER` at rounded
whole-pixel coordinates (sub-pixel text is what smears a glyph across two pixel rows), and each of the
twelve ink/palette pairs keeps a brightness gap above 60 from the panel behind it — a unit test asserts
that for all of them. This is reasoned from placement and contrast: no picture of a dialog has been
examined.

## 16. Type, shapes and colour

One SIL OFL 1.1 UI face is bundled inside the repo at `assets/fonts/IBMPlexSans-Regular.ttf` (200 500 bytes). Drop `assets/fonts/OpenSans-Regular.ttf` in and `build.rs` prefers it. No external machine paths or proprietary Windows fonts (`segoeui.ttf`) are ever embedded.

Sizes: 12.5 / 14 / 16 / 18 / 21 / 26 px for xs…2xl; spacing unit 4 px; radii 8 and 12 px; buttons 32 px;
top bar 66 px; sidebar 276 px; 15 drawn icons. Scroll bars are a solid 11 px strip with a 30 px minimum
handle, never an overlay that covers content.

## 17. Brand, and the icon on the program

The mark is a rounded tile with a gradient from `#7c6cff` to `#442cc4` and a corner radius of 0.3 of
the side. `assets/brand/` holds it at several sizes: logo 512 px, app icon 256 px, favicon 32 px, and
two `.ico` files with 16/32/48/64/128/256-pixel pictures.

`build.rs` stamps the app's own favicon onto the Windows program: it writes a one-line `.rc` script and
runs the Windows SDK resource compiler (`rc.exe` 10.0.26100.0 x64), adding its `.res` with
`cargo:rustc-link-arg-bins`. No crate was added for this; a hand-written `.res` was tried first and the
linker rejected it. With no resource compiler on the machine the build only warns and the program keeps
the default icon. The program carries no version-info resource, so Explorer's Properties sheet shows no
version text.

## 18. The Tools page, and the seven text helpers

Every Tools card is drawn by one routine and every badge by one fixed-height chip (15 px), with a fixed
tile height of 140 px so a row ends on one line. The page also offers seven helpers that only transform
a string — no network, no program started, the same input always giving the same output:

1. a value decoder (Base64 encode/decode with strict padding checks, URL percent-encoding/decoding);
2. an HTML extractor (comments, title & meta, attribute counts);
3. a URL list cleaner (deduplicate, strip fragments & tracking params, extract hosts including IPv6);
4. a host builder (subdomains / URLs under a base domain);
5. a digest (SHA-256 of whole text or per line);
6. a token reader (the three parts of a JWT);
7. a secret scan (keys, tokens and passwords with proportional masking).

Four of them mirror the tools in the reference folder `awesome-rust-tools` / `hacks` the person
pointed at — `b64d`, `html-comments`/`htmlattribs`, `comb`/`waybackurls`, `httprobe` — but only the
text side of those jobs: this page sends no request and probes no host. The For-binaries half of the
page lists each service's `data/<id>/bin` folder and reports Ready / Launcher / Missing / Page apart,
so "installed" is never claimed for a service whose real program is absent (section 7). Eight unit
tests cover the helpers.

## 19. The installer

`RustEnv.iss` wraps the release program into one setup program with Inno Setup 7, compiled by its
`ISCC.exe` into `distribution\RustEnv-Setup-0.1.0.exe`.

* Per-user install into `{localappdata}\Programs\RustEnv`, `PrivilegesRequired=lowest`, so **no
  administrator prompt**; its manifest asks for `asInvoker`.
* Start-menu entry, optional desktop shortcut, x64 only, English screens (this Inno Setup ships no
  Indonesian translation).
* Icon: the setup program's `MAINICON` group carries 16, 32, 48, 64, 128 and 256-pixel pictures from
  `assets/brand/icon.ico`; version text "RustEnv" 0.1.0.
* It also creates `data\nginx\bin`, `data\php\bin`, `data\mysql\bin` and `data\rust\bin` and copies
  whatever those folders hold, with `skipifsourcedoesntexist` so the compile cannot fail where one is
  missing. Today they hold the panel's own launchers, not programs (section 7).
* `distribution\README.txt` says all of the above, including that no service program is bundled.

Current build: **4 015 925 bytes**, SHA-256 `8b405f4d…` (see `mechanics.json` for the full digest and
the earlier sizes). It has **never been run**, and it is **unsigned**, so its screens and the installed
copy are unconfirmed.

## 20. Tests and screenshots as evidence

`cargo test` currently passes **15** tests with zero failures. They cover the pure things that can be
checked without a window: the port probe (a bound loopback port answers, a closed one does not, port 0
is never a page), the digest of `""` and `"abc"`, Base64 round trip, percent-coding, JWT splitting,
hostname and URL cleaning, the secret scan, that the seeded service ids exist, that a saved old Web
stack gains `rust`, that PHP starts at 8.4.0, and that all six title inks keep their contrast on both
palettes.

Screenshot runs are the other half: they prove the app draws and that the layout line stays at
1280x820 for Home, Console, Sites, Tools, Settings, a service page, and the new install step. What
neither proves is that a hand on a mouse works: **no dialog has ever been opened by a real click.**

## 21. Known limits (kept honest)

* Nothing is downloaded. "Install" in a version list is bookkeeping; a service becomes `Ready` only
  when the real program is in its `data/<id>/bin` folder.
* Start and Stop animate; they run no process. The port probe is real; whether a service would answer
  on its port has never been observed (nothing is installed here).
* Several ports are estimates, and marked `estimated` in `mechanics.json`.
* No picture has been examined by these tools, so every claim about how something *looks* is reasoned
  from code and from the layout line.
* The installer has never been run and is unsigned.
* The database pages and the chat page are shapes and flows, with no driver and no HTTP crate.

## 22. What the original is (and what that meant for this rebuild)

**FlyEnv.exe** is a 210 981 144-byte stripped Electron host — 48 580 functions, 202 860 strings, 1 260
imports from 57 libraries — and it contains none of the panel's content: searching its data sections
finds 0 strings for "FlyEnv", 0 for "nginx", and its only two hits for "3306" are certificate dates.
The only product-specific routine found (at `0x140401b10`) is an app search-path builder that decides
which folder to load `app.asar` from. The screens and logic live in `resources/app.asar`
(24 161 entries), where `dist/electron/fork-chunks/` holds **one JavaScript bundle per managed
service** — Nginx, Node, Ollama, PostgreSQL, MySQL, Podman and about twenty more, plus OpenClaw and
OpenCode.

So the original is a thin shell plus one self-contained module per service, and each module owns its own
port default, config template, pid and log paths, start command and start-wait loop. Two of those
modules were read closely, and their numbers are in `mechanics.json`:

* **MySQL** — port 3306, socket `/tmp/mysql.sock`, config `my-<major>.<minor>.cnf`, logs `error.log`
  and `slow.log`, a generated `[mysqld]` block binding 127.0.0.1 with `sql-mode=NO_ENGINE_SUBSTITUTION`,
  a root password of `root` set through `mysqladmin` with 3 tries 1000 ms apart, `mysql_install_db`
  below version 57 and `--initialize-insecure` above it.
* **Nginx** — pid in `common/logs/nginx.pid`, config `common/conf/nginx.conf`, logs `error.log` and
  `access.log`, a generated `enable-php-<version>.conf` to wire a PHP version in, a start with
  `-p/-e/-c` and a `-g` string carrying pid, error log and `daemon off`, a poll of the pid file 10
  times 500 ms apart, and `nginx -T` on a 5000 ms timeout to discover the listen ports.

That shape is why the rebuild keeps each service's numbers as data in one record rather than spreading
them through the drawing code.

## 23. A service's own web GUI, opened from its page (ask #14)

Some services *are* a web page: n8n's workflow editor, OpenClaw's gateway and llama.cpp's model server
all serve a management UI on the very port the panel already lists for them. So the panel does not
redraw those screens; it offers a button that opens the address in the person's browser.

* `Service::gui_url()` answers for exactly **3** services — n8n (`http://127.0.0.1:5678/`), OpenClaw,
  llama.cpp — and `None` for every other, so no other card shows the button.
* The button sits in the header of the service page and pushes `Act::OpenGui(index)`.
* `open_in_browser(url)` hands the URL to the system: `cmd /C start` on Windows, `open` on macOS,
  `xdg-open` on Linux.
* Colour, label and tooltip follow the service's state, and since ask #15 so does what the click does
  (section 24).
* Starting a service never opens a browser by itself: the log says the web UI is ready and opening it
  stays the person's click.

## 24. Install first, then open: the gate behind every web-UI button (ask #15)

The person's report was exact: **Open web UI** was pressed on n8n that was not really there, and the
browser landed on `http://127.0.0.1:5678` with nothing behind it. Their instruction was to send them to
the installation first, and to make that rule cover every feature of the same kind.

**What was wrong.** The button only asked whether the service's state said *Running*, and *Running* is
the panel's own bookkeeping (section 7): pressing Start flips that flag whether or not a program exists.
The button trusted a claim, not a fact. On this machine there is no n8n program at all, so the address
could never have answered.

**The rule now.** One shared gate in front of every browser, in three steps, in this order:

1. **Is the program on disk?** `bins::state(&service) == bins::State::Ready` — a real executable in
   `data/<id>/bin/`. If not, no browser opens: the install dialog appears instead.
2. **Is it running?** If the program is there but the service is stopped, the button starts it and
   remembers, and the page opens by itself once it runs (`pending_open`) — still only after step 3.
3. **Does anything answer on the port?** `port_listening(port)` opens one TCP connection to
   `127.0.0.1:<port>` with a 400 ms timeout. A refused connection returns at once. If nothing answers,
   the install dialog appears and the log says which port was silent.

Because it is one path (`Act::OpenGui` → `App::finish_open`), it covers all three services that have a
page — n8n, openclaw, llama.cpp — and any service given a `gui_url()` later, which is the "dan ini
berlaku untuk fitur serupa" half of the ask. Nothing is special-cased per service.

**The button says which of the three things it will do.** Its label comes from one look at the state:

* no program on disk → **Install first** / **Pasang dulu**, in the warning colour;
* program on disk, service stopped → **Start & open** / **Mulai & buka**;
* program on disk and running → **Open web UI** / **Buka GUI**, in the accent colour.

Hovering explains the step in either language. The button is never greyed out: a dead door is worse than
a door that leads to the instructions.

**The install dialog** (`App::gui_dialog`, drawn like every other dialog — own 30 px header, no title
strip, title in the person's chosen ink). It states the situation plainly, then shows:

* the **program folder** for that service (`data/<id>/bin/`, as a read-only line that can be selected
  and copied);
* **what the folder must hold** — the file name (`<id>.exe` on Windows) beside a small pill reading
  `ready`, `launcher only` or `missing`, so the person can see the panel is not pretending;
* **three numbered steps**: put the program there under that name, start it (the Start button or
  `start-<id>.cmd` in that folder), and then this button opens it once the port answers;
* one line of honesty: an address with nothing behind it only shows an error page, which is why no
  browser opened;
* three buttons: **Open folder** / **Buka folder** (hands the folder to the file manager through the
  same `cmd /C start` path as a URL), **Check again** / **Periksa lagi** (re-runs `bins::scan`; if the
  program has appeared, it either opens the page or tells them to press Start) and **Close**.

**It downloads nothing.** That is a constraint of this rebuild, not an oversight (section 21): the
panel can only point at the folder and check it, and the dialog never claims otherwise.

**Observed.** `cargo build` and `cargo build --release` exit 0 with only the three long-known dead-code
warnings. `cargo test` exits 0 with **15** passed / 0 failed; the new test
`a_silent_port_is_not_listening_and_a_bound_one_is` binds a free loopback port, asserts the probe
answers, closes the listener and asserts it no longer does, and asserts port 0 is never a page — so the
third gate is measured, not assumed. Screenshot runs print the unchanged line
`layout: content 1280x820 inside 1280x820` for Home, Settings, Tools, `--svc n8n --activate n8n` and the
new `--gui n8n`. The installer was rebuilt: `distribution\RustEnv-Setup-0.1.0.exe`, **4 015 925 bytes**,
SHA-256 `8b405f4d…`, read back at 24 resources, `MAINICON` in six sizes, `asInvoker`, version
RustEnv 0.1.0.

**Limits.** No picture has been examined and no button has been clicked by a real hand, so the dialog's
drawing is reasoned from the code and the unchanged layout line, not seen. Nothing on this machine
listens on 5678, 18789 or 8080, so the "silent port" branch is the one those screenshot runs took; the
"port answers" branch is proven only by the unit test's own loopback listener. `open_in_browser` and
`open_folder` have never been observed launching anything.

**Numbers.** 3 services behind the gate; 3 gates; 400 ms port-probe timeout; 3 button labels; 3 steps in
the install dialog; 0 files downloaded; 15 tests passing; 4 015 925 bytes.
