@echo off
rem LookAhead kurulumu. Ornekler: install.cmd   install.cmd -SkipBuild   install.cmd -Uninstall
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install-windows.ps1" %*
set RC=%ERRORLEVEL%
if not "%LOOKAHEAD_NO_PAUSE%"=="1" pause
exit /b %RC%
