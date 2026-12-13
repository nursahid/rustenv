@echo off
rem RustEnv launcher for Podman
rem Put the Podman program in this folder as podman.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0podman.exe" %*
