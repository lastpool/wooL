@echo off
setlocal
title wooL - Series S (Keyboard + Mouse)
set "WOOL_ROOT=%~dp0"
if "%WOOL_ROOT:~-1%"=="\" set "WOOL_ROOT=%WOOL_ROOT:~0,-1%"

if not exist "%WOOL_ROOT%\game-dir.txt" (
    echo ERROR: game-dir.txt not found!
    echo Please run 1-Select-Game-Folder.bat first to choose your game folder.
    pause
    exit /b 1
)

rem game-dir.txt is UTF-8 (written by 1-Select-Game-Folder.bat): read it with code page 65001, then restore.
set "WOOL_OLD_CP="
for /f "tokens=2 delims=:." %%c in ('chcp') do set /a "WOOL_OLD_CP=%%c"
chcp 65001 >nul
set /p "WOOL_GAME_DIR="<"%WOOL_ROOT%\game-dir.txt"
if defined WOOL_OLD_CP chcp %WOOL_OLD_CP% >nul
set "WOOL_GAME_DIR=%WOOL_GAME_DIR:"=%"
if "%WOOL_GAME_DIR:~-1%"=="\" set "WOOL_GAME_DIR=%WOOL_GAME_DIR:~0,-1%"
set "WOOL_GAME_EXE=%WOOL_GAME_DIR%\game_scarlett_master.exe"

if not exist "%WOOL_GAME_EXE%" (
    echo ERROR: game_scarlett_master.exe not found at:
    echo   %WOOL_GAME_EXE%
    echo Please re-run 1-Select-Game-Folder.bat and pick the correct folder.
    pause
    exit /b 1
)

if not exist "%WOOL_ROOT%\cache" mkdir "%WOOL_ROOT%\cache"
if not exist "%WOOL_ROOT%\data" mkdir "%WOOL_ROOT%\data"
if not exist "%WOOL_ROOT%\logs" mkdir "%WOOL_ROOT%\logs"
if not exist "%WOOL_ROOT%\mods" mkdir "%WOOL_ROOT%\mods"

set "WOOL_CACHE_DIR=%WOOL_ROOT%\cache"
set "WOOL_DATA_DIR=%WOOL_ROOT%\data"
set "WOOL_DLSS_PATH=%WOOL_ROOT%\bin\dlss"
set "WOOL_FSR_PATH=%WOOL_ROOT%\bin\fsr"
set "WOOL_SHADER_REPLACE=%WOOL_ROOT%\bin\shader-replace"
set "WOOL_CONTROLS=mnk"
set "WOOL_CONTROLS_INI=%WOOL_ROOT%\controls.ini"
set "WOOL_PROMPTS=keys"
set "WOOL_MOUSE_CAMERA=direct"
set "WOOL_KEYBOARD_DRIVING=1"
set "WOOL_VEHICLE_AUTO_CENTER=0"
set "WOOL_DISPLAY_MODE=borderless"
set "WOOL_PRELOAD_THREADS=high"

echo Starting wooL (Series S, Keyboard + Mouse)...
echo Game:     %WOOL_GAME_DIR%
echo Mode:     Keyboard + Mouse (PC key prompts, direct 1:1 mouse, keyboard driving)
echo Data:     %WOOL_DATA_DIR%
echo Cache:    %WOOL_CACHE_DIR%
echo In-game:  F1 = Settings, F2 = Overlay, F3 = 1st-Person, Alt+Enter = Fullscreen
echo.

pushd "%WOOL_ROOT%"
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$log = Join-Path (Join-Path $env:WOOL_ROOT 'logs') ('wool-seriess-kbm-{0:yyyyMMdd-HHmmss}.log' -f (Get-Date)); Write-Host ('Log: ' + $log); & (Join-Path $env:WOOL_ROOT 'bin\wool.exe') run $env:WOOL_GAME_EXE --console series-s --execute 2>&1 | Tee-Object -LiteralPath $log; exit $LASTEXITCODE"
set "RC=%ERRORLEVEL%"
popd
if not "%RC%"=="0" pause
exit /b %RC%