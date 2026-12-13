@echo off
rem RustEnv launcher for Cloudflared
rem Put the Cloudflared program in this folder as cloudflared.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0cloudflared.exe" %*
