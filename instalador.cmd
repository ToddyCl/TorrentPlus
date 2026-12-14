@echo off
setlocal EnableExtensions
title Torrent+ - Instalador
color 07

set "REPO=ToddyCl/TorrentPlus"
set "ARIA2_URL=https://github.com/aria2/aria2/releases/download/release-1.37.0/aria2-1.37.0-win-64bit-build1.zip"
set "ARIA2_SHA=be2099c214f63a3cb4954b09a0becd6e2e34660b886d4c898d260febfe9d70c2"
set "CHOICE_FILE=%TEMP%\torrentplus-choice.txt"

set "DEST=%~1"
if "%DEST%"=="" set "DEST=%LOCALAPPDATA%\TorrentPlus"

rem TP_CHOICE=install|skip saltea la ventana (instalacion silenciosa).
set "CHOICE=%TP_CHOICE%"
if not defined CHOICE call :ask_aria2
if not defined CHOICE exit /b 1

if /i "%CHOICE%"=="install" (
    call :install_aria2
    if errorlevel 1 goto :fail
)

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
 "$exe = Join-Path '%DEST%' 'Torrent+.exe';" ^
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

rem ---------------------------------------------------------------- ventana
:ask_aria2
del "%CHOICE_FILE%" >nul 2>&1
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
 "Add-Type -AssemblyName System.Windows.Forms;" ^
 "Add-Type -AssemblyName System.Drawing;" ^
 "Set-Content -LiteralPath '%CHOICE_FILE%' -Value 'skip' -Encoding ascii;" ^
 "$f = New-Object System.Windows.Forms.Form;" ^
 "$f.Text = 'Torrent+'; $f.ClientSize = '400,200'; $f.StartPosition = 'CenterScreen'; $f.FormBorderStyle = 'FixedDialog'; $f.MaximizeBox = $false; $f.MinimizeBox = $false;" ^
 "$t = New-Object System.Windows.Forms.Label; $t.Text = 'Tienes aria2c?'; $t.Font = New-Object System.Drawing.Font('Segoe UI',16,[System.Drawing.FontStyle]::Bold); $t.SetBounds(22,18,360,34); $f.Controls.Add($t);" ^
 "$s = New-Object System.Windows.Forms.Label; $s.Text = 'Sin aria2c, Torrent+ no puede descargar nada.'; $s.SetBounds(24,58,360,44); $f.Controls.Add($s);" ^
 "$b1 = New-Object System.Windows.Forms.Button; $b1.Text = 'Instalar'; $b1.SetBounds(40,132,150,36); $f.Controls.Add($b1);" ^
 "$b2 = New-Object System.Windows.Forms.Button; $b2.Text = 'Ya lo tengo'; $b2.SetBounds(210,132,150,36); $f.Controls.Add($b2);" ^
 "$b1.Add_Click({ Set-Content -LiteralPath '%CHOICE_FILE%' -Value 'install' -Encoding ascii; $f.Close() });" ^
 "$b2.Add_Click({ $f.Close() });" ^
 "[void]$f.ShowDialog()"
if exist "%CHOICE_FILE%" set /p CHOICE=<"%CHOICE_FILE%"
del "%CHOICE_FILE%" >nul 2>&1
exit /b 0

rem ---------------------------------------------------------------- aria2c
:install_aria2
echo.
echo  Descargando aria2c 1.37.0 oficial...
if not exist "%DEST%\resources" mkdir "%DEST%\resources" || exit /b 1
set "ZIP=%TEMP%\torrentplus-aria2.zip"
set "UNPACK=%TEMP%\torrentplus-aria2"
del "%ZIP%" >nul 2>&1
rd /s /q "%UNPACK%" >nul 2>&1
mkdir "%UNPACK%" >nul 2>&1
curl -L --fail --silent --show-error -o "%ZIP%" "%ARIA2_URL%" || exit /b 1
tar -xf "%ZIP%" -C "%UNPACK%" || exit /b 1
copy /y "%UNPACK%\aria2-1.37.0-win-64bit-build1\aria2c.exe" "%DEST%\resources\aria2c.exe" >nul || exit /b 1
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
 "$h = (Get-FileHash -LiteralPath '%DEST%\resources\aria2c.exe' -Algorithm SHA256).Hash.ToLower();" ^
 "if ($h -ne '%ARIA2_SHA%') { Remove-Item -LiteralPath '%DEST%\resources\aria2c.exe' -Force; throw 'aria2c descargado no coincide con el oficial.' }"
if errorlevel 1 exit /b 1
del "%ZIP%" >nul 2>&1
rd /s /q "%UNPACK%" >nul 2>&1
echo  aria2c instalado en "%DEST%\resources".
exit /b 0

:fail
echo.
echo  ERROR: no se pudo instalar. Revisa la conexion, o mira si el
echo  antivirus bloqueo la descarga.
echo.
pause
exit /b 1
