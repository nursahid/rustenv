# Mendaftarkan rust-automator sebagai tugas Task Scheduler yang berjalan saat Anda logon.
# Jalankan dari PowerShell di folder yang berisi rust-automator.exe, config\ dan .env:
#   powershell -ExecutionPolicy Bypass -File .\deploy\install-windows-task.ps1
# Hapus lagi dengan: Unregister-ScheduledTask -TaskName "rust-automator" -Confirm:$false

param(
    [string]$WorkDir = (Get-Location).Path,
    [string]$TaskName = "rust-automator"
)

$exe = Join-Path $WorkDir "rust-automator.exe"
if (-not (Test-Path $exe)) {
    $exe = Join-Path $WorkDir "target\release\rust-automator.exe"
}
if (-not (Test-Path $exe)) {
    Write-Error "rust-automator.exe tidak ditemukan. Jalankan 'cargo build --release' dulu."
    exit 1
}

$action   = New-ScheduledTaskAction -Execute $exe -Argument "serve" -WorkingDirectory $WorkDir
$trigger  = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
            -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1) -ExecutionTimeLimit ([TimeSpan]::Zero)

Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger -Settings $settings `
    -Description "Rust AI Automation Engine (webhook, cron, file watcher)" -Force | Out-Null

Write-Host "Tugas '$TaskName' terdaftar. Menjalankan sekarang..."
Start-ScheduledTask -TaskName $TaskName
Write-Host "Cek: http://127.0.0.1:8088/health"
