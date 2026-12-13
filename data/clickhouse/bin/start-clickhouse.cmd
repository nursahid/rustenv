@echo off
rem RustEnv launcher for ClickHouse
rem Put the ClickHouse program in this folder as clickhouse.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0clickhouse.exe" %*
