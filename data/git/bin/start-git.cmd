@echo off
rem RustEnv launcher for Git
rem Put the Git program in this folder as git.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0git.exe" %*
