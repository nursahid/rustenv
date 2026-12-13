@echo off
rem RustEnv launcher for Elasticsearch
rem Put the Elasticsearch program in this folder as elasticsearch.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0elasticsearch.exe" %*
