@echo off
setlocal EnableExtensions
title Torrent+ - Instalador
color 07

set "REPO=ToddyCl/TorrentPlus"

set "DEST=%~1"
if "%DEST%"=="" set "DEST=%LOCALAPPDATA%\TorrentPlus"

echo.
echo  Instalando Torrent+ en:
echo  %DEST%
echo.

if not exist "%DEST%" mkdir "%DEST%" || goto :fail

powershell -NoProfile -ExecutionPolicy Bypass -Command ^
 "$ErrorActionPreference = 'Stop';" ^
 "$api = 'https://api.github.com/repos/%REPO%/releases/latest';" ^
 "$rel = Invoke-RestMethod $api -Headers @{ 'User-Agent' = 'TorrentPlus-installer' };" ^
 "$asset = $rel.assets | Where-Object { $_.name -like '*.exe' -and $_.digest } | Select-Object -First 1;" ^
 "if (-not $asset) { throw 'La ultima version no tiene un .exe verificable.' };" ^
 "$exe = Join-Path $env:DEST 'Torrent+.exe';" ^
 "Invoke-WebRequest $asset.browser_download_url -OutFile $exe -UseBasicParsing;" ^
 "$hash = (Get-FileHash $exe -Algorithm SHA256).Hash.ToLower();" ^
 "if (('sha256:' + $hash) -ne $asset.digest.ToLower()) { Remove-Item $exe -Force; throw 'El SHA-256 no coincide con GitHub.' };" ^
 "Unblock-File $exe;" ^
 "Write-Host ('  Version ' + $rel.tag_name + ' descargada y verificada (SHA-256).') -ForegroundColor Green"

if errorlevel 1 goto :fail

echo.
echo  Listo. Si Windows muestra "Windows protegio tu PC", usa
echo  "Mas informacion" -^> "Ejecutar de todas formas".
echo.
start "" "%DEST%\Torrent+.exe"
exit /b 0

:fail
echo.
echo  ERROR: no se pudo instalar. Revisa la conexion, o mira si el
echo  antivirus bloqueo la descarga.
echo.
pause
exit /b 1
