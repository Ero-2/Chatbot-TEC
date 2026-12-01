# Desinstala TecBot (app + CLI).
# Uso:  irm https://raw.githubusercontent.com/Ero-2/Chatbot-TEC/main/uninstall.ps1 | iex
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:LOCALAPPDATA 'TecBot'
$un  = Join-Path $dir 'uninstall.exe'

if (Test-Path $un) { Start-Process $un -ArgumentList '/S' -Wait } else { Write-Host 'TecBot no estaba instalado.' }

$path = ([Environment]::GetEnvironmentVariable('Path', 'User') -split ';' | Where-Object { $_ -and $_ -ne $dir }) -join ';'
[Environment]::SetEnvironmentVariable('Path', $path, 'User')
Write-Host 'TecBot desinstalado.' -ForegroundColor Green
