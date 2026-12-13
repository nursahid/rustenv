@echo off
rem RustEnv launcher for Antigravity CLI
rem Put the Antigravity CLI program in this folder as antigravity.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0antigravity.exe" %*
