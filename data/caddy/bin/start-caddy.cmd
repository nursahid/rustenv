@echo off
rem RustEnv launcher for Caddy
rem Put the Caddy program in this folder as caddy.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0caddy.exe" %*
