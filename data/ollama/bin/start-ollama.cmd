@echo off
rem RustEnv launcher for Ollama
rem Put the Ollama program in this folder as ollama.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0ollama.exe" %*
