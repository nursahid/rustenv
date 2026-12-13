@echo off
rem RustEnv launcher for PostgreSQL
rem Put the PostgreSQL program in this folder as postgresql.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0postgresql.exe" %*
