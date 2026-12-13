@echo off
rem RustEnv launcher for Flutter
rem Put the Flutter program in this folder as flutter.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0flutter.exe" %*
