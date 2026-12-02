//! Detector de hardware (al estilo de canirun.ai): lee CPU, RAM y GPU/VRAM y decide qué nivel de IA
//! puede usar TecBot y qué modelos de lenguaje locales (llama.cpp) caben en el equipo.
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Gpu {
    pub nombre: String,
    pub vram_gb: f32,
    pub dedicada: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Hardware {
    pub cpu: String,
    pub hilos: u32,
    pub ram_gb: f32,
    pub gpus: Vec<Gpu>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Modelo {
    pub nombre: &'static str,
    pub parametros: &'static str,
    pub repo: &'static str,
    pub necesita_gb: f32,
    /// "GPU" (rápido), "CPU" (lento) o "No"
    pub veredicto: &'static str,
    /// Calificación estilo canirun.ai: S/A/B = corre, C/D = justo, F = demasiado pesado
    pub grado: char,
    /// Velocidad estimada en tokens por segundo
    pub tokens_s: f32,
}

#[derive(Serialize, Clone, Debug)]
pub struct Recomendacion {
    pub nivel: u8,
    pub descripcion: String,
    pub modelo: Option<Modelo>,
    pub usar_gpu: bool,
    pub modelos: Vec<Modelo>,
}

/// Catálogo de modelos GGUF cuantizados Q4_K_M (tamaño del archivo + ~1 GB de contexto).
const CATALOGO: [(&str, &str, &str, f32); 8] = [
    ("Llama 3.2 1B Instruct", "1B", "bartowski/Llama-3.2-1B-Instruct-GGUF:Q4_K_M", 1.8),
    ("Qwen 2.5 1.5B Instruct", "1.5B", "Qwen/Qwen2.5-1.5B-Instruct-GGUF:Q4_K_M", 2.1),
    ("Llama 3.2 3B Instruct", "3B", "bartowski/Llama-3.2-3B-Instruct-GGUF:Q4_K_M", 3.0),
    ("Phi 3.5 mini Instruct", "3.8B", "bartowski/Phi-3.5-mini-instruct-GGUF:Q4_K_M", 3.4),
    ("Llama 3.1 8B Instruct", "8B", "bartowski/Meta-Llama-3.1-8B-Instruct-GGUF:Q4_K_M", 5.9),
    ("Qwen 2.5 14B Instruct", "14B", "bartowski/Qwen2.5-14B-Instruct-GGUF:Q4_K_M", 10.0),
    ("Qwen 2.5 32B Instruct", "32B", "bartowski/Qwen2.5-32B-Instruct-GGUF:Q4_K_M", 20.9),
    ("Llama 3.3 70B Instruct", "70B", "bartowski/Llama-3.3-70B-Instruct-GGUF:Q4_K_M", 43.5),
];

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let mut c = Command::new(cmd);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: sin ventana de consola
    }
    let out = c.output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Detecta el hardware con WMI (PowerShell) y, si hay NVIDIA, con nvidia-smi (VRAM exacta).
pub fn detect() -> Hardware {
    const PS: &str = "$c=Get-CimInstance Win32_Processor|Select-Object -First 1;$s=Get-CimInstance Win32_ComputerSystem;\
        $g=@(Get-CimInstance Win32_VideoController|ForEach-Object{@{nombre=$_.Name;vram_gb=[math]::Round($_.AdapterRAM/1GB,1);dedicada=$false}});\
        @{cpu=$c.Name.Trim();hilos=[int]$c.NumberOfLogicalProcessors;ram_gb=[math]::Round($s.TotalPhysicalMemory/1GB,1);gpus=$g}|ConvertTo-Json -Compress -Depth 3";
    let mut hw: Hardware = run("powershell", &["-NoProfile", "-Command", PS]).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();

    // WMI reporta máximo 4 GB de VRAM; nvidia-smi da el valor real.
    if let Some(out) = run("nvidia-smi", &["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"]) {
        for line in out.lines() {
            if let Some((name, mb)) = line.split_once(',') {
                let vram = mb.trim().parse::<f32>().unwrap_or(0.0) / 1024.0;
                match hw.gpus.iter_mut().find(|g| g.nombre.contains(name.trim())) {
                    Some(g) => g.vram_gb = vram,
                    None => hw.gpus.push(Gpu { nombre: name.trim().into(), vram_gb: vram, dedicada: true }),
                }
            }
        }
    }
    for g in &mut hw.gpus {
        let n = g.nombre.to_lowercase();
        g.dedicada = (n.contains("nvidia") || n.contains("radeon rx") || n.contains("arc")) && g.vram_gb >= 2.0;
    }
    hw
}

/// Generar un token lee todo el modelo de memoria, así que tokens/s ≈ ancho de banda / tamaño.
/// shortcut: ancho de banda fijo por tipo (GPU dedicada ~200 GB/s, RAM DDR4/DDR5 ~40 GB/s); medirlo daría cifras exactas.
fn velocidad(veredicto: &str, gb: f32) -> f32 {
    let ancho_banda = match veredicto { "GPU" => 200.0, "CPU" => 40.0, _ => 0.0 };
    ancho_banda / gb * 0.6 // ~60% de eficiencia real
}

/// Escala de calificación inspirada en canirun.ai.
pub fn grado(veredicto: &str, tokens_s: f32) -> char {
    match (veredicto, tokens_s) {
        ("No", _) => 'F',
        (_, t) if t >= 40.0 => 'S',
        (_, t) if t >= 20.0 => 'A',
        (_, t) if t >= 10.0 => 'B',
        (_, t) if t >= 4.0 => 'C',
        _ => 'D',
    }
}

/// VRAM que Windows y el contexto del modelo ocupan además de los pesos; sin ella llama.cpp falla con OutOfDeviceMemory.
const MARGEN_VRAM_GB: f32 = 0.8;

/// Decide el nivel de IA y evalúa cada modelo del catálogo para este equipo.
pub fn recommend(hw: &Hardware) -> Recomendacion {
    let vram = hw.gpus.iter().filter(|g| g.dedicada).map(|g| g.vram_gb).fold(0.0, f32::max);
    let ram_libre = hw.ram_gb - 4.0; // margen para Windows y otras apps
    let modelos: Vec<Modelo> = CATALOGO
        .iter()
        .map(|&(nombre, parametros, repo, necesita_gb)| {
            let veredicto = if necesita_gb + MARGEN_VRAM_GB <= vram { "GPU" } else if necesita_gb <= ram_libre { "CPU" } else { "No" };
            let tokens_s = velocidad(veredicto, necesita_gb);
            Modelo { nombre, parametros, repo, necesita_gb, veredicto, grado: grado(veredicto, tokens_s), tokens_s }
        })
        .collect();

    // En GPU se elige el modelo más grande que quepa; en CPU, el más grande de hasta 3B (más grande sería muy lento).
    let gpu = modelos.iter().filter(|m| m.veredicto == "GPU").last().cloned();
    let cpu = modelos.iter().filter(|m| m.veredicto != "No" && m.necesita_gb <= 3.0).last().cloned();
    match (gpu, cpu) {
        (Some(m), _) => Recomendacion {
            nivel: 3,
            descripcion: format!("Tu equipo puede correr una IA local en la tarjeta gráfica ({:.0} GB VRAM). Recomendado: {}", vram, m.nombre),
            modelo: Some(m),
            usar_gpu: true,
            modelos,
        },
        (None, Some(m)) => Recomendacion {
            nivel: 2,
            descripcion: format!("Tu equipo puede correr una IA local pequeña en el procesador ({:.0} GB RAM). Recomendado: {}", hw.ram_gb, m.nombre),
            modelo: Some(m),
            usar_gpu: false,
            modelos,
        },
        _ => Recomendacion {
            nivel: 1,
            descripcion: "Tu equipo usa la base de conocimiento y la interpretación de frases (no hay memoria para una IA local)".into(),
            modelo: None,
            usar_gpu: false,
            modelos,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hw(ram: f32, vram: f32) -> Hardware {
        let gpus = if vram > 0.0 { vec![Gpu { nombre: "NVIDIA GeForce RTX".into(), vram_gb: vram, dedicada: true }] } else { vec![] };
        Hardware { cpu: "x".into(), hilos: 8, ram_gb: ram, gpus }
    }

    #[test]
    fn niveles() {
        let r = recommend(&hw(16.0, 8.0));
        assert_eq!((r.nivel, r.modelo.unwrap().parametros), (3, "8B"));
        let r = recommend(&hw(16.0, 0.0));
        assert_eq!((r.nivel, r.modelo.unwrap().parametros), (2, "3B"));
        assert_eq!(recommend(&hw(4.0, 0.0)).nivel, 1);
        let r = recommend(&hw(16.0, 4.0)); // 4 GB: Phi 3.5 (3.4 GB) no cabe con margen, Llama 3B sí
        assert_eq!(r.modelo.unwrap().parametros, "3B");
        let r = recommend(&hw(16.0, 8.0));
        assert_eq!(r.modelos[0].grado, 'S'); // 1B en GPU
        assert_eq!(r.modelos.last().unwrap().grado, 'F'); // 70B no cabe
    }
}
