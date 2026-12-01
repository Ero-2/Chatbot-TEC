# Desinstala TecBot (app + CLI).
# Uso (dentro del repositorio):  powershell -ExecutionPolicy Bypass -File uninstall.ps1
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:LOCALAPPDATA 'TecBot'
$un  = Join-Path $dir 'uninstall.exe'

if (Test-Path $un) { Start-Process $un -ArgumentList '/S' -Wait } else { Write-Host 'TecBot no estaba instalado.' }

$path = ([Environment]::GetEnvironmentVariable('Path', 'User') -split ';' | Where-Object { $_ -and $_ -ne $dir }) -join ';'
[Environment]::SetEnvironmentVariable('Path', $path, 'User')
Write-Host 'TecBot desinstalado.' -ForegroundColor Green
