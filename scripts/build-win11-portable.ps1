param(
    [string]$OutDir = "win11/ShowMeTheStock-Win11"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Write-Host "==> cargo build --release -p wb-app"
cargo build --release -p wb-app

$OutDir = Join-Path $root $OutDir
$diag = Join-Path $OutDir "diagnostics"
New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
New-Item -ItemType Directory -Path $diag -Force | Out-Null

# 清理旧布局，主目录只留“一键启动”需要的东西
foreach ($stale in @(
    "wb-cli.exe",
    "Start-ShowMeTheStock.bat",
    "Check-Pipeline.bat",
    "Stop-ShowMeTheStock.bat"
)) {
    Remove-Item (Join-Path $OutDir $stale) -Force -ErrorAction SilentlyContinue
}

Copy-Item "target/release/wb-app.exe" (Join-Path $OutDir "wb-app.exe") -Force
Copy-Item "target/release/wb-cli.exe" (Join-Path $diag "wb-cli.exe") -Force
Copy-Item "crates/wb-app/icons/icon.ico" (Join-Path $OutDir "ShowMeTheStock.ico") -Force

# 一键启动快捷方式
$ws = New-Object -ComObject WScript.Shell
$lnkPath = Join-Path $OutDir "ShowMeTheStock.lnk"
$sc = $ws.CreateShortcut($lnkPath)
$sc.TargetPath = Join-Path $OutDir "wb-app.exe"
$sc.WorkingDirectory = $OutDir
$sc.IconLocation = (Join-Path $OutDir "ShowMeTheStock.ico")
$sc.Description = "ShowMeTheStock"
$sc.Save()

# 诊断脚本（普通使用不需要）
$checkBat = @(
    '@echo off',
    'cd /d "%~dp0"',
    'echo == ShowMeTheStock pipeline check ==',
    'wb-cli.exe --doctor',
    'echo.',
    'set /p MODE=Run pipeline? type ingest/quotes/positions/reco/fallback (Enter=skip): ',
    'if /I "%MODE%"=="y" set MODE=ingest',
    'if /I "%MODE%"=="n" set MODE=',
    'if not "%MODE%"=="" wb-cli.exe --pipeline %MODE%',
    'echo.',
    'pause'
)
$checkBat | Set-Content -Path (Join-Path $diag "Check-Pipeline.bat") -Encoding ASCII

$stopBat = @(
    '@echo off',
    'cd /d "%~dp0"',
    'echo == stopping ShowMeTheStock ==',
    'wb-cli.exe --stop',
    'taskkill /IM wb-app.exe /F >nul 2>&1',
    'echo done.',
    'pause'
)
$stopBat | Set-Content -Path (Join-Path $diag "Stop-ShowMeTheStock.bat") -Encoding ASCII

# README：UTF-8 BOM，记事本正常显示中文
$readmeSrc = Join-Path $PSScriptRoot "README-win11.txt"
$readmeText = [System.IO.File]::ReadAllText($readmeSrc, [System.Text.Encoding]::UTF8)
[System.IO.File]::WriteAllText(
    (Join-Path $OutDir "README.txt"),
    $readmeText,
    (New-Object System.Text.UTF8Encoding($true))
)

$zip = "win11/ShowMeTheStock-Win11.zip"
Remove-Item $zip -ErrorAction SilentlyContinue
Compress-Archive -Path (Join-Path $OutDir "*") -DestinationPath $zip -Force
Write-Host "==> done: $zip"
