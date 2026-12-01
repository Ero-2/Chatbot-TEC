<div align="center">

<img src="src-tauri/icons/icon.png" width="88" alt="TecBot">

# TecBot

**Chatbot de soporte técnico que entiende lo que le dices, te explica por qué, y usa IA local si tu equipo puede.**

![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?logo=windows)
![llama.cpp](https://img.shields.io/badge/llama.cpp-IA%20local-black)
![Offline](https://img.shields.io/badge/funciona-sin%20internet-16a34a)

<img src="docs/regla.png" width="760" alt="TecBot">

</div>

---

## Contenido

- [Qué hace](#qué-hace)
- [Instalación](#instalación)
- [Uso](#uso)
- [Cómo piensa TecBot](#cómo-piensa-tecbot)
- [¿Qué IA local puede correr tu equipo?](#qué-ia-local-puede-correr-tu-equipo)
- [Estructura del proyecto](#estructura-del-proyecto)
- [Compilar](#compilar)
- [Créditos](#créditos)

## Qué hace

Describes el problema de tu computadora con tus palabras y TecBot te da un diagnóstico paso a paso. Cada respuesta indica **de dónde salió**:

| Etiqueta | Qué significa | Ejemplo |
|---|---|---|
| 📚 **Base de conocimiento** | Una regla del sistema experto coincidió con tus palabras | “mi laptop está **lenta** y se **traba**” |
| 🧠 **Interpretado** | No había palabras clave; la red neuronal entendió la intención | “no se escucha nada” → Sonido (97 %) |
| ✨ **IA local** | Problema fuera de la base; lo redacta un LLM en *tu* GPU | “mi mouse hace doble clic solo” |

Y siempre puedes pulsar **¿Por qué esta respuesta?**

<table><tr>
<td><img src="docs/red.png" alt="Interpretado"></td>
<td><img src="docs/llm.png" alt="IA local"></td>
</tr></table>

## Instalación

Requisitos: Windows 10/11 y [Git](https://git-scm.com).

```powershell
git clone https://github.com/Ero-2/Chatbot-TEC
cd Chatbot-TEC
.\install.cmd
```

`install.cmd` ejecuta `install.ps1`, que:

1. **Analiza tu equipo** (CPU, RAM, GPU) y califica qué IA local puedes correr.
2. **Instala TecBot** con el instalador incluido en `installer/` (sin permisos de administrador) y agrega `tecbot-cli` al PATH.
3. **Opcional:** instala llama.cpp con winget e inicia el modelo recomendado (omítelo con `.\install.cmd -SinIA`).

<img src="docs/install_ps1.png" width="600" alt="Instalador">

También puedes ejecutar directamente `installer\TecBot_2.0.0_x64-setup.exe`.

### Desinstalar

```powershell
powershell -ExecutionPolicy Bypass -File uninstall.ps1
```

```mermaid
flowchart LR
    A[git clone] --> B[install.cmd]
    B --> C[Analiza CPU · RAM · GPU<br/>califica modelos S…F]
    C --> D[installer/TecBot_setup.exe /S<br/>%LOCALAPPDATA%\TecBot]
    D --> E[tecbot-cli al PATH]
    E --> F{¿IA local?}
    F -- Sí --> G[winget llama.cpp<br/>+ modelo recomendado]
```

## Uso

### App de escritorio

- **Conversación**: escribe o usa las sugerencias / problemas frecuentes del panel izquierdo.
- **Mi equipo**: hardware detectado, modelos que puedes correr (botón **Usar** para activarlos) y el estado de la calibración.

### Terminal

<img src="docs/cli_equipo.png" width="640" alt="tecbot-cli --equipo">

| Comando | Descripción |
|---|---|
| `tecbot-cli` | Conversación interactiva (`por qué` explica, `salir` termina) |
| `tecbot-cli "<pregunta>"` | Responde una sola pregunta |
| `tecbot-cli --equipo` | Dashboard del hardware y calificación de modelos |
| `tecbot-cli --iniciar-ia` | Inicia llama.cpp con el modelo recomendado |
| `tecbot-cli --calibrar` | Recalibra la comprensión (algoritmo genético) |
| `tecbot-cli --temas` | Problemas que conoce |

## Cómo piensa TecBot

Cada mensaje pasa por una **cascada**: primero lo más confiable y explicable, después lo más flexible.

```mermaid
flowchart TD
    A([Mensaje]) --> B{¿Pide explicación?}
    B -- Sí --> X[💡 Explica la última respuesta]
    B -- No --> C[📚 Sistema experto<br/>hechos vs. reglas SI-ENTONCES]
    C -->|coincide| R1([Respuesta + regla + hechos])
    C -->|ninguna| D[🧠 Red neuronal<br/>clasifica la intención]
    D -->|confianza ≥ 80 %| R2([Respuesta interpretada])
    D -->|duda| E{✨ ¿IA local activa?}
    E -- Sí --> R3([LLM con las 2 soluciones<br/>más parecidas como contexto])
    E -- No --> R4([Pide reformular])
```

| Pieza | Archivo | Detalle |
|---|---|---|
| Sistema experto | `engine.rs`, `knowledge.json` | 10 reglas; certeza = coincidencias/2; módulo de explicación |
| Red neuronal | `nn.rs`, `training.json` | Perceptrón multicapa desde cero: bolsa de palabras + trigramas (hashing 1024) → ReLU → softmax; SGD + retropropagación; 174 frases |
| Algoritmo genético | `ga.rs` | Calibra la red **al arrancar**: genes (neuronas, tasa, épocas), población 12, 10 generaciones, torneo, cruce uniforme, mutación 25 %, elitismo 2 |
| IA local | `llm.rs` | llama.cpp (`:8081`) u Ollama (`:11434`), API OpenAI; RAG simple con las reglas |
| Hardware | `hw.rs` | WMI + `nvidia-smi`; tokens/s ≈ ancho de banda ÷ tamaño |

```mermaid
sequenceDiagram
    actor U as Usuario
    participant UI as Interfaz
    participant E as engine.rs
    participant N as Red neuronal
    participant L as llama.cpp
    U->>UI: "mi mouse hace doble clic solo"
    UI->>E: invoke("preguntar")
    E->>E: reglas → sin coincidencias
    E->>N: clasificar
    N-->>E: confianza < 80 %
    E->>L: pregunta + 2 soluciones parecidas
    L-->>E: pasos de solución
    E-->>UI: ✨ IA local · Llama 3.2 3B
```

<img src="docs/cli_calibrar.png" width="640" alt="Calibración genética">

## ¿Qué IA local puede correr tu equipo?

Inspirado en [canirun.ai](https://canirun.ai): cada modelo GGUF (Q4_K_M) recibe una calificación según tu VRAM/RAM.

| Calificación | Significado |
|---|---|
| **S · A · B** | Corre bien (≥ 10 tokens/s) |
| **C · D** | Corre justo (lento) |
| **F** | No cabe en memoria |

<img src="docs/equipo.png" width="760" alt="Mi equipo">

## Estructura del proyecto

```
Chatbot-TEC/
├── install.cmd · install.ps1 · uninstall.ps1   Instalación
├── installer/TecBot_2.0.0_x64-setup.exe        Instalador NSIS
├── docs/                                       Documentación (PDF) y capturas
├── ui/index.html                               Interfaz
└── src-tauri/src/
    ├── main.rs          App: comandos Tauri + calibración en segundo plano
    ├── engine.rs        Cascada reglas → red → LLM + explicación + pruebas
    ├── nn.rs            Red neuronal
    ├── ga.rs            Algoritmo genético
    ├── hw.rs            Detector de hardware y calificación de modelos
    ├── llm.rs           Cliente llama.cpp / Ollama
    ├── knowledge.json   Reglas
    ├── training.json    Frases de entrenamiento
    └── bin/tecbot-cli.rs  Terminal (comfy-table · owo-colors · indicatif)
```

## Compilar

Requisitos: [Rust](https://rustup.rs), Microsoft C++ Build Tools, Node.js (sólo para empaquetar).

```powershell
cd src-tauri
cargo test                       # 6 pruebas
cargo run                        # app
cargo run --bin tecbot-cli       # terminal
npx @tauri-apps/cli@2 build      # instalador → target/release/bundle/nsis/
```

IA local (opcional):

```powershell
winget install ggml.llamacpp
llama-server -hf bartowski/Llama-3.2-3B-Instruct-GGUF:Q4_K_M --port 8081 -ngl 99
```

## Créditos

Proyecto de **Inteligencia Artificial** · Alumno: **Erick Emanuel García Rosales** · Docente: **Homero Zertuche** · Diciembre 2026

📄 Documentación completa: [`docs/Documentacion_TecBot.pdf`](docs/Documentacion_TecBot.pdf)
