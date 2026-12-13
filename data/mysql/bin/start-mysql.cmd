@echo off
rem RustEnv launcher for MySQL
rem Put the MySQL program in this folder as mysql.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0mysql.exe" %*
