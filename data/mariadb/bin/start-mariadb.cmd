@echo off
rem RustEnv launcher for MariaDB
rem Put the MariaDB program in this folder as mariadb.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0mariadb.exe" %*
