# RustEnv

[![Contributors](https://img.shields.io/github/contributors/nursahid/rustenv)](https://github.com/nursahid/rustenv/graphs/contributors)
[![Issues](https://img.shields.io/github/issues/nursahid/rustenv)](https://github.com/nursahid/rustenv/issues)
[![Pull Requests](https://img.shields.io/github/issues-pr/nursahid/rustenv)](https://github.com/nursahid/rustenv/pulls)
[![Forks](https://img.shields.io/github/forks/nursahid/rustenv?style=social)](https://github.com/nursahid/rustenv/network/members)
[![Stars](https://img.shields.io/github/stars/nursahid/rustenv?style=social)](https://github.com/nursahid/rustenv/stargazers)
[![License](https://img.shields.io/github/license/nursahid/rustenv)](https://github.com/nursahid/rustenv/blob/main/LICENSE)

Panel desktop untuk mengelola layanan pengembangan lokal — web server, basis data, runtime bahasa pemrograman, hingga model AI lokal — dalam satu jendela. Dibangun ulang secara *clean-room* menggunakan **Rust** dan **egui / eframe** dengan dependensi minimal, terinspirasi dari FlyEnv.

---

A desktop panel for managing local development services—such as web servers, databases, programming language runtimes, and even local AI models—all within a single window. Rebuilt from scratch (clean-room implementation) using **Rust** and **egui / eframe** with minimal dependencies; inspired by FlyEnv.

**Pembuat Pertama:** Nur Sahid

---

## What's New?

### v0.2.23
- **Pindahkan Folder Model AI (Ollama & llama.cpp)**: Tab **Models** pada layanan **Ollama** dan **llama.cpp** kini menyediakan input + tombol **Browse** & **Simpan & Pindahkan** untuk memindahkan seluruh model yang sudah terunduh ke folder tujuan baru (termasuk lintas drive), langsung menulis path ke `ollama.conf` / `llamacpp.conf` (tab **Config**), dan menyebarkannya ke seluruh modul AI secara real-time.
- **Perluasan `Clear Cache` (`.cargo`)**: Tombol **Clear Cache** di tab **Setelan** kini juga membersihkan riwayat `%USERPROFILE%\.cargo` (`build/`, `registry/`, `git/`, cache lockfiles — termasuk `.cargo\bin\` bila service Rust di RustEnv sedang aktif) untuk membebaskan hingga ratusan GB di drive `C:`.
- **Perbaikan Detektor Pembaruan GitHub**: Parser versi di `Periksa Pembaruan` kini mendukung tag GitHub Release non-semver (seperti `pra-stable`) dengan membaca versi dari nama file aset `.exe` (`RustEnv-Setup-X.Y.Z.exe`) maupun judul release.
- **Migrasi Otomatis Path Lama `models_llamacpp` & `svc_bin` (`data/` → `binary/`)**: Membersihkan path warisan `C:\Users\...\llm.cp\models` pada `settings.ini` agar pemindaian & unduhan model **llama.cpp** selalu memakai `<RustEnv>\models\llamacpp`, serta menghapus override `svc_bin` lama yang masih mengarah ke folder `data/` agar Nginx & layanan lain tidak lagi membuat folder `data/`.

### v0.2.22
- **Detektor & Auto-Download Model AI (`models/`)**: Tab **Models** pada **llama.cpp** dan **Ollama** kini otomatis memindai folder `models/llamacpp` (`.gguf`) dan `models/ollama` (termasuk tombol **Scan Models**). Saat tombol **Mark** diklik, RustEnv memverifikasi keberadaan file di folder `models/` dan otomatis mengunduh bobot model dari HuggingFace (`llama.cpp`) atau `ollama pull` (`Ollama`) lengkap dengan progress bar bila belum ada.
- **Tombol Peluncur `Rust Visual Automator` di Beranda**: Ketika **Rust Automator** aktif di Beranda dan binary privat `apps/rust-visual-automator/bin/rust-visual-automator.exe` tersedia, tombol **Buka Rust Visual Automator** otomatis tampil untuk membuka antarmuka visualnya. *(Khusus edisi pribadi; tidak disertakan pada rilis installer publik.)*

### v0.2.21
- **Bundel Aplikasi `Rust Automator` (`apps/rust-automator/`)**: Menambahkan mesin otomasi AI lokal **Rust Automator** (`rust-automator.exe` + `config/agents.toml` & `config/workflows.toml`) ke dalam paket instalasi RustEnv (keduanya: Slim & WebStack).
- **Kartu `Rust Automator` di Beranda (Home)**: Otomatis aktif dan siap dijalankan pada `http://127.0.0.1:8088` ketika layanan **Ollama** (`:11434`) atau **llama.cpp** (`:8080`) berjalan, lengkap dengan tombol **Start / Stop**, **Open `:8088/health`**, **Config**, dan **Log**.

### v0.2.20
- **Bundel 20 Template Workflow n8n Siap Import (`n8n-templates/`)**: Kedua versi installer (**Slim** & **WebStack Nginx+PHP+MySQL**) kini langsung menyertakan **20 template workflow n8n** (`.json` + `INDEX.md`) untuk Blog SEO/RSS, Cross-Post FB/X/Threads + Gambar, Upload Video Reels/Shorts/TikTok, Facebook Ads + ROAS Guard, Analisa Pasar & Flyer (`diksa.id`, `nursahid.com`, `bimantaracourse.web.id`), Cerita Pendek + Video, Cerita Berseri, Scanner Trend Trading, Auto Buy/Sell Trading dengan Risk Guard, serta Bot AI WhatsApp Group & Telegram Group.

### v0.2.19
- **Perbaikan Startup `Git` (`BUG (fork bomb)`)**: Ekstraksi ZIP portabel Git kini ikut menyalin folder `mingw64/`, `cmd/`, dan `usr/` ke `binary/git/`, serta `ProcessManager` otomatis mendeteksi wrapper `git.exe` tanpa `mingw64/` dan menggunakan binary Git lengkap (`C:\Program Files\Git\mingw64\bin\git.exe`) agar tidak memicu *fork bomb*.

### v0.2.18
- **Perbaikan Startup Cepat `Flutter` & Status Hijau `Dart`/`Channel`**:
  - Startup layanan **Flutter** kini memverifikasi SDK langsung lewat `bin/cache/dart-sdk/bin/dart.exe --version` + metadata SDK (<300 ms, bebas hang `flutter.bat` & error `WHERE`/`git`) dan membersihkan log error lama secara otomatis.
  - Scanner tab **General** Flutter kini membaca `bin/cache/flutter.version.json`, `bin/cache/dart-sdk/version`, dan `.git/HEAD` **lebih dulu** (<1 ms) dengan *timeout* aman untuk `flutter doctor`, sehingga KPI **`FLUTTER`**, **`DART`**, dan **`CHANNEL`** langsung tampil **hijau** tanpa menunggu `flutter.bat --version` yang sering hang.
  - Tombol **Fix SDK & ADB** kini otomatis menambahkan `C:\Windows\System32` dan `C:\Program Files\Git\cmd` ke User `PATH` Windows bila belum ada.
- **Fitur `Clear Cache` (Melegakan Drive `C:`)**: Menambahkan kartu **Penyimpanan & Clear Cache** di halaman **Setelan / Settings** untuk menghapus file ZIP/TAR.GZ hasil unduhan service RustEnv, cache `npm`/`pip`/WinGet temp, serta cache Windows Temp (`%TEMP%`, `C:\Windows\Temp`, `SoftwareDistribution\Download`) di latar belakang dengan notifikasi **Toastr** jumlah ruang yang dibebaskan.

### v0.2.17
- **Port Dinamis `3306`/`3307` untuk MySQL & MariaDB**: Bila hanya salah satu dari **MySQL** atau **MariaDB** yang dijalankan (dan port `3306` kosong), layanan tersebut otomatis memakai **port `3306`**. Bila keduanya dijalankan bersamaan, layanan kedua otomatis dialihkan ke **port `3307`** (atau `3308`) tanpa bentrok.
- **GUI Resmi `n8n` (`https://github.com/n8n-io/n8n`)**: Menjalankan `n8n start` dengan `N8N_HOST=127.0.0.1`, `N8N_PORT=5678`, `N8N_USER_FOLDER=database/n8n-data`, dan `N8N_SECURE_COOKIE=false` agar editor workflow resmi **n8n-io/n8n** berjalan mulus di localhost HTTP, serta tombol **Buka GUI / Open web UI** membuka jendela aplikasi khusus (`--app=http://127.0.0.1:5678/`).

### v0.2.16
- **Perbaikan Startup `Elasticsearch` (`java.security`)**: Otomatis memastikan `conf/security/java.security` tersedia pada JDK (`binary/java` maupun `jdk/` bawaan Elasticsearch) sehingga error `InternalError: Error loading java.security file` terselesaikan.
- **Perbaikan Instalasi `Hermes` (`pip`)**: `PipOrScript` kini memprioritaskan interpreter Python sistem yang memiliki `pip` (mis. `%LOCALAPPDATA%\Programs\Python\Python3*\python.exe`) dibanding Python *embeddable*, serta memindai folder `Scripts/` Python & `%USERPROFILE%\.local\bin` saat mendaftarkan `hermes.exe`.
- **Perbaikan Startup `OpenClaw`**: Menambahkan flag `--allow-unconfigured` pada argumen `openclaw gateway --port 18789` agar langsung berjalan tanpa terhenti error *Missing config*.
- **Perbaikan Instalasi & Startup `Flutter`**: Ekstraksi ZIP Flutter kini menyertakan `.git/`, `packages/`, `dev/`, dan `version` agar `flutter.bat --version` tidak gagal dengan error *not a clone of the GitHub project*; bila folder lama belum lengkap, otomatis fallback ke `FLUTTER_ROOT` yang lengkap atau menampilkan pesan reinstall yang jelas.

### v0.2.15
- **Perbaikan Instalasi `DNS Server`, `FTP Server`, `MinIO (RustFS)`, `ZincSearch`, `Typesense`, `Podman`, & `Antigravity CLI`**:
  - **DNS Server**: Menambahkan sumber instalasi otomatis portabel (`AdGuardHome` Windows x64 ZIP).
  - **FTP Server**: Menambahkan sumber instalasi otomatis portabel (`SFTPGo` Windows x64 portable ZIP).
  - **MinIO**: Dialihkan dari `dl.min.io` (*410 Gone*) ke **RustFS** (`rustfs/rustfs` Windows x64 ZIP, server S3-compatible *drop-in*).
  - **ZincSearch**: Mendukung ekstraksi arsip `.tar.gz` via `tar.exe` bawaan Windows dan diarahkan ke rilis terbaru `zincsearch/zincsearch` (`windows_x86_64.tar.gz`).
  - **Typesense**: Dialihkan ke *container launcher shim* (`typesense-server.cmd`) berbasis Docker/Podman dengan data di `database/typesense-data`.
  - **Podman**: Pencarian `locate_installed_exe` kini memindai folder vendor bersarang seperti `C:\Program Files\RedHat\Podman\podman.exe`.
  - **Antigravity CLI**: Menambahkan *shim* `agy.cmd` yang otomatis mendeteksi instalasi Google Antigravity lokal.
- **Perbaikan `OpenCode` & `Codex CLI`**: Menyesuaikan executable Windows menjadi `opencode.cmd` dan `codex.cmd` agar sesuai hasil `npm install -g`.
- **Perbaikan Startup `Elasticsearch`**: Ekstraksi ZIP kini menyertakan `jdk/` & `config/`, serta `ProcessManager` otomatis membuat `config/elasticsearch.yml` & `jvm.options` dan menyetel `ES_JAVA_HOME` ke JDK RustEnv (`binary/java`) bila `jdk/` bawaan tidak ada.
- **Perbaikan Startup `GitHub Copilot CLI`**: Mengisolasi `LOCALAPPDATA` Copilot CLI ke `binary/copilotcli/cache` sehingga tidak gagal dengan `errno -4094` akibat NTFS junction rusak di `AppData\Local\copilot`.

### v0.2.14
- **Perbaikan Startup `Ruby` (Windows SxS `os error 14001`)**: Installer dan *pre-start self-heal* kini ikut menyalin folder `ruby_builtin_dlls/`, file `.manifest`, serta `lib/` ke `binary/ruby/` agar `ruby.exe` dapat berjalan tanpa error *side-by-side configuration is incorrect*.
- **Perbaikan Startup `.NET` (`host\fxr`)**: Installer kini menyalin `host/`, `shared/`, dan `sdk/` ke `binary/dotnet/bin/`, serta *pre-start* otomatis melengkapi `host/fxr` dan menyetel `DOTNET_ROOT` bila belum ada.
- **`JAVA_HOME` Otomatis ke RustEnv di Flutter**: Ketika layanan **Java** pada RustEnv aktif, panel **Environment** dan perintah **Flutter** (`flutter doctor`, `Command Center`, `Fix SDK & ADB`) otomatis mengarahkan `JAVA_HOME` ke JDK bawaan RustEnv (`binary/java`).
- **Perbaikan Instalasi `Memcached`**: Dialihkan dari `winget` (`Memcached.Memcached`) ke arsip portabel native Windows x64 resmi **Memcached 1.6.45** (`ServBay/Memcached-Windows-Portable`) beserta argumen default `-l 127.0.0.1 -p 11211`.
- **Perbaikan Instalasi & Startup `RabbitMQ` (`ERLANG_HOME`)**: Instalasi RabbitMQ kini otomatis mengunduh **Erlang/OTP portabel** (`erlang/otp` `otp_win64_*.zip` ke `binary/erlang/`) bila Erlang belum tersedia, dan `ProcessManager` otomatis menyetel `ERLANG_HOME`, `PATH`, `RABBITMQ_BASE` (`database/rabbitmq-data`), dan `RABBITMQ_NODENAME`.

### v0.2.13
- **Mode `Edit` Ringkas pada Kartu `Environment` Flutter**: Kartu **Environment** kini tampil seragam (lebar identik dengan **SDK Details** & **Doctor Snapshot**) dengan tombol **Edit**. Saat diklik, form berubah menjadi input + tombol **Browse** folder Explorer serta **Save** / **Cancel**, dan menampilkan alert **Toastr** konfirmasi (*"Environment Flutter berhasil diubah"*) saat disimpan.
- **Perbaikan Startup Flutter (`WHERE` & `git` di PATH)**: Menambahkan `enriched_windows_path` (`C:\Windows\System32`, PowerShell, `Git\cmd`, `FLUTTER_ROOT\bin`, `ANDROID_HOME\platform-tools`, `JAVA_HOME\bin`) untuk `ProcessManager` dan runner Flutter serta menangani Flutter sebagai *CLI toolchain* (`flutter --version`), menyelesaikan error `'WHERE' is not recognized` dan `Unable to find git in your PATH`.
- **Auto-Fix `Dart`, `Channel`, & `ADB Devices`**: Menambahkan fallback pembacaan metadata SDK (`flutter.version.json`, `dart-sdk/version`, `.git/HEAD`), status **ADB ready** yang akurat, serta tombol **`Fix SDK & ADB`** di **Command Center** Flutter untuk otomatis memperbaiki `FLUTTER_ROOT` / `ANDROID_HOME`, menyetel channel `stable`, dan me-restart server `adb` + memindai perangkat.

### v0.2.12
- **Perbaikan Instalasi & Startup `Apache`**: Dialihkan dari `winget` (`ApacheHaus.ApacheHTTPServer`) ke arsip ZIP portabel resmi **Apache Lounge 2.4.66 Win64 VS17** lengkap dengan ekstraksi `modules/`, `conf/`, `htdocs/` dan auto-konfigurasi `SRVROOT` + `Listen 8081`.
- **Perbaikan Startup `Go` (`GOROOT`)**: Ekstraksi arsip ZIP kini ikut menyalin `pkg/`, `src/`, `VERSION`, dan `go.env`, serta `ProcessManager` otomatis menyetel `GOROOT` saat menjalankan `go.exe` sehingga error *`cannot find GOROOT directory`* terselesaikan.
- **Edit & Browse `Environment` di Tab `General` Flutter**: Variabel `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `JAVA_HOME`, dan `FLUTTER_ROOT` pada kartu **Environment** Flutter kini dapat diedit langsung maupun dipilih lewat **Windows Explorer folder picker** (ikon folder) dan disimpan ke User Environment Windows (`HKCU\Environment`) + langsung me-refresh status SDK.

### v0.2.11
- **Perbaikan Instalasi `n8n` & `OpenClaw` (Auto-Node.js)**: Paket berbasis `npm` kini otomatis mengunduh & menggunakan Node.js portabel RustEnv (`binary/node/bin/`) bila `npm` belum ada di PATH, memasang paket langsung ke `binary/<id>/bin/` dengan shim `.cmd` mandiri, dan memperbaiki nama executable OpenClaw (`openclaw.cmd`).
- **Perbaikan Instalasi `Hermes`, `ClickHouse`, & `FrankenPHP`**:
  - **Hermes**: Menambahkan sumber instalasi otomatis (`pip install hermes-agent` + fallback skrip resmi Windows NousResearch).
  - **ClickHouse**: Dialihkan dari `winget` ke binary Windows resmi `builds.clickhouse.com/master/windows/clickhouse.exe`.
  - **FrankenPHP**: Dialihkan ke repositori resmi `php/frankenphp` GitHub Releases + fallback rename binary `.exe` di dalam ZIP serta argumen `php-server`.
- **Perbaikan Startup `Caddy`**: Otomatis membuat `binary/caddy/Caddyfile` + folder `vhost/` dan menjalankan `caddy run --config Caddyfile --adapter caddyfile` agar Caddy tidak lagi berhenti dengan teks *help/usage*.

### v0.2.10
- **Perbaikan PostgreSQL di Windows (Admin-Safe `pg_ctl`)**: Inisialisasi (`pg_ctl initdb`), start (`pg_ctl start -w`), dan stop (*graceful* `pg_ctl stop -m fast`) PostgreSQL kini otomatis menurunkan hak Administrator lewat `pg_ctl.exe` bawaan PostgreSQL sehingga error *"Execution of PostgreSQL by a user with administrative permissions is not permitted"* terselesaikan.
- **Perbaikan Lokasi Model `llama.cpp` & `Ollama` (`models/`)**: Unduhan & pembacaan model `qwen2.5-0.5b-instruct-q4_k_m.gguf` kini seragam di `models/llamacpp/` (dengan migrasi otomatis dari folder lama `binary/llamacpp/models/`), dan `Ollama` memakai `models/ollama/` (`OLLAMA_MODELS`) secara konsisten termasuk migrasi `settings.ini` lama.
- **Graceful Shutdown MariaDB & MySQL**: Penghentian MySQL/MariaDB kini selalu mengirim `mariadb-admin` / `mysqladmin shutdown` terlebih dahulu sebelum fallback `taskkill`, mencegah korupsi redo log InnoDB (`ib_logfile0`).

### v0.2.9
- **Restrukturisasi Folder Instalasi RustEnv**:
  - `binary/`: Menyimpan seluruh subfolder binary layanan (menggantikan folder `data/` sebelumnya), sertifikat TLS (`binary/certs/`), dan vhost/konfigurasi layanan.
  - `database/`: Menyimpan seluruh data database/cache secara terpisah per layanan (mis. `database/mysql-data`, `database/mariadb-data`, `database/postgresql-data`, `database/mongodb-data`, `database/redis-data`) agar aman saat install/uninstall binary.
  - `apps/`: Menyimpan aplikasi pihak ketiga bawaan seperti Rustminer (`apps/rustminer/bin/rustminer.exe`).
  - `models/`: Menyimpan model AI lokal untuk Ollama (`models/ollama`) dan llama.cpp (`models/llamacpp`).

### v0.2.8
- **Tab `General` Khusus Layanan Flutter**: Halaman layanan **Flutter** kini memiliki dashboard **General** lengkap dengan 5 kartu status KPI (`FLUTTER`, `DART`, `CHANNEL`, `ANDROID SDK`, `ADB DEVICES`), panel **SDK Details** & **Environment** & **Doctor Snapshot** (*live* + tombol *Refresh*), **Command Center** interaktif (*Flutter SDK*, *Pub Tools*, *Build*, *Quality*, *Doctor*), serta **Console Output** gelap dengan tombol *Copy* & *Clear*.

### v0.2.7
- **Editor Teks Konfigurasi Vhost Internal**: Klik ikon **Config** (`gear`) pada menu *Sites* kini membuka editor kode internal langsung di dalam RustEnv lengkap dengan tombol **Save & Reload**, **Revert**, **Regenerate**, dan **Open external**.
- **Auto Config Situs (Multi-Stack + AI `llama.cpp`)**: Ikon baru **Auto Config** (`wand-magic`) pada kolom Aksi otomatis mendeteksi proyek **PHP (Laravel, CodeIgniter 4, WordPress)**, **Node.js**, **Rust**, **Python**, maupun **Static/SPA**, menyinkronkan ulang vhost & sertifikat FlyEnv, serta mengaktifkan `llama.cpp` + model default `qwen2.5-0.5b-instruct-q4_k_m.gguf` untuk bantuan konfigurasi AI jika struktur proyek tidak standar.
- **Ikon Delete Merah di Kolom Aksi**: Seluruh 5 ikon aksi (**Config**, **Auto Config**, **Edit**, **Open**, dan **Delete** berwarna merah) kini tampil utuh dan rapi tanpa terpotong.

### v0.2.6
- **Ikon FontAwesome di Kolom Aksi Situs**: Tombol `Config`, `Edit`, `Open`, dan `Delete` pada tabel *Sites* kini menggunakan ikon FontAwesome 6 Solid (`gear`, `pen-to-square`, `up-right-from-square`, `trash-can`) lengkap dengan *tooltip* sehingga tidak ada lagi tombol yang terpotong.
- **Perbaikan "Welcome to nginx!" & "403 Forbidden" Situs Impor FlyEnv**:
  - Parser `server_name` FlyEnv kini membaca seluruh token domain (bukan hanya kata pertama), sehingga situs dengan alias deskriptif (`ricacbt.local`, `jujistusulteng.local`) masuk sebagai situs **Nginx + HTTPS** (tidak lagi salah jatuh ke Apache/Welcome Nginx), serta vhost HTTPS port `443` ikut mendengarkan port `80`.
  - Mendukung `proxy_pass` dari FlyEnv (untuk situs backend/Node.js seperti `api.fckembar.local`) dan deteksi otomatis subfolder `public/` agar tidak lagi menghasilkan `403 Forbidden`.

### v0.2.5
- **Tabel Situs Presisi (HTML-Style Table)**: Kolom `ON`, `DOMAIN`, `ROOT DIRECTORY`, `PORT`, `SERVER`, `SSL`, dan **AKSI** pada halaman *Sites* kini memakai koordinat kolom tetap (*pixel-exact cell rects*) dengan garis pembatas kolom & baris rapi, sehingga tidak lagi berantakan.
- **Sertifikat SSL Terpercaya per Domain + Impor Sertifikat FlyEnv**: Otomatis menyalin sertifikat SSL tepercaya dari FlyEnv saat impor, atau membuat sertifikat SAN per-domain bertanda tangan **RustEnv Local Dev Root CA** (otomatis dipasang ke *CurrentUser Root Store*) agar peringatan *"Your connection is not private"* hilang.
- **Auto-Setup User `root` / `root` MySQL & MariaDB**: Setiap kali MySQL atau MariaDB pertama kali dijalankan maupun diaktifkan kembali, RustEnv otomatis memverifikasi dan memastikan user `'root'@'localhost'`, `'root'@'127.0.0.1'`, dan `'root'@'%'` tersedia dengan password `root` dan hak akses penuh.
- **Indikator Hijau Sidebar Layanan Aktif**: Layanan yang sedang berjalan kini ditandai bar hijau + titik hijau bercahaya, dan grup sidebar menampilkan titik & jumlah layanan aktif berwarna hijau meski grup sedang tertutup.
- **Tombol Uninstall per Layanan**: Setiap layanan terpasang memiliki tombol **Uninstall** untuk menghapus binary & dependensinya sambil mempertahankan file konfigurasi sistem bawaan; tombol hanya aktif saat layanan dalam keadaan mati (*Stopped*).

### v0.2.4
- **Tabel Situs Responsif**: Daftar situs pada menu *Sites (Situs)* kini menggunakan tata letak tabel sejajar dengan kolom `ON`, `DOMAIN`, `ROOT DIRECTORY`, `PORT`, `SERVER`, `SSL`, dan kolom khusus **Aksi / Actions** (`Config`, `Edit`, `Open`, `Delete`) yang responsif terhadap ukuran jendela.
- **Perbaikan Routing Vhost Impor FlyEnv**: Menyeragamkan direktif `listen` Nginx (tidak lagi tercampur `listen 443 ssl` vs `127.0.0.1:443 ssl`), menambahkan `server_names_hash_bucket_size 128`, memastikan sertifikat SSL per domain, serta **auto-reload Nginx** otomatis saat impor FlyEnv, tambah, edit, toggle, atau hapus situs sehingga setiap domain membuka proyeknya sendiri (tidak lagi jatuh ke `https://api.test`).
- **Tampilan Console 2 Blok Responsif**: Grid layanan pada halaman *Console* kini tampil rapi dalam **2 kolom (2 blok)** penuh yang responsif (otomatis 1 kolom di layar sempit) tanpa potongan horizontal.

### v0.2.3
- **Edit Lokasi Binary per Service**: Setiap layanan pada tab *Service* kini dilengkapi input path **Binary** yang bisa diedit langsung, tombol **Browse…** (Windows Explorer file picker native), **Save**, dan **Reset** ke default, serta tersimpan otomatis di `settings.ini`.

### v0.2.2
- **Rustminer - Database Management (Native Desktop Window)**: Menggantikan `sql-web` dan label `rustadmin.test` dengan **Rustminer** (aplikasi desktop Rust native untuk SQLite, MySQL, MariaDB, dan PostgreSQL) yang langsung terbuka di jendela terpisah saat tombol **Open** diklik di menu Sites.
- **Perbaikan System Tray Show Main Window**: Menggunakan background listener thread + Win32 `ShowWindow`/`SetForegroundWindow` agar klik **Show Main Window** selalu membuka jendela utama seketika.

### v0.2.1
- **Impor Pengaturan & Data dari FlyEnv**: Otomatis mendeteksi folder FlyEnv (`FlyEnv-Data`) untuk mengimpor situs beserta lokasi folder proyek, data database kompatibel (MariaDB, MySQL, PostgreSQL, MongoDB, Redis), model Ollama, dan setelan bawaan AI melalui dialog migrasi.
- **Kontrol System Tray Berbasis Auto-Start**: Ikon System Tray hanya tampil saat opsi *Auto-start* dicentang di Settings; menutup jendela utama (`X`) tetap menjaga aplikasi aktif di System Tray hingga memilih **Exit**.
- **Detektor Update GitHub**: Memeriksa rilis terbaru di `github.com/nursahid/rustenv` secara otomatis dan mengunduh pembaruan di latar belakang dengan animasi spinner minimalis setelah disetujui.
- **Ikon Layanan FontAwesome Brands & Custom Vector**: Seluruh 47 layanan kini memiliki logo khusus (FontAwesome 6 Brands/Solid + vektor kustom Nginx, Caddy, Ollama, llama.cpp) serta padding input form yang seragam.

### v0.2.0
- **Modal Fixed-Width + Edit Site + Framework Scaffolder**: Modal tidak lagi membesar perlahan; dialog *Add/Edit Site* dilengkapi **Browse Explorer** native, filter Web Server aktif, pilihan framework (**Laravel PHP**, **Laravel Rust**, **CodeIgniter 4**), serta **Auto-SSL** & fallback port `443` otomatis.
- **Integrasi `sql-web` Standalone**: Database management berbasis Rust (`Axum` + `React` + `SQLx`) ter-build otomatis dan membuka jendela aplikasi mandiri.
- **Palet Tailwind CSS & Notifikasi Toastr**: Desain modern berbasis token Tailwind CSS Slate/Indigo + stack notifikasi Toastr bertumpuk.

---

## Tangkapan Layar

### Home
![Halaman Home RustEnv](capture/01-home.png)

### Console
![Halaman Console RustEnv](capture/02-console.png)

### Sites
![Halaman Sites RustEnv](capture/03-sites.png)

### Settings
![Halaman Settings RustEnv](capture/04-settings.png)

### Database Admin (`rustadmin`)
![Halaman Database Admin RustEnv](capture/05-rustadmin.png)

### AI Chat Lokal
![Halaman AI Chat RustEnv](capture/06-ai-chat.png)

### System Tray & Quick Menu
![System Tray RustEnv](capture/07-system-tray.png)

![Pop-up Menu System Tray RustEnv](capture/08-pop-up-system-tray.png)

> Saat **Auto-start** diaktifkan di halaman *Settings*, RustEnv otomatis berjalan di latar belakang pada **System Tray** taskbar saat login Windows (`--tray`). Klik ikon RustEnv di System Tray untuk membuka popup menu cepat (**Default Server / Start All**, **Stop All Services**, toggle cepat layanan utama seperti Nginx, PHP, MySQL, MariaDB, PostgreSQL, Redis, Ollama, llama.cpp, dan Rust, serta **Show Main Window** dan **Exit**).

---

## Fitur Utama

- **Katalog 47 Layanan dalam 6 Grup**
  - **AI**: Ollama, llama.cpp, n8n, Hermes, OpenClaw
  - **Language & Runtime**: PHP, Node.js, Python, Rust, Go, Java, Ruby, Deno, Bun, .NET, Flutter, Gradle
  - **Database**: MySQL, MariaDB, PostgreSQL, MongoDB, Redis, Memcached, ClickHouse, RabbitMQ, dll.
  - **Servers**: Nginx, Apache, Caddy, FrankenPHP, MinIO, Mailpit, Podman, Cloudflared, dll.
  - **Search**: Elasticsearch, Meilisearch, Typesense, ZincSearch
  - **Other**: Git, AI Chat
- **Home & Startup Groups**: Ringkasan informasi sistem Windows (versi OS, CPU, jumlah core, RAM, uptime) serta grup startup siap pakai (*Web stack*, *Data & cache*, *Local AI*) yang bisa dibuat, diubah, dan dijalankan sekaligus.
- **Console**: Tab *Services* dan *Running* yang terkelompok sesuai sidebar, dilengkapi pemeriksaan port aktif.
- **Sites (Add / Edit + Framework & Auto-SSL)**: Pengelolaan daftar situs lokal beserta domain, folder root (dengan **Browse Explorer** native), pemilihan Web Server yang sedang aktif, instalasi otomatis framework (**Laravel PHP**, **Laravel Rust**, **CodeIgniter 4**), serta aktivasi **Auto-SSL** dan fallback port otomatis jika port `443` sedang terpakai.
- **AI Chat Lokal (SSE Streaming)**: Antarmuka chat untuk server model lokal (`llama.cpp` / `Ollama`) dengan token streaming real-time, indikator *Thinking...*, metrik kecepatan token (`tk/s`), dan auto-download model ringan `qwen2.5-0.5b-instruct-q4_k_m.gguf`.
- **Database Management (`Rustminer`)**: Integrasi **Rustminer** (aplikasi desktop Rust native untuk SQLite, MySQL, MariaDB, dan PostgreSQL) yang langsung membuka jendela mandiri dari menu Sites.
- **UI Modern & Notifikasi Toastr**: Desain berbasis palet **Tailwind CSS**, ikon **FontAwesome 6 Solid** ter-embed, dan notifikasi **Toastr** bertumpuk untuk setiap aksi.
- **System Tray & Auto-Start Windows**: Ikon persisten di System Tray taskbar lengkap dengan popup kontrol cepat layanan dan pendaftaran otomatis saat login Windows.
- **Tools Workbench**: 7 utilitas pemrosesan teks offline tanpa jaringan:
  1. Value Decoder (Base64, percent-encoding, hex)
  2. HTML Extractor (komentar, tag, atribut)
  3. URL List Cleaner (deduplikasi, pengurutan, normalisasi)
  4. Host Builder (`host:port`)
  5. Digest (SHA-256)
  6. JWT Token Reader
  7. Secret Scanner
- **Gerbang Web GUI**: Tombol pembuka antarmuka web bawaan untuk layanan seperti `n8n`, `OpenClaw`, dan `llama.cpp`, dengan pemeriksaan keberadaan biner, status layanan, dan port aktif terlebih dahulu.
- **Kustomisasi & Dwibahasa**: Mendukung Bahasa Indonesia dan Bahasa Inggris, tema gelap/terang, serta 6 pilihan warna judul dialog yang tersimpan di `%APPDATA%\RustEnv\settings.ini`.

---

## Teknologi

- **Bahasa**: Rust (Edition 2021)
- **GUI**: `eframe` 0.29 (`glow`, `default_fonts`), `egui` 0.29
- **Gambar & Ikon**: `image` 0.25 (`png`), ditambah `build.rs` untuk menyematkan ikon aplikasi Windows via `rc.exe`
- **Installer Windows**: Inno Setup 7 (`app/RustEnv.iss`)

---

## Struktur Proyek

```text
rustenv/
├── README.md
├── LICENSE                              # GNU GPL v3.0
├── Cargo.toml                           # Konfigurasi paket Rust
├── build.rs                             # Skrip build font OFL & ikon Windows
├── RustEnv.iss                          # Skrip installer Inno Setup (Windows x64)
├── MECHANICS.md                         # Dokumentasi detail cara kerja & desain
├── assets/
│   ├── brand/                           # Logo & ikon ter-embed (.png, .ico, .svg)
│   └── fonts/                           # Font UI berlisensi OFL (IBMPlexSans-Regular.ttf)
├── data/<id>/bin/                       # Folder biner & skrip launcher per layanan
├── www/api.test/                        # Folder project web
└── src/
    ├── main.rs                          # Entry point & tes integrasi (~220 baris)
    ├── cli.rs                           # Parser argumen CLI
    ├── model.rs                         # Katalog 47 layanan, port unik, CronSpec waktu lokal
    ├── bins.rs                          # Pemindai status biner (Ready/Launcher/Missing/Page)
    ├── brand.rs                         # Generator logo dan ikon RustEnv
    ├── icons.rs                         # Ikon vektor bawaan
    ├── theme.rs                         # Token desain, tipografi, dan palet warna
    ├── chat.rs                          # Klien chat OpenAI-compatible (byte-safe dechunk, multi-turn)
    ├── admin.rs                         # Antarmuka manajemen basis data (MySQL/MariaDB/PostgreSQL)
    ├── workbench.rs                     # 7 utilitas teks offline di halaman Tools
    ├── localserve.rs                    # Server HTTP loopback dengan aset ter-embed
    ├── app/
    │   ├── mod.rs                       # State App, caching TTL, dan smart repaint
    │   ├── actions.rs                   # Eksekusi aksi UI, penulisan config & vhost
    │   ├── tick.rs                      # Polling proses nyata, Cron lokal, port scan, chat rx
    │   └── settings.rs                  # Persistensi penuh ke settings.ini
    ├── infra/
    │   ├── process.rs                   # Manajer proses layanan nyata (PID asli & log file)
    │   ├── cron_runner.rs               # Eksekutor Cron di thread latar belakang
    │   └── os_open.rs                   # Pembuka browser/folder aman tanpa cmd.exe parsing
    └── ui/
        ├── widgets.rs                   # Komponen UI reusable
        ├── chrome.rs                    # Top bar, sidebar, toast overlay
        ├── dialogs.rs                   # Dialog Startup Group, Install Step, Add Site, Cron, Picker
        └── pages/                       # 11 halaman UI terpisah (home, console, service, dll.)
```

---

## Cara Membangun dan Menjalankan

Pastikan toolchain Rust (`cargo` dan `rustc`) sudah terpasang. Semua perintah dijalankan dari folder root proyek:

```powershell
# Build versi debug
cargo build

# Jalankan aplikasi
cargo run

# Build versi rilis
cargo build --release

# Jalankan seluruh unit test
cargo test

# Periksa kualitas kode (wajib 0 peringatan)
cargo clippy --all-targets -- -D warnings
```

### Opsi Baris Perintah (CLI)

Binary `rustenv` mendukung beberapa flag untuk membuka halaman tertentu atau mengambil tangkapan layar otomatis:

| Flag | Fungsi |
| :--- | :--- |
| `--page <nama>` | Membuka halaman langsung (`home`, `console`, `sites`, `tools`, `settings`, `chat`, `admin`) |
| `--svc <id>` | Membuka halaman detail layanan tertentu (contoh: `--svc n8n`) |
| `--activate <id>` | Mengaktifkan layanan sebelum menangkap layar |
| `--gui <id>` | Membuka halaman layanan dengan dialog langkah instalasi aktif |
| `--tray` | Menjalankan aplikasi langsung tersembunyi ke System Tray taskbar |
| `--screenshot <file.png>` | Merender satu frame ke file PNG, mencetak dimensi layout, lalu keluar |

---

## Membangun Installer Windows

RustEnv menyediakan skrip Inno Setup di `app/RustEnv.iss` untuk pemasangan *per-user* ke `%LOCALAPPDATA%\Programs\RustEnv` (tanpa memerlukan hak administrator):

```powershell
cd app
cargo build --release
"C:\Program Files\Inno Setup 7\ISCC.exe" RustEnv.iss
```

Hasil installer akan ditulis ke `app/distribution/RustEnv-Setup-0.1.0.exe`.

---

## Catatan Status Proyek

- **Tidak ada pengunduhan biner otomatis**: RustEnv tidak mengunduh maupun menyertakan biner layanan (seperti `nginx`, `php`, `mysqld`, dll.). Panel membedakan status secara jujur antara `Ready` (biner tersedia di `data/<id>/bin/`), `Launcher` (hanya skrip `start-<id>.cmd`), `Missing`, dan `Page`.
- Untuk penjelasan arsitektur dan batasan secara lengkap, lihat [app/MECHANICS.md](app/MECHANICS.md).

---

## Pembuat

- **Pembuat Pertama**: Nur Sahid
