@echo off
rem RustEnv launcher for Python
rem Put the Python program in this folder as python.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0python.exe" %*
