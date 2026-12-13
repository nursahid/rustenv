@echo off
rem RustEnv launcher for OpenClaw
rem Put the OpenClaw program in this folder as openclaw.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0openclaw.exe" %*
