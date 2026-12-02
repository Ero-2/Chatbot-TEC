//! Cliente para un modelo de lenguaje local servido por llama.cpp (llama-server) u Ollama.
//! Ambos exponen la API compatible con OpenAI en /v1, así que basta un solo cliente.
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

/// Puerto de llama-server para TecBot y puerto estándar de Ollama.
pub const LLAMA_PORT: u16 = 8081;
const SERVIDORES: [(&str, u16); 2] = [("llama.cpp", LLAMA_PORT), ("Ollama", 11434)];

#[derive(Serialize, Clone, Debug)]
pub struct Llm {
    pub servidor: String,
    pub modelo: String,
    url: String,
}

fn agent(timeout_s: u64) -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(timeout_s)).build()
}

/// Busca un servidor activo y su primer modelo cargado.
pub fn detect() -> Option<Llm> {
    SERVIDORES.iter().find_map(|(nombre, port)| {
        let url = format!("http://127.0.0.1:{port}/v1");
        let v: Value = agent(2).get(&format!("{url}/models")).call().ok()?.into_json().ok()?;
        let modelo = v["data"][0]["id"].as_str()?.to_string();
        Some(Llm { servidor: nombre.to_string(), modelo, url })
    })
}

/// "bartowski/Llama-3.2-3B-Instruct-GGUF:Q4_K_M" → "Llama 3.2 3B Instruct"
pub fn nombre_corto(modelo: &str) -> String {
    let base = modelo.rsplit('/').next().unwrap_or(modelo);
    base.split(['-', ':']).take_while(|p| *p != "GGUF").collect::<Vec<_>>().join(" ").replace(".gguf", "")
}

impl Llm {
    /// Pregunta al LLM. `contexto` son las reglas más parecidas (RAG simple) para que no invente.
    pub fn chat(&self, pregunta: &str, contexto: &str, historial: &[(String, String)]) -> Result<String, String> {
        let sistema = format!(
            "Eres TecBot, un asistente de soporte técnico de computadoras. Responde SIEMPRE en español, \
             breve (máximo 6 líneas), con pasos numerados, sin introducción ni conclusión. Si la pregunta no es de computadoras, dilo amablemente.\n\
             Conocimiento de referencia (úsalo si aplica):\n{contexto}"
        );
        let mut mensajes = vec![json!({"role": "system", "content": sistema})];
        for (q, a) in historial {
            mensajes.push(json!({"role": "user", "content": q}));
            mensajes.push(json!({"role": "assistant", "content": a}));
        }
        mensajes.push(json!({"role": "user", "content": pregunta}));
        let body = json!({
            "model": self.modelo,
            "messages": mensajes,
            "max_tokens": 250,
            "temperature": 0.3
        });
        let v: Value = agent(120)
            .post(&format!("{}/chat/completions", self.url))
            .send_json(body)
            .map_err(|e| e.to_string())?
            .into_json()
            .map_err(|e| e.to_string())?;
        v["choices"][0]["message"]["content"].as_str().map(|s| s.trim().to_string()).ok_or_else(|| "respuesta vacía del LLM".into())
    }
}

/// Ubica llama-server.exe en el PATH o en la carpeta donde lo instala winget.
pub fn find_llama_server() -> Option<PathBuf> {
    let exe = "llama-server.exe";
    let en_path = std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(exe)).find(|f| f.exists()));
    en_path.or_else(|| {
        let pk = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Microsoft\\WinGet\\Packages");
        std::fs::read_dir(pk).ok()?.flatten().map(|e| e.path().join(exe)).find(|f| f.exists() && f.to_string_lossy().contains("llamacpp"))
    })
}

/// Inicia llama-server en una consola visible (ahí se ve el progreso de descarga del modelo).
pub fn start_llama_server(repo: &str, gpu: bool) -> Result<String, String> {
    let exe = find_llama_server().ok_or("llama.cpp no está instalado. Ejecuta: winget install ggml.llamacpp")?;
    let port = LLAMA_PORT.to_string();
    let mut args = vec!["-hf", repo, "--port", &port, "-c", "4096"];
    if gpu {
        args.extend(["-ngl", "99"]); // todas las capas a la GPU
    }
    let mut c = Command::new(&exe);
    c.args(&args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0000_0010); // CREATE_NEW_CONSOLE
    }
    c.spawn().map_err(|e| e.to_string())?;
    Ok(format!("{} {}", exe.display(), args.join(" ")))
}
