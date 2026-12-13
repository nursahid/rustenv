@echo off
rem RustEnv launcher for Java
rem Put the Java program in this folder as java.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0java.exe" %*
