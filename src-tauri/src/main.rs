#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod engine;

use engine::{Engine, Reply};
use std::sync::Mutex;

struct Bot(Mutex<Engine>);

#[tauri::command]
fn preguntar(msg: String, bot: tauri::State<Bot>) -> Reply {
    bot.0.lock().unwrap().ask(&msg)
}

#[tauri::command]
fn temas(bot: tauri::State<Bot>) -> Vec<String> {
    bot.0.lock().unwrap().temas()
}

fn main() {
    tauri::Builder::default()
        .manage(Bot(Mutex::new(Engine::new(include_str!("knowledge.json")))))
        .invoke_handler(tauri::generate_handler![preguntar, temas])
        .run(tauri::generate_context!())
        .expect("error al iniciar TecBot");
}
