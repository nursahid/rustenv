@echo off
rem RustEnv launcher for n8n
rem Put the n8n program in this folder as n8n.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0n8n.exe" %*
