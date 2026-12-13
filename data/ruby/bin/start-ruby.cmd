@echo off
rem RustEnv launcher for Ruby
rem Put the Ruby program in this folder as ruby.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0ruby.exe" %*
