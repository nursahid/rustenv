@echo off
rem RustEnv launcher for Rust
rem Put the Rust program in this folder as rust.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0rust.exe" %*
