@echo off
rem RustEnv launcher for Memcached
rem Put the Memcached program in this folder as memcached.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0memcached.exe" %*
