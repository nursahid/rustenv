@echo off
rem RustEnv launcher for Bun
rem Put the Bun program in this folder as bun.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0bun.exe" %*
