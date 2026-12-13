@echo off
rem RustEnv launcher for Deno
rem Put the Deno program in this folder as deno.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0deno.exe" %*
