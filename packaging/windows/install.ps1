# Installs the Timetrace build next to this script into the current user's
# profile and adds a Start Menu shortcut. No administrator rights required.
#
#   powershell -ExecutionPolicy Bypass -File install.ps1
#
# Pass -NoLaunch to skip starting the app after the copy.

param(
    [string]$Dist = $PSScriptRoot,
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "Programs\Timetrace"),
    [switch]$NoLaunch
)

$ErrorActionPreference = "Stop"

$files = @(
    "Timetrace.exe",
    "timetrace-engine.exe",
    "timetrace-desktop.exe"
)

foreach ($file in $files) {
    if (-not (Test-Path (Join-Path $Dist $file))) {
        throw "Missing $file in $Dist; run scripts/build-windows.sh first."
    }
}

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

# A running engine keeps the executables open; stop the old instance before
# swapping the files. The next launch picks up the new build.
foreach ($name in @("Timetrace", "timetrace-engine", "timetrace-desktop")) {
    Get-Process -Name $name -ErrorAction SilentlyContinue |
        Stop-Process -Force -ErrorAction SilentlyContinue
}
Start-Sleep -Milliseconds 400

foreach ($file in $files) {
    Copy-Item (Join-Path $Dist $file) (Join-Path $InstallDir $file) -Force
}

$exe = Join-Path $InstallDir "Timetrace.exe"
$startMenu = [Environment]::GetFolderPath("Programs")
$shortcutPath = Join-Path $startMenu "Timetrace.lnk"
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = $InstallDir
$shortcut.IconLocation = "$exe,0"
$shortcut.Description = "Timetrace - personal time diary"
$shortcut.Save()

Write-Host "Installed to $InstallDir"
Write-Host "Start Menu shortcut: $shortcutPath"

if (-not $NoLaunch) {
    Start-Process -FilePath $exe -WorkingDirectory $InstallDir
}
