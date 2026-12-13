@echo off
rem RustEnv launcher for MinIO
rem Put the MinIO program in this folder as minio.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0minio.exe" %*
