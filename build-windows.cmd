@echo off
setlocal
cd /d "%~dp0"
set "CARGO_TARGET_DIR=%CD%\target"
set "DEST=%CD%\dist\Synora"
where cargo.exe >nul 2>nul
if errorlevel 1 (
  echo Cargo is missing. Install Rust and the C++ Build Tools as described in README.md.
  exit /b 1
)
cargo test --locked --target x86_64-pc-windows-msvc || exit /b 1
cargo build --release --locked --target x86_64-pc-windows-msvc || exit /b 1
if exist "%DEST%\data" (
  echo Existing user data in dist\Synora. Move this directory out of dist before packaging.
  exit /b 1
)
if not exist "%DEST%" mkdir "%DEST%"
copy /Y "target\x86_64-pc-windows-msvc\release\synora.exe" "%DEST%\Synora.exe" >nul || exit /b 1
copy /Y HUONG-DAN.txt "%DEST%\" >nul || exit /b 1
xcopy /E /I /Q /Y notices "%DEST%\notices" >nul || exit /b 1
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; $dir=$env:DEST; $hash=(Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $dir 'Synora.exe')).Hash.ToLower(); Set-Content -Encoding ASCII -LiteralPath (Join-Path $dir 'SHA256SUMS.txt') -Value ($hash+'  Synora.exe'); Compress-Archive -LiteralPath $dir -DestinationPath 'dist\Synora-Windows-x64-Portable-v0.4.0.zip' -Force" || exit /b 1
echo Created dist\Synora-Windows-x64-Portable-v0.4.0.zip
