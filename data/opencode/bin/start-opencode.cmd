@echo off
rem RustEnv launcher for OpenCode
rem Put the OpenCode program in this folder as opencode.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0opencode.exe" %*
