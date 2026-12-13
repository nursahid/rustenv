@echo off
rem RustEnv launcher for Hermes
rem Put the Hermes program in this folder as hermes.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0hermes.exe" %*
