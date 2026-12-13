@echo off
rem RustEnv launcher for FTP Server
rem Put the FTP Server program in this folder as ftpsrv.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0ftpsrv.exe" %*
