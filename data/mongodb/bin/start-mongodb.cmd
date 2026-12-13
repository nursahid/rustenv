@echo off
rem RustEnv launcher for MongoDB
rem Put the MongoDB program in this folder as mongodb.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0mongodb.exe" %*
