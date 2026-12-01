<div align="center">

<img src="src-tauri/icons/icon.png" width="96" alt="TecBot">

# TecBot

**Chatbot experto de soporte técnico** — sistema experto basado en reglas, hecho en Rust + Tauri.

![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?logo=windows)
![IA](https://img.shields.io/badge/IA-simbólica%20(sin%20LLM)-1e3a8a)

<img src="docs/gui.png" width="720" alt="Interfaz de TecBot">

<img src="docs/cli.png" width="440" alt="TecBot CLI"> <img src="docs/installer.png" width="300" alt="Instalador">

</div>

---

## Contenido

- [¿Qué es?](#qué-es)
- [Instalación](#instalación)
- [Uso](#uso)
- [Cómo funciona](#cómo-funciona)
- [Estructura del proyecto](#estructura-del-proyecto)
- [Agregar conocimiento](#agregar-conocimiento)
- [Compilar desde el código](#compilar-desde-el-código)
- [Limitaciones](#limitaciones)
- [Créditos](#créditos)

## ¿Qué es?

TecBot diagnostica problemas comunes de computadoras (internet, lentitud, pantalla, virus, impresora, batería, sonido…) a partir de lo que el usuario escribe, da una solución paso a paso y **explica su razonamiento** con el botón *¿Por qué?*.

> **No usa ningún modelo de IA entrenado** (ni ChatGPT ni redes neuronales) y funciona **sin internet**. Es un **sistema experto clásico** (IA simbólica): el conocimiento son reglas `SI … ENTONCES …` escritas a mano y el razonamiento es un motor de inferencia programado en Rust.

| | TecBot | Chatbot con LLM |
|---|---|---|
| Conocimiento | Reglas escritas por el desarrollador | Aprendido de millones de textos |
| Sin internet | ✅ | Normalmente ❌ |
| Explica sus respuestas | ✅ regla + hechos | ❌ caja negra |
| Respuestas consistentes | ✅ | Variables |
| Entiende frases nuevas | Sólo con palabras clave | ✅ |

## Instalación

### Opción 1 — PowerShell (recomendada)

Instala la app de escritorio **y** el CLI (`tecbot-cli`). No requiere administrador.

```powershell
irm https://raw.githubusercontent.com/Ero-2/Chatbot-TEC/main/install.ps1 | iex
```

### Opción 2 — CMD

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://raw.githubusercontent.com/Ero-2/Chatbot-TEC/main/install.ps1 | iex"
```

o descarga y ejecuta [`install.cmd`](install.cmd).

### Opción 3 — Instalador manual

Descarga `TecBot_1.0.0_x64-setup.exe` desde [Releases](https://github.com/Ero-2/Chatbot-TEC/releases/latest) y ejecútalo (incluye app y CLI). También hay un `tecbot-cli.exe` portable en la misma página.

### Desinstalar

```powershell
irm https://raw.githubusercontent.com/Ero-2/Chatbot-TEC/main/uninstall.ps1 | iex
```

```mermaid
flowchart LR
    A[install.ps1] --> B[API de GitHub<br/>releases/latest]
    B --> C[Descarga TecBot_x64-setup.exe]
    C --> E[Instalación silenciosa /S<br/>%LOCALAPPDATA%\TecBot]
    E --> F[Agrega la carpeta<br/>al PATH del usuario]
    E --> G((App en menú Inicio))
    F --> H((tecbot-cli en terminal))
```

## Uso

### App de escritorio

1. Escribe tu problema (ej. *“mi laptop está lenta y se traba”*) y presiona **Enter**.
2. Lee el diagnóstico; debajo verás la **regla**, los **hechos** detectados y la **certeza**.
3. Pulsa **¿Por qué?** para ver la explicación.
4. O usa los botones de **Temas que conozco** del panel lateral.

### CLI

<img src="docs/cli.png" width="600" alt="tecbot-cli">

```console
$ tecbot-cli "no tengo internet"

TecBot> Diagnóstico: falla de conectividad.
1) Reinicia el módem/router (desconéctalo 30 s).
...
        [Regla: R2 (Sin internet) | Hechos: internet | Certeza: 50%]
```

| Comando | Descripción |
|---|---|
| `tecbot-cli` | Chat interactivo (`por qué` explica, `salir` termina) |
| `tecbot-cli "<pregunta>"` | Responde una sola pregunta |
| `tecbot-cli --temas` | Lista los temas conocidos |
| `tecbot-cli --help` | Ayuda |

## Cómo funciona

### Arquitectura

```mermaid
flowchart TB
    subgraph UI["Interfaz (ui/index.html)"]
        T[Temas] --- C[Chat] --- I[Caja de texto · Enviar · ¿Por qué?]
    end
    subgraph CLI["tecbot-cli (terminal)"]
        R[Lectura de stdin]
    end
    subgraph CORE["Núcleo Rust"]
        M[main.rs<br/>comandos Tauri + Mutex&lt;Engine&gt;]
        E[engine.rs<br/>motor de inferencia]
        K[(knowledge.json<br/>10 reglas)]
    end
    UI -- "invoke('preguntar' / 'temas')" --> M
    M --> E
    R --> E
    E --> K
```

### Componentes del sistema experto

| Componente | Implementación |
|---|---|
| Base de conocimiento | `src-tauri/src/knowledge.json` |
| Memoria de trabajo (hechos) | `facts()` — normaliza y separa palabras |
| Motor de inferencia | `ask()` — gana la regla con más condiciones cumplidas |
| Módulo de explicación | `explain()` — responde “¿por qué?” |
| Interfaz | `ui/index.html` (app) y `src/bin/tecbot-cli.rs` (terminal) |

### Ciclo de inferencia

```mermaid
sequenceDiagram
    actor U as Usuario
    participant UI as Interfaz
    participant M as main.rs
    participant E as Engine
    participant K as knowledge.json
    U->>UI: "Mi laptop está MUY lenta y se traba"
    UI->>M: invoke("preguntar", msg)
    M->>E: ask(msg)
    E->>E: facts() → [mi, laptop, esta, muy, lenta, y, se, traba]
    E->>K: evaluar cada regla
    K-->>E: R3 coincide con {lenta, traba} = 2 pts
    E-->>M: Reply{R3, hechos, certeza 100%}
    M-->>UI: JSON
    UI-->>U: Diagnóstico + metadatos
    U->>UI: ¿Por qué?
    UI->>M: invoke("preguntar", "¿Por qué?")
    M->>E: explain()
    E-->>UI: "Se activó R3 porque detecté: lenta, traba"
```

### Algoritmo de decisión

```mermaid
flowchart TD
    A([Mensaje]) --> B[Minúsculas, sin acentos ni signos]
    B --> C[Separar en hechos]
    C --> D{¿Contiene 'porque'?}
    D -- Sí --> X[explain: regla y hechos de la última respuesta]
    D -- No --> E[Contar coincidencias por regla]
    E --> F{¿Máximo > 0?}
    F -- No --> G[Pedir reformular]
    F -- Sí --> H[Disparar regla ganadora<br/>certeza = mín coincidencias/2, 1]
    H --> I([Respuesta + guardar para explicar])
```

### Base de conocimiento

| Regla | Tema | Palabras clave |
|---|---|---|
| R1 | Saludo | hola, buenas, buenos, saludos, hey |
| R2 | Sin internet | internet, wifi, red, conexion, conecta, navegar |
| R3 | Equipo lento | lenta, lento, tarda, traba, congela, lentitud |
| R4 | No enciende | enciende, prende, arranca, muerta, energia |
| R5 | Pantalla | pantalla, monitor, imagen, negra, azul, parpadea |
| R6 | Virus | virus, malware, publicidad, anuncios, hackeo, raro, sospechoso |
| R7 | Impresora | impresora, imprime, imprimir, papel, tinta |
| R8 | Batería | bateria, carga, cargador, dura |
| R9 | Sonido | sonido, audio, bocinas, audifonos, escucho, volumen |
| R10 | Despedida | adios, gracias, bye, luego |

## Estructura del proyecto

```
TecBot/
├── install.ps1 / install.cmd / uninstall.ps1   Scripts de instalación
├── docs/                                       Documentación (PDF) y capturas
├── ui/index.html                               Interfaz gráfica
└── src-tauri/
    ├── Cargo.toml                              Dependencias (tauri, serde, serde_json)
    ├── tauri.conf.json                         Ventana, ícono, instalador NSIS
    ├── capabilities/default.json               Permisos
    └── src/
        ├── main.rs                             App de escritorio (comandos Tauri)
        ├── engine.rs                           Motor de inferencia + explicación + pruebas
        ├── knowledge.json                      Base de conocimiento
        └── bin/tecbot-cli.rs                   Versión de terminal
```

## Agregar conocimiento

Agrega una regla a `src-tauri/src/knowledge.json` (palabras en minúsculas y sin acentos) y recompila; el tema aparece solo en el panel lateral:

```json
{"id":"R11","tema":"Teclado","si":["teclado","teclas","tecla"],"entonces":"Diagnóstico: falla de teclado.\n1) Revisa la conexión USB..."}
```

## Compilar desde el código

<img src="docs/cargo_test.png" width="600" alt="cargo test">

Requisitos: [Rust](https://rustup.rs), Microsoft C++ Build Tools, Node.js (sólo para el empaquetador).

```powershell
cd src-tauri
cargo test                          # pruebas del motor
cargo run                           # app en modo desarrollo
cargo run --bin tecbot-cli          # versión de terminal
npx @tauri-apps/cli@2 build         # instalador → target/release/bundle/nsis/
```

## Limitaciones

- Reconoce sólo palabras clave exactas; no entiende sinónimos no registrados.
- Si un mensaje empata dos reglas (ej. *“la pantalla no enciende”*), elige sólo una.
- Un problema por mensaje, sin preguntas de seguimiento.

**Trabajo futuro:** clasificador con red neuronal o LLM local, ajuste de pesos con algoritmos genéticos, diálogo con encadenamiento hacia atrás.

## Créditos

Proyecto de la materia **Inteligencia Artificial**.
Alumno: **Erick Emanuel García Rosales** · Docente: **Homero Zertuche** · Diciembre 2026.

📄 Documentación completa: [`docs/Documentacion_TecBot.pdf`](docs/Documentacion_TecBot.pdf)
