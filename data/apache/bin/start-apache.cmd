@echo off
rem RustEnv launcher for Apache
rem Put the Apache program in this folder as apache.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0apache.exe" %*
