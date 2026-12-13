@echo off
rem RustEnv launcher for Nginx
rem Put the Nginx program in this folder as nginx.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0nginx.exe" %*
