//! TecBot en la terminal: mismo motor de inferencia que la app de escritorio.
//! Uso: `tecbot-cli` (modo interactivo) o `tecbot-cli "mi laptop está lenta"` (una sola pregunta).
#[path = "../engine.rs"]
mod engine;

use engine::{Engine, Reply};
use std::io::{self, BufRead, Write};

fn print(r: &Reply) {
    println!("\nTecBot> {}", r.texto);
    if let Some(regla) = &r.regla {
        if r.hechos.is_empty() {
            println!("        [{regla}]");
        } else {
            println!("        [Regla: {regla} | Hechos: {} | Certeza: {:.0}%]", r.hechos.join(", "), r.certeza * 100.0);
        }
    }
    println!();
}

fn main() {
    let mut bot = Engine::new(include_str!("../knowledge.json"));
    let args: Vec<String> = std::env::args().skip(1).collect();

    match args.first().map(String::as_str) {
        Some("-h" | "--help") => {
            println!("TecBot CLI {}\n\nUso:\n  tecbot-cli               Chat interactivo\n  tecbot-cli \"<pregunta>\"  Responde una sola pregunta\n  tecbot-cli --temas       Lista los temas conocidos\n\nEn el chat: escribe 'por qué' para la explicación, 'salir' para terminar.", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("--temas") => {
            bot.temas().iter().for_each(|t| println!("- {t}"));
            return;
        }
        Some(_) => return print(&bot.ask(&args.join(" "))),
        None => {}
    }

    println!("TecBot — asistente experto de soporte técnico (escribe 'salir' para terminar)\n");
    let stdin = io::stdin();
    loop {
        print!("Tú> ");
        io::stdout().flush().ok();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            break; // EOF
        }
        let line = line.trim();
        if matches!(line, "salir" | "exit" | "quit") {
            break;
        }
        if !line.is_empty() {
            print(&bot.ask(line));
        }
    }
}
