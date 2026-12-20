; RustEnv — installer script for Inno Setup.
;
; Build it from this folder with the Inno Setup command-line compiler:
;   "C:\Program Files\Inno Setup 7\ISCC.exe" RustEnv.iss
; or with Digital Signature (Code Signing) enabled:
;   "C:\Program Files\Inno Setup 7\ISCC.exe" /DEnableSigning "/Srustenv_sign=signtool sign /fd sha256 /tr http://timestamp.digicert.com /td sha256 /f cert.pfx /p PASSWORD $f" RustEnv.iss
; or run .\scripts\build-release.ps1 (auto-detects SIGN_PFX / SIGN_TOOL_CMD).
;
; The one input is the release program, target\release\rustenv.exe, so build
; that first:
;   cargo build --release
;
; The finished installer is written to the distribution folder beside this
; file, named RustEnv-Setup-<version>.exe.

#define MyAppName "RustEnv"
#define MyAppVersion "0.2.23"
#define MyAppPublisher "Nur Sahid, S.P, M.Kom."
#define MyAppExeName "rustenv.exe"
#ifdef BundleAll
  #define MyInstallerSuffix "-full"
#elif defined(PrivateBuild)
  #define MyInstallerSuffix "-private"
#elif defined(WebStackBundle)
  #define MyInstallerSuffix "-nginx-php-mysql"
#else
  #define MyInstallerSuffix ""
#endif

[Setup]
; A fixed identity for this program, so a later version upgrades the same
; entry in Windows instead of installing a second copy.
AppId={{B7F1C2A4-6D3E-4A9B-9C21-5E8D7F0A3B64}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
VersionInfoVersion={#MyAppVersion}
; The panel keeps its settings, its data folder and its logs next to the
; program, and Windows does not let a normal program write inside
; "Program Files". A per-user install under the local app data folder solves
; that in one step, and needs no administrator password.
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=distribution
OutputBaseFilename=RustEnv-Setup-{#MyAppVersion}{#MyInstallerSuffix}
SetupIconFile=assets\brand\icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/fast
SolidCompression=no
LZMANumBlockThreads=4
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
DisableWelcomePage=no
#ifdef EnableSigning
SignTool=rustenv_sign
SignedUninstaller=yes
#endif

[Languages]
; This Inno Setup ships no Indonesian translation, so the installer's own
; screens are in English even though the panel itself speaks both languages.
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Dirs]
; Core RustEnv folder layout:
;   binary\   — managed service binaries, configs, vhosts, certs, logs
;   database\ — database & cache data folders (e.g. database\mysql-data)
;   apps\     — bundled third-party desktop apps (e.g. apps\rustminer\bin)
;   models\   — AI model storage (models\ollama, models\llamacpp)
Name: "{app}\binary\nginx\bin"
Name: "{app}\binary\php\bin"
Name: "{app}\binary\mysql\bin"
Name: "{app}\binary\rust\bin"
Name: "{app}\database"
Name: "{app}\apps\rustminer\bin"
Name: "{app}\apps\rust-automator\bin"
Name: "{app}\apps\rust-automator\config"
#ifdef PrivateBuild
Name: "{app}\apps\rust-visual-automator\bin"
#endif
Name: "{app}\models\ollama"
Name: "{app}\models\llamacpp"
Name: "{app}\n8n-templates"

[Files]
Source: "target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion

#ifdef BundleAll
; Optional full offline build: includes local service binaries and bundled apps.
Source: "binary\*"; DestDir: "{app}\binary"; Excludes: "*.log,*.err,*.pid"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist
Source: "apps\rustminer\bin\*"; DestDir: "{app}\apps\rustminer\bin"; Flags: ignoreversion skipifsourcedoesntexist
#elif defined(WebStackBundle)
; Standalone WebStack bundle: includes Nginx, PHP, and MySQL binaries + certs/vhosts/apps/www.
Source: "binary\nginx\*"; DestDir: "{app}\binary\nginx"; Excludes: "*.log,*.err,*.pid"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist
Source: "binary\php\*"; DestDir: "{app}\binary\php"; Excludes: "*.log,*.err,*.pid"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist
Source: "binary\mysql\*"; DestDir: "{app}\binary\mysql"; Excludes: "*.log,*.err,*.pid,*.pdb"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist
Source: "binary\certs\*"; DestDir: "{app}\binary\certs"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist
Source: "apps\rustminer\bin\*"; DestDir: "{app}\apps\rustminer\bin"; Flags: ignoreversion skipifsourcedoesntexist
#else
; Default lean installer: ships only lightweight certs, vhosts, Rustminer, and default sites.
; Service binaries (Web Stack, Data & cache, Local AI) and the default llama.cpp
; GGUF model are installed/downloaded on demand when you click Start / Start all.
Source: "binary\certs\*"; DestDir: "{app}\binary\certs"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist
Source: "binary\nginx\common\*"; DestDir: "{app}\binary\nginx\common"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist
Source: "apps\rustminer\bin\*"; DestDir: "{app}\apps\rustminer\bin"; Flags: ignoreversion skipifsourcedoesntexist
#endif
Source: "www\*"; DestDir: "{app}\www"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist
Source: "apps\rust-automator\bin\*"; DestDir: "{app}\apps\rust-automator\bin"; Flags: ignoreversion skipifsourcedoesntexist
Source: "apps\rust-automator\config\*"; DestDir: "{app}\apps\rust-automator\config"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist
#ifdef PrivateBuild
; Private personal build only: never included in public installers!
Source: "apps\rust-visual-automator\bin\*"; DestDir: "{app}\apps\rust-visual-automator\bin"; Flags: ignoreversion skipifsourcedoesntexist
#endif
Source: "templates\n8n\*"; DestDir: "{app}\n8n-templates"; Flags: ignoreversion recursesubdirs createallsubdirs

; The plain-text note that sits beside the installer, kept with the installed
; copy too so the bin folders explain themselves.
Source: "distribution\README.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall skipifsilent
