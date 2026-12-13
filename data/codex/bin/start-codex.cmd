@echo off
rem RustEnv launcher for Codex CLI
rem Put the Codex CLI program in this folder as codex.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0codex.exe" %*
