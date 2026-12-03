[CmdletBinding()]
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "Programs\Hue Studio"),
    [switch]$DesktopShortcut,
    [switch]$StartWithWindows,
    [switch]$NoLaunch,
    [switch]$Rebuild
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$BinarySrc = Join-Path $RepoRoot "target\release\hue-gpui.exe"
$IconSrc = Join-Path $RepoRoot "assets\icon.ico"

if ($Rebuild -or -not (Test-Path $BinarySrc)) {
    Write-Host "Building Hue Studio release binary..." -ForegroundColor Cyan
    Push-Location $RepoRoot
    try {
        cargo build --release
        if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }
    } finally {
        Pop-Location
    }
}

# Stop running instance so we can overwrite cleanly
$running = Get-Process -Name "hue-gpui" -ErrorAction SilentlyContinue
if ($running) {
    Write-Host "Stopping running Hue Studio..." -ForegroundColor Yellow
    $running | Stop-Process -Force
    Start-Sleep -Milliseconds 400
}

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

$InstalledExe = Join-Path $InstallDir "hue-gpui.exe"
$InstalledIcon = Join-Path $InstallDir "icon.ico"
Copy-Item -Path $BinarySrc -Destination $InstalledExe -Force
if (Test-Path $IconSrc) {
    Copy-Item -Path $IconSrc -Destination $InstalledIcon -Force
}

# Write uninstaller script
$UninstallScript = Join-Path $InstallDir "uninstall.ps1"
@"
`$ErrorActionPreference = 'SilentlyContinue'
Get-Process -Name 'hue-gpui' | Stop-Process -Force
Start-Sleep -Milliseconds 400
Remove-Item -Path (Join-Path `$env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Hue Studio.lnk') -Force
Remove-Item -Path (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Hue Studio.lnk') -Force
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'HueStudio'
Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\HueStudio' -Recurse -Force
Remove-Item -Path '$InstallDir' -Recurse -Force
"@ | Set-Content -Path $UninstallScript -Encoding UTF8

# Create Start Menu shortcut
$WshShell = New-Object -ComObject WScript.Shell
$StartMenuShortcut = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Hue Studio.lnk"
$sc = $WshShell.CreateShortcut($StartMenuShortcut)
$sc.TargetPath = $InstalledExe
$sc.WorkingDirectory = $InstallDir
$sc.Description = "Hue Studio - Philips Hue desktop & tray client"
if (Test-Path $InstalledIcon) { $sc.IconLocation = $InstalledIcon }
$sc.Save()

if ($DesktopShortcut) {
    $DesktopPath = Join-Path ([Environment]::GetFolderPath("Desktop")) "Hue Studio.lnk"
    $dsc = $WshShell.CreateShortcut($DesktopPath)
    $dsc.TargetPath = $InstalledExe
    $dsc.WorkingDirectory = $InstallDir
    $dsc.Description = "Hue Studio - Philips Hue desktop & tray client"
    if (Test-Path $InstalledIcon) { $dsc.IconLocation = $InstalledIcon }
    $dsc.Save()
}

if ($StartWithWindows) {
    Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" `
        -Name "HueStudio" -Value "`"$InstalledExe`""
}

# Register in Windows Apps & Features (Add or Remove Programs)
$UninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\HueStudio"
New-Item -Path $UninstallKey -Force | Out-Null
$sizeKB = [int]((Get-Item $InstalledExe).Length / 1KB)
Set-ItemProperty -Path $UninstallKey -Name "DisplayName" -Value "Hue Studio"
Set-ItemProperty -Path $UninstallKey -Name "DisplayVersion" -Value "0.1.0"
Set-ItemProperty -Path $UninstallKey -Name "Publisher" -Value "Alek Angelov"
Set-ItemProperty -Path $UninstallKey -Name "InstallLocation" -Value $InstallDir
Set-ItemProperty -Path $UninstallKey -Name "DisplayIcon" -Value $InstalledExe
Set-ItemProperty -Path $UninstallKey -Name "EstimatedSize" -Value $sizeKB -Type DWord
Set-ItemProperty -Path $UninstallKey -Name "NoModify" -Value 1 -Type DWord
Set-ItemProperty -Path $UninstallKey -Name "NoRepair" -Value 1 -Type DWord
Set-ItemProperty -Path $UninstallKey -Name "UninstallString" `
    -Value "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$UninstallScript`""

Write-Host "Installed Hue Studio to $InstallDir" -ForegroundColor Green
Write-Host "Start Menu shortcut created: $StartMenuShortcut" -ForegroundColor Green

if (-not $NoLaunch) {
    Start-Process -FilePath $InstalledExe -WorkingDirectory $InstallDir
}
