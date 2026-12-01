# Instalador de TecBot: analiza tu equipo (estilo canirun.ai), instala la app + CLI
# y opcionalmente prepara la IA local con llama.cpp.
# Uso:  git clone https://github.com/Ero-2/Chatbot-TEC
#       cd Chatbot-TEC
#       .\install.cmd          (o: powershell -ExecutionPolicy Bypass -File install.ps1)
# -SinIA omite la pregunta de instalar llama.cpp.
param([switch]$SinIA)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$repo = 'Ero-2/Chatbot-TEC'
$dir  = Join-Path $env:LOCALAPPDATA 'TecBot'

# ---------------------------------------------------------------- utilidades de dibujo
function Banner {
    $arte = @(
        '  _____         ____        _   ',
        ' |_   _|__  ___| __ )  ___ | |_ ',
        '   | |/ _ \/ __|  _ \ / _ \| __|',
        '   | |  __/ (__| |_) | (_) | |_ ',
        '   |_|\___|\___|____/ \___/ \__|'
    )
    $colores = 'Cyan', 'Cyan', 'Blue', 'Blue', 'Magenta'
    Write-Host ''
    for ($i = 0; $i -lt $arte.Count; $i++) { Write-Host $arte[$i] -ForegroundColor $colores[$i] }
    Write-Host '   Chatbot experto de soporte tecnico - instalador' -ForegroundColor DarkGray
    Write-Host ''
}
function Paso($n, $texto) {
    Write-Host ''
    Write-Host " [$n/4] " -NoNewline -BackgroundColor Blue -ForegroundColor White
    Write-Host " $texto" -ForegroundColor White
    Write-Host (' ' + ('-' * 76)) -ForegroundColor DarkGray
}
function Barra($valor, $max, $ancho = 24) {
    $lleno = [math]::Min($ancho, [math]::Round($valor / $max * $ancho))
    Write-Host ('█' * $lleno) -NoNewline -ForegroundColor Green
    Write-Host ('░' * ($ancho - $lleno)) -NoNewline -ForegroundColor DarkGray
}
function Fila($etiqueta, $valor, $barraVal = $null, $barraMax = 1) {
    Write-Host ('  {0,-6}' -f $etiqueta) -NoNewline -ForegroundColor Cyan
    Write-Host ('{0,-52}' -f $valor) -NoNewline
    if ($null -ne $barraVal) { Barra $barraVal $barraMax }
    Write-Host ''
}
function Preguntar($texto) {
    Write-Host "  ? $texto [S/n] " -NoNewline -ForegroundColor Yellow
    $r = Read-Host
    return ($r -eq '' -or $r -match '^[sSyY]')
}

# ---------------------------------------------------------------- detección (misma lógica que src/hw.rs)
# Catálogo GGUF Q4_K_M: nombre, parámetros, repo de Hugging Face, memoria necesaria en GB.
$catalogo = @(
    @('Llama 3.2 1B Instruct',  '1B',   'bartowski/Llama-3.2-1B-Instruct-GGUF:Q4_K_M', 1.8),
    @('Qwen 2.5 1.5B Instruct', '1.5B', 'Qwen/Qwen2.5-1.5B-Instruct-GGUF:Q4_K_M', 2.1),
    @('Llama 3.2 3B Instruct',  '3B',   'bartowski/Llama-3.2-3B-Instruct-GGUF:Q4_K_M', 3.0),
    @('Phi 3.5 mini Instruct',  '3.8B', 'bartowski/Phi-3.5-mini-instruct-GGUF:Q4_K_M', 3.4),
    @('Llama 3.1 8B Instruct',  '8B',   'bartowski/Meta-Llama-3.1-8B-Instruct-GGUF:Q4_K_M', 5.9),
    @('Qwen 2.5 14B Instruct',  '14B',  'bartowski/Qwen2.5-14B-Instruct-GGUF:Q4_K_M', 10.0),
    @('Qwen 2.5 32B Instruct',  '32B',  'bartowski/Qwen2.5-32B-Instruct-GGUF:Q4_K_M', 20.9),
    @('Llama 3.3 70B Instruct', '70B',  'bartowski/Llama-3.3-70B-Instruct-GGUF:Q4_K_M', 43.5)
)

function Detectar-Equipo {
    $cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
    $ram = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB, 1)
    $gpus = @(Get-CimInstance Win32_VideoController | ForEach-Object { [pscustomobject]@{ Nombre = $_.Name; Vram = [math]::Round($_.AdapterRAM / 1GB, 1) } })
    # WMI reporta máximo 4 GB; nvidia-smi da la VRAM real.
    if (Get-Command nvidia-smi -ErrorAction SilentlyContinue) {
        foreach ($l in (nvidia-smi --query-gpu=name,memory.total --format=csv,noheader,nounits)) {
            $nombre, $mb = $l -split ','
            $g = $gpus | Where-Object { $_.Nombre -like "*$($nombre.Trim())*" } | Select-Object -First 1
            if ($g) { $g.Vram = [math]::Round([double]$mb / 1024, 1) }
        }
    }
    $dedicada = $gpus | Where-Object { $_.Nombre -match 'NVIDIA|Radeon RX|Arc' -and $_.Vram -ge 2 } | Sort-Object Vram -Descending | Select-Object -First 1
    [pscustomobject]@{ Cpu = $cpu.Name.Trim(); Hilos = $cpu.NumberOfLogicalProcessors; Ram = $ram; Gpus = $gpus; Dedicada = $dedicada }
}

function Calificar($eq) {
    $vram = 0; if ($eq.Dedicada) { $vram = $eq.Dedicada.Vram }
    foreach ($m in $catalogo) {
        $gb = $m[3]
        if ($gb -le $vram) { $donde = 'GPU'; $bw = 200 } elseif ($gb -le ($eq.Ram - 4)) { $donde = 'CPU'; $bw = 40 } else { $donde = 'No'; $bw = 0 }
        $tok = $bw / $gb * 0.6   # tokens/s ≈ ancho de banda / tamaño del modelo
        if ($donde -eq 'No') { $g = 'F' } elseif ($tok -ge 40) { $g = 'S' } elseif ($tok -ge 20) { $g = 'A' } elseif ($tok -ge 10) { $g = 'B' } elseif ($tok -ge 4) { $g = 'C' } else { $g = 'D' }
        [pscustomobject]@{ Nombre = $m[0]; Params = $m[1]; Repo = $m[2]; Gb = $gb; Donde = $donde; Tok = $tok; Grado = $g }
    }
}

function Buscar-Llama {
    $c = Get-Command llama-server -ErrorAction SilentlyContinue
    if ($c) { return $c.Source }
    Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\ggml.llamacpp*\llama-server.exe" -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
}

# ================================================================= inicio
Clear-Host
Banner

Paso 1 'Analizando tu equipo'
$eq = Detectar-Equipo
Fila 'CPU' "$($eq.Cpu) ($($eq.Hilos) hilos)"
Fila 'RAM' "$($eq.Ram) GB" $eq.Ram 64
foreach ($g in $eq.Gpus) { Fila 'GPU' "$($g.Nombre) - $($g.Vram) GB" $g.Vram 24 }

$modelos = Calificar $eq
$colorGrado = @{ S = 'DarkGreen'; A = 'DarkGreen'; B = 'Green'; C = 'DarkYellow'; D = 'DarkYellow'; F = 'DarkRed' }
Write-Host ''
Write-Host '  ¿Que IA local puede correr tu equipo?  (calificacion estilo canirun.ai)' -ForegroundColor White
Write-Host ('  {0,-3} {1,-25} {2,6} {3,9} {4,12}  {5}' -f '', 'Modelo (Q4_K_M)', 'Param.', 'Memoria', 'Velocidad', 'Corre en') -ForegroundColor DarkGray
foreach ($m in $modelos) {
    Write-Host '  ' -NoNewline
    Write-Host " $($m.Grado) " -NoNewline -BackgroundColor $colorGrado[$m.Grado] -ForegroundColor White
    $vel = '—'; if ($m.Donde -ne 'No') { $vel = '~{0:N0} tok/s' -f $m.Tok }
    $donde = @{ GPU = 'Tarjeta grafica'; CPU = 'Procesador (lento)'; No = 'No cabe' }[$m.Donde]
    Write-Host (' {0,-25} {1,6} {2,7:N1} GB {3,12}  {4}' -f $m.Nombre, $m.Params, $m.Gb, $vel, $donde)
}
Write-Host ''
Write-Host '   S A B ' -NoNewline -BackgroundColor DarkGreen -ForegroundColor White; Write-Host ' corre bien   ' -NoNewline
Write-Host ' C D ' -NoNewline -BackgroundColor DarkYellow -ForegroundColor White; Write-Host ' corre justo   ' -NoNewline
Write-Host ' F ' -NoNewline -BackgroundColor DarkRed -ForegroundColor White; Write-Host ' demasiado pesado'

# Recomendación: en GPU el más grande que quepa; en CPU el más grande de hasta 3 GB.
$rec = $modelos | Where-Object Donde -eq 'GPU' | Select-Object -Last 1
$usarGpu = [bool]$rec
if (-not $rec) { $rec = $modelos | Where-Object { $_.Donde -ne 'No' -and $_.Gb -le 3 } | Select-Object -Last 1 }
Write-Host ''
if ($rec) {
    $dondeTxt = 'el procesador'; if ($usarGpu) { $dondeTxt = 'la tarjeta grafica' }
    Write-Host "  >> Recomendado: $($rec.Nombre) en $dondeTxt" -ForegroundColor Green
} else {
    Write-Host '  >> Tu equipo usara la base de conocimiento y la interpretacion de frases (sin IA local).' -ForegroundColor Yellow
}

Paso 2 'Instalando TecBot'
# El instalador viene dentro del repositorio clonado (carpeta installer/).
$setup = Get-ChildItem (Join-Path $PSScriptRoot 'installer') -Filter 'TecBot_*_x64-setup.exe' -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -Last 1
if (-not $setup) { throw "No se encontro installer\TecBot_*_x64-setup.exe. Clona el repositorio completo: git clone https://github.com/$repo" }
Write-Host "  $($setup.Name) ($([math]::Round($setup.Length / 1MB, 1)) MB)"
Write-Host '  Instalando (sin permisos de administrador)...'
Start-Process $setup.FullName -ArgumentList '/S' -Wait
if (-not (Test-Path (Join-Path $dir 'tecbot.exe'))) { throw "La instalacion fallo: no existe $dir\tecbot.exe" }
$path = [Environment]::GetEnvironmentVariable('Path', 'User')
if (($path -split ';') -notcontains $dir) {
    [Environment]::SetEnvironmentVariable('Path', "$path;$dir".Trim(';'), 'User')
    $env:Path += ";$dir"
}
Write-Host "  OK  TecBot instalado en $dir" -ForegroundColor Green

Paso 3 'IA local (opcional)'
$llamaListo = $false
if (-not $rec) {
    Write-Host '  Se omite: tu equipo no tiene memoria suficiente para un modelo de lenguaje.' -ForegroundColor DarkGray
} elseif ($SinIA) {
    Write-Host '  Se omite (-SinIA). Puedes activarla despues con: tecbot-cli --iniciar-ia' -ForegroundColor DarkGray
} else {
    $llama = Buscar-Llama
    if (-not $llama -and (Preguntar 'llama.cpp no esta instalado. ¿Instalarlo con winget?')) {
        winget install --id ggml.llamacpp -e --accept-source-agreements --accept-package-agreements --disable-interactivity | Out-Null
        $llama = Buscar-Llama
    }
    if ($llama -and (Preguntar "¿Descargar e iniciar $($rec.Nombre) ($($rec.Gb) GB) ahora?")) {
        $argsLlama = @('-hf', $rec.Repo, '--port', '8081', '-c', '4096')
        if ($usarGpu) { $argsLlama += @('-ngl', '99') }
        Start-Process $llama -ArgumentList $argsLlama
        Write-Host '  OK  llama.cpp se abrio en otra ventana (la primera vez descarga el modelo).' -ForegroundColor Green
        $llamaListo = $true
    } elseif (-not $llama) {
        Write-Host '  Puedes instalarlo despues con: winget install ggml.llamacpp' -ForegroundColor DarkGray
    }
}

Paso 4 'Listo'
Write-Host '  App ......... busca "TecBot" en el menu Inicio' -ForegroundColor White
Write-Host '  Terminal .... abre una terminal nueva y ejecuta: tecbot-cli' -ForegroundColor White
Write-Host '  Tu equipo ... tecbot-cli --equipo' -ForegroundColor White
if (-not $llamaListo -and $rec) { Write-Host '  IA local .... tecbot-cli --iniciar-ia' -ForegroundColor White }
Write-Host ''
