@echo off
rem Builds and runs PrepKit from this folder (needs Rust, rustup.rs). It shares its settings with an installed PrepKit and
rem only one runs at a time, so one that's running, in the tray too, is asked to quit first: it says so itself when a
rem tool is still at work.
cd /d "%~dp0app"

call :running
if errorlevel 1 goto start
if not exist target\debug\prepkit.exe cargo build
if not exist target\debug\prepkit.exe goto failed
echo Another PrepKit is running. Asking it to quit...
target\debug\prepkit.exe --pick=quit
for /l %%i in (1,1,10) do (
  call :running
  if errorlevel 1 goto start
  "%SystemRoot%\System32\ping.exe" -n 2 127.0.0.1 >nul
)
echo.
echo It's still running: quit it from its tray icon, then start this again.
pause
exit /b 1

:start
cargo run
if not errorlevel 1 exit /b 0

:failed
echo.
echo PrepKit dev failed. See the messages above.
pause
exit /b 1

:running
"%SystemRoot%\System32\tasklist.exe" /fi "imagename eq prepkit.exe" /nh 2>nul | "%SystemRoot%\System32\find.exe" /i "prepkit.exe" >nul
exit /b
