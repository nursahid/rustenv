@echo off
rem RustEnv launcher for Redis
rem Put the Redis program in this folder as redis.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0redis.exe" %*
