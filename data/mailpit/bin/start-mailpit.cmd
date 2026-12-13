@echo off
rem RustEnv launcher for MailPit
rem Put the MailPit program in this folder as mailpit.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0mailpit.exe" %*
