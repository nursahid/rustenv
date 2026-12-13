@echo off
rem RustEnv launcher for ZincSearch
rem Put the ZincSearch program in this folder as zincsearch.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0zincsearch.exe" %*
