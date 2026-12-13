@echo off
rem RustEnv launcher for Typesense
rem Put the Typesense program in this folder as typesense.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0typesense.exe" %*
