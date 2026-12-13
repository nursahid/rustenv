@echo off
rem RustEnv launcher for Gradle
rem Put the Gradle program in this folder as gradle.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0gradle.exe" %*
