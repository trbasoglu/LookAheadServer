@echo off
rem LookAhead kurulum paketini derler: dist\LookAhead-Setup-<surum>.exe
rem Ornekler: build-installer.cmd   build-installer.cmd -SkipBuild
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build-installer.ps1" %*
set RC=%ERRORLEVEL%
if not "%LOOKAHEAD_NO_PAUSE%"=="1" pause
exit /b %RC%
