@echo off
rem RustEnv launcher for DNS Server
rem Put the DNS Server program in this folder as dns.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0dns.exe" %*
