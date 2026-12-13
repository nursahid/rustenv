@echo off
rem RustEnv launcher for Claude Code
rem Put the Claude Code program in this folder as claudecode.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0claudecode.exe" %*
