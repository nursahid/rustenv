@echo off
rem RustEnv launcher for GitHub Copilot CLI
rem Put the GitHub Copilot CLI program in this folder as copilotcli.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0copilotcli.exe" %*
