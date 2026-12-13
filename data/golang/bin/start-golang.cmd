@echo off
rem RustEnv launcher for Go
rem Put the Go program in this folder as golang.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0golang.exe" %*
