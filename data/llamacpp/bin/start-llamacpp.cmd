@echo off
rem RustEnv launcher for llama.cpp
rem Put the llama.cpp program in this folder as llamacpp.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0llamacpp.exe" %*
