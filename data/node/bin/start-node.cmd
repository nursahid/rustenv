@echo off
rem RustEnv launcher for Node.js
rem Put the Node.js program in this folder as node.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0node.exe" %*
