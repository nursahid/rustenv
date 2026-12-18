<?php
header('Content-Type: application/json; charset=utf-8');
echo json_encode([
    'site' => 'api.test',
    'status' => 'ok',
    'protocol' => (!empty($_SERVER['HTTPS']) && $_SERVER['HTTPS'] !== 'off') ? 'https' : 'http',
    'php_version' => PHP_VERSION,
    'server' => 'RustEnv Nginx + PHP-CGI',
    'time' => date('c'),
], JSON_PRETTY_PRINT);
