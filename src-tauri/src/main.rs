#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod engine;
mod ga;
mod hw;
mod llm;
mod nn;

use engine::{Engine, Reply};
use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

struct Bot(Mutex<Engine>);
/// Resultado de la última calibración automática (algoritmo genético sobre la red neuronal).
struct Calibracion(Mutex<Option<ga::Report>>);

#[derive(Serialize)]
struct EstadoIa {
    hardware: hw::Hardware,
    recomendacion: hw::Recomendacion,
    llm: Option<llm::Llm>,
    llama_instalado: bool,
}

/// Ejecuta trabajo pesado (LLM, WMI, algoritmo genético) fuera del hilo de la ventana.
async fn bloqueante<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn preguntar(msg: String, app: AppHandle) -> Result<Reply, String> {
    bloqueante(move || app.state::<Bot>().0.lock().unwrap().ask(&msg)).await
}

#[tauri::command]
fn temas(bot: tauri::State<Bot>) -> Vec<String> {
    bot.0.lock().unwrap().temas()
}

#[tauri::command]
async fn estado_ia(app: AppHandle) -> Result<EstadoIa, String> {
    bloqueante(move || {
        let hardware = hw::detect();
        let recomendacion = hw::recommend(&hardware);
        let llm = llm::detect();
        app.state::<Bot>().0.lock().unwrap().llm = llm.clone();
        EstadoIa { hardware, recomendacion, llm, llama_instalado: llm::find_llama_server().is_some() }
    })
    .await
}

#[tauri::command]
fn iniciar_llm(repo: String, gpu: bool) -> Result<String, String> {
    llm::start_llama_server(&repo, gpu)
}

#[tauri::command]
fn calibracion(c: tauri::State<Calibracion>) -> Option<ga::Report> {
    c.0.lock().unwrap().clone()
}

/// Calibra la comprensión: el algoritmo genético busca los mejores hiperparámetros
/// de la red neuronal y la reentrena con el ganador. Emite el progreso y el resultado.
fn calibrar(app: &AppHandle) -> ga::Report {
    let (data, clases) = app.state::<Bot>().0.lock().unwrap().dataset();
    let report = engine::evolucionar(&data, clases, |g| {
        let _ = app.emit("calibrando", g);
    });
    app.state::<Bot>().0.lock().unwrap().retrain(report.mejor);
    *app.state::<Calibracion>().0.lock().unwrap() = Some(report.clone());
    let _ = app.emit("calibrado", &report);
    report
}

#[tauri::command]
async fn recalibrar(app: AppHandle) -> Result<ga::Report, String> {
    bloqueante(move || calibrar(&app)).await
}

fn main() {
    tauri::Builder::default()
        .manage(Bot(Mutex::new(Engine::new(include_str!("knowledge.json"), include_str!("training.json")))))
        .manage(Calibracion(Mutex::new(None)))
        .setup(|app| {
            // Calibración automática en segundo plano al arrancar; el chat funciona mientras tanto.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || calibrar(&handle));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![preguntar, temas, estado_ia, iniciar_llm, calibracion, recalibrar])
        .run(tauri::generate_context!())
        .expect("error al iniciar TecBot");
}
