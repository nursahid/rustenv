@echo off
rem RustEnv launcher for Consul
rem Put the Consul program in this folder as consul.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0consul.exe" %*
