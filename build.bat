@echo off
rem Builds the release files into release\: PrepKit-<version>-setup.exe (the app and the CLI) and prepkit-cli.exe (the
rem CLI on its own). For a local try and for the release workflow, which signs the installer. Needs Rust and NSIS
rem (nsis.sourceforge.io).
setlocal
cd /d "%~dp0"

set "NSIS=%ProgramFiles(x86)%\NSIS\makensis.exe"
if not exist "%NSIS%" (
  echo NSIS isn't installed: get it from nsis.sourceforge.io, then run this again.
  goto :fail
)
for /f "tokens=2 delims== " %%v in ('findstr /b /c:"version = " app\Cargo.toml') do set "VERSION=%%~v"

cargo build --locked --release -p prepkit-cli || goto :fail
rem From its own folder, whose rust-toolchain.toml picks the Rust it needs.
pushd app
cargo build --locked --release --features installed || (popd & goto :fail)
popd

if not exist release mkdir release
copy /y target\release\prepkit-cli.exe release\prepkit-cli.exe >nul || goto :fail
"%NSIS%" /V2 /INPUTCHARSET UTF8 "/DVERSION=%VERSION%" "/DPROGRAM=%CD%\app\target\release\prepkit.exe" ^
  "/DCLI=%CD%\release\prepkit-cli.exe" ^
  "/DOUTPUT=%CD%\release\PrepKit-%VERSION%-setup.exe" app\build\installer.nsi || goto :fail

echo.
echo Built release\PrepKit-%VERSION%-setup.exe and release\prepkit-cli.exe
exit /b 0

:fail
echo Build failed.
if not defined CI pause
exit /b 1
