# Instalador de TecBot (app de escritorio + CLI) desde GitHub Releases.
# Uso:  irm https://raw.githubusercontent.com/Ero-2/Chatbot-TEC/main/install.ps1 | iex
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$repo = 'Ero-2/Chatbot-TEC'
$dir  = Join-Path $env:LOCALAPPDATA 'TecBot'

Write-Host '==> Buscando la última versión de TecBot...' -ForegroundColor Cyan
$rel = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers @{ 'User-Agent' = 'tecbot-installer' }
$setup = $rel.assets | Where-Object name -like '*setup.exe' | Select-Object -First 1
if (-not $setup) { throw "No se encontró el instalador en la release $($rel.tag_name)." }

$tmp = Join-Path $env:TEMP $setup.name
Write-Host "==> Descargando $($setup.name) ($($rel.tag_name))..." -ForegroundColor Cyan
Invoke-WebRequest $setup.browser_download_url -OutFile $tmp

# Instalador NSIS silencioso, por usuario: no requiere administrador. Incluye tecbot.exe y tecbot-cli.exe.
Write-Host '==> Instalando...' -ForegroundColor Cyan
Start-Process $tmp -ArgumentList '/S' -Wait
Remove-Item $tmp -Force
if (-not (Test-Path (Join-Path $dir 'tecbot.exe'))) { throw "La instalación falló: no existe $dir\tecbot.exe" }

# Carpeta de instalación al PATH del usuario para poder usar `tecbot-cli`
$path = [Environment]::GetEnvironmentVariable('Path', 'User')
if (($path -split ';') -notcontains $dir) {
    [Environment]::SetEnvironmentVariable('Path', "$path;$dir".Trim(';'), 'User')
    $env:Path += ";$dir"
}

Write-Host ''
Write-Host "TecBot $($rel.tag_name) instalado en $dir" -ForegroundColor Green
Write-Host '  - App:  búscala como "TecBot" en el menú Inicio'
Write-Host '  - CLI:  abre una terminal nueva y ejecuta  tecbot-cli'
