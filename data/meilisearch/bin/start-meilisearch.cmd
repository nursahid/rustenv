@echo off
rem RustEnv launcher for MeiliSearch
rem Put the MeiliSearch program in this folder as meilisearch.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0meilisearch.exe" %*
