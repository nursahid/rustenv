@echo off
rem RustEnv launcher for FrankenPHP
rem Put the FrankenPHP program in this folder as frankenphp.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0frankenphp.exe" %*
