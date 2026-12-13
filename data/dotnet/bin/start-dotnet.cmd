@echo off
rem RustEnv launcher for .NET
rem Put the .NET program in this folder as dotnet.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0dotnet.exe" %*
