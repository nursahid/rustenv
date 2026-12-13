@echo off
rem RustEnv launcher for PHP
rem Put the PHP program in this folder as php.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0php.exe" %*
