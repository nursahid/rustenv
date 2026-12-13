@echo off
rem RustEnv launcher for RabbitMQ
rem Put the RabbitMQ program in this folder as rabbitmq.exe, then run this file.
setlocal
chcp 65001 >NUL
"%~dp0rabbitmq.exe" %*
