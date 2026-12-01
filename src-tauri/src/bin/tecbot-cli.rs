//! TecBot en la terminal: mismo motor (base de conocimiento + red neuronal + IA local) que la app de escritorio.
#[allow(dead_code)] // retrain() sólo lo usa la app de escritorio
#[path = "../engine.rs"]
mod engine;
#[path = "../ga.rs"]
mod ga;
#[path = "../hw.rs"]
mod hw;
#[path = "../llm.rs"]
mod llm;
#[path = "../nn.rs"]
mod nn;

use comfy_table::{presets::UTF8_FULL, Attribute, Cell, CellAlignment, Color, ContentArrangement, Table};
use engine::{Engine, Reply};
use indicatif::{ProgressBar, ProgressStyle};
use owo_colors::OwoColorize;
use std::io::{self, BufRead, Write};

const BANNER: &str = r"
  ████████╗███████╗ ██████╗██████╗  ██████╗ ████████╗
  ╚══██╔══╝██╔════╝██╔════╝██╔══██╗██╔═══██╗╚══██╔══╝
     ██║   █████╗  ██║     ██████╔╝██║   ██║   ██║
     ██║   ██╔══╝  ██║     ██╔══██╗██║   ██║   ██║
     ██║   ███████╗╚██████╗██████╔╝╚██████╔╝   ██║
     ╚═╝   ╚══════╝ ╚═════╝╚═════╝  ╚═════╝    ╚═╝";

const AYUDA: &[(&str, &str)] = &[
    ("tecbot-cli", "Conversación interactiva ('por qué' explica, 'salir' termina)"),
    ("tecbot-cli \"<pregunta>\"", "Responde una sola pregunta"),
    ("tecbot-cli --equipo", "Analiza tu hardware y qué IA local puede correr (estilo canirun.ai)"),
    ("tecbot-cli --iniciar-ia", "Inicia llama.cpp con el modelo recomendado para tu equipo"),
    ("tecbot-cli --calibrar", "Recalibra la comprensión de frases nuevas (algoritmo genético)"),
    ("tecbot-cli --temas", "Lista los problemas que conoce"),
];

/// Activa los colores ANSI en la consola clásica de Windows.
fn activar_colores() {
    #[cfg(windows)]
    unsafe {
        extern "system" {
            fn GetStdHandle(n: u32) -> isize;
            fn GetConsoleMode(h: isize, m: *mut u32) -> i32;
            fn SetConsoleMode(h: isize, m: u32) -> i32;
        }
        let h = GetStdHandle(-11i32 as u32); // STD_OUTPUT_HANDLE
        let mut modo = 0;
        if GetConsoleMode(h, &mut modo) != 0 {
            SetConsoleMode(h, modo | 0x0004); // ENABLE_VIRTUAL_TERMINAL_PROCESSING
        }
    }
}

fn banner(subtitulo: &str) {
    let colores = [(56, 189, 248), (59, 160, 246), (62, 130, 244), (79, 104, 235), (99, 88, 225), (124, 77, 214)];
    for (linea, (r, g, b)) in BANNER.lines().skip(1).zip(colores) {
        println!("{}", linea.truecolor(r, g, b).bold());
    }
    println!("  {}\n", subtitulo.dimmed());
}

fn titulo(t: &str) {
    println!("\n {} {}", "▌".bright_blue(), t.bold());
}

/// Barra de progreso de texto: ██████░░░░ (sin códigos ANSI, para que las tablas midan bien el ancho)
fn barra(valor: f32, max: f32, ancho: usize) -> Cell {
    let lleno = ((valor / max).clamp(0.0, 1.0) * ancho as f32).round() as usize;
    Cell::new(format!("{}{}", "█".repeat(lleno), "░".repeat(ancho - lleno))).fg(Color::Green)
}

fn tabla(encabezados: &[&str]) -> Table {
    let mut t = Table::new();
    t.load_style(UTF8_FULL).set_content_arrangement(ContentArrangement::Dynamic).enforce_styling();
    t.set_header(encabezados.iter().map(|h| Cell::new(h).add_attribute(Attribute::Bold).fg(Color::Cyan)));
    t
}

fn origen(r: &Reply) -> String {
    let pct = (r.certeza * 100.0).round();
    let regla = r.regla.clone().unwrap_or_default();
    match r.fuente.as_str() {
        "Regla" => format!("{} detecté: {} · {regla}", " 📚 BASE DE CONOCIMIENTO ".on_blue().white().bold(), r.hechos.join(", ")),
        "Red neuronal" => format!("{} entendí: {regla} · {pct}% de confianza", " 🧠 INTERPRETADO ".on_purple().white().bold()),
        "LLM" => format!("{} redactado en tu equipo por {} ({})", " ✨ IA LOCAL ".on_yellow().black().bold(), r.hechos.join(""), regla.split(" · ").next().unwrap_or("")),
        "Explicación" => format!("{}", " 💡 EXPLICACIÓN ".on_bright_black().white().bold()),
        _ => format!("{}", " ❔ SIN COINCIDENCIAS ".on_bright_black().white()),
    }
}

fn responder(r: &Reply) {
    println!("\n {} {}", "TecBot".bright_cyan().bold(), "»".bright_cyan());
    for l in r.texto.lines() {
        println!("   {l}");
    }
    println!("   {}\n", origen(r).dimmed());
}

fn equipo() {
    banner("Análisis del equipo · ¿qué IA local puedes correr?");
    let spin = ProgressBar::new_spinner().with_message("Detectando CPU, RAM y GPU…");
    spin.enable_steady_tick(std::time::Duration::from_millis(80));
    let h = hw::detect();
    let llm = llm::detect();
    spin.finish_and_clear();

    titulo("HARDWARE");
    let gpu = h.gpus.iter().find(|g| g.dedicada).or(h.gpus.first());
    let vram = gpu.filter(|g| g.dedicada).map_or(0.0, |g| g.vram_gb);
    let mut t = tabla(&["Componente", "Detalle", "Capacidad"]);
    t.add_row(vec![Cell::new("🧮 CPU"), Cell::new(format!("{} · {} hilos", h.cpu, h.hilos)), Cell::new("")]);
    t.add_row(vec![Cell::new("💾 RAM"), Cell::new(format!("{:.1} GB", h.ram_gb)), barra(h.ram_gb, 64.0, 20)]);
    t.add_row(vec![
        Cell::new("🎮 GPU"),
        Cell::new(gpu.map_or("No detectada".into(), |g| format!("{} · {:.1} GB VRAM", g.nombre, g.vram_gb))),
        barra(vram, 24.0, 20),
    ]);
    println!("{t}");

    let r = hw::recommend(&h);
    titulo("VEREDICTO");
    let icono = ["", "📚", "💻", "🚀"][r.nivel as usize];
    println!("   {icono}  {}", r.descripcion.bold());
    match &llm {
        Some(l) => println!("   {}  IA local activa: {} ({})", "●".green(), l.modelo, l.servidor),
        None if llm::find_llama_server().is_some() => println!("   {}  llama.cpp instalado, sin modelo activo → tecbot-cli --iniciar-ia", "●".yellow()),
        None => println!("   {}  llama.cpp no instalado → winget install ggml.llamacpp", "●".red()),
    }

    titulo("MODELOS · CALIFICACIÓN ESTILO CANIRUN.AI");
    let mut t = tabla(&["", "Modelo (Q4_K_M)", "Parámetros", "Memoria", "Velocidad", "Corre en"]);
    for m in &r.modelos {
        let color = match m.grado { 'S' | 'A' => Color::Green, 'B' => Color::DarkGreen, 'C' => Color::Yellow, 'D' => Color::DarkYellow, _ => Color::Red };
        let rec = r.modelo.as_ref().is_some_and(|x| x.nombre == m.nombre);
        let activo = llm.as_ref().is_some_and(|l| l.modelo == m.repo);
        let nombre = format!("{}{}{}", m.nombre, if rec { " ⭐" } else { "" }, if activo { " (en uso)" } else { "" });
        t.add_row(vec![
            Cell::new(format!(" {} ", m.grado)).bg(color).fg(Color::Black).add_attribute(Attribute::Bold),
            Cell::new(nombre).add_attribute(if rec { Attribute::Bold } else { Attribute::NormalIntensity }),
            Cell::new(m.parametros).set_alignment(CellAlignment::Right),
            Cell::new(format!("{:.1} GB", m.necesita_gb)).set_alignment(CellAlignment::Right),
            Cell::new(if m.veredicto == "No" { "—".into() } else { format!("~{:.0} tok/s", m.tokens_s) }).set_alignment(CellAlignment::Right),
            Cell::new(match m.veredicto { "GPU" => "Tarjeta gráfica", "CPU" => "Procesador", _ => "No cabe" }).fg(color),
        ]);
    }
    println!("{t}");
    println!("   {} corre bien   {} corre justo   {} demasiado pesado\n", " S·A·B ".on_green().black(), " C·D ".on_yellow().black(), " F ".on_red().white());
}

fn calibrar(bot: &Engine) {
    banner("Calibración de la comprensión · algoritmo genético sobre la red neuronal");
    let (data, clases) = bot.dataset();
    let cfg = ga::Config::default();
    println!("   Población {} · {} rondas · torneo de {} · mutación {:.0}% · élite {} · {} frases de ejemplo\n", cfg.poblacion, cfg.generaciones, cfg.torneo, cfg.mutacion * 100.0, cfg.elite, data.len());
    let pb = ProgressBar::new(cfg.generaciones as u64);
    pb.set_style(ProgressStyle::with_template("   {spinner:.cyan} [{bar:40.cyan/blue}] ronda {pos}/{len} · {msg}").unwrap().progress_chars("█▓░"));
    let r = engine::evolucionar(&data, clases, |g| {
        pb.set_message(format!("mejor aptitud {:.3}", g.mejor));
        pb.inc(1);
    });
    pb.finish_and_clear();

    // Escala relativa (mín→máx) para que se note la mejora entre rondas.
    let lo = r.generaciones.iter().map(|g| g.mejor).fold(f32::MAX, f32::min) - 0.01;
    let hi = r.generaciones.iter().map(|g| g.mejor).fold(f32::MIN, f32::max);
    let mut t = tabla(&["Ronda", "Mejor", "Promedio", "Evolución", "Neuronas", "Tasa", "Épocas"]);
    for g in &r.generaciones {
        t.add_row(vec![
            Cell::new(g.gen).set_alignment(CellAlignment::Right),
            Cell::new(format!("{:.3}", g.mejor)).fg(Color::Green),
            Cell::new(format!("{:.3}", g.promedio)),
            barra(0.15 + (g.mejor - lo) / (hi - lo).max(1e-6) * 0.85, 1.0, 20),
            Cell::new(g.genes.hidden).set_alignment(CellAlignment::Right),
            Cell::new(format!("{:.3}", g.genes.lr)),
            Cell::new(g.genes.epochs).set_alignment(CellAlignment::Right),
        ]);
    }
    println!("{t}");
    println!(
        "\n   {} {} neuronas, tasa {:.3}, {} épocas → reconoce el {} de frases nuevas\n",
        "✔ Ganador:".green().bold(),
        r.mejor.hidden,
        r.mejor.lr,
        r.mejor.epochs,
        format!("{:.0}%", r.precision_validacion * 100.0).bold()
    );
}

fn main() {
    activar_colores();
    let mut bot = Engine::new(include_str!("../knowledge.json"), include_str!("../training.json"));
    let args: Vec<String> = std::env::args().skip(1).collect();

    match args.first().map(String::as_str) {
        Some("-h" | "--help") => {
            banner(&format!("Chatbot experto de soporte técnico · v{}", env!("CARGO_PKG_VERSION")));
            let mut t = tabla(&["Comando", "Descripción"]);
            AYUDA.iter().for_each(|(c, d)| {
                t.add_row(vec![Cell::new(c).fg(Color::Cyan), Cell::new(d)]);
            });
            return println!("{t}");
        }
        Some("--temas") => return bot.temas().iter().for_each(|t| println!("  • {t}")),
        Some("--equipo" | "--hardware") => return equipo(),
        Some("--calibrar" | "--evolucionar") => return calibrar(&bot),
        Some("--iniciar-ia" | "--iniciar-llm") => {
            let r = hw::recommend(&hw::detect());
            let Some(m) = r.modelo else { return println!("{}", r.descripcion) };
            return match llm::start_llama_server(m.repo, r.usar_gpu) {
                Ok(cmd) => println!("{} {} ({}) en otra ventana. La primera vez descarga el modelo.\n  {}", "▶ Iniciando".green().bold(), m.nombre, if r.usar_gpu { "GPU" } else { "CPU" }, cmd.dimmed()),
                Err(e) => println!("{} {e}", "✖".red()),
            };
        }
        Some(_) => return responder(&bot.ask(&args.join(" "))),
        None => {}
    }

    banner("Chatbot experto de soporte técnico · escribe 'salir' para terminar");
    let llm = llm::detect();
    println!(
        "   {} Base de conocimiento   {} Interpretación de frases   {} IA local{}\n",
        "●".green(),
        "●".green(),
        if llm.is_some() { "●".green().to_string() } else { "●".bright_black().to_string() },
        llm.map_or(" (apagada)".into(), |l| format!(": {}", l.modelo)).dimmed()
    );
    let stdin = io::stdin();
    loop {
        print!("{} ", " Tú »".bright_blue().bold());
        io::stdout().flush().ok();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            break; // EOF
        }
        let line = line.trim();
        if matches!(line, "salir" | "exit" | "quit") {
            println!("\n   👋 ¡Hasta pronto!\n");
            break;
        }
        if !line.is_empty() {
            let spin = ProgressBar::new_spinner().with_message("pensando…");
            spin.enable_steady_tick(std::time::Duration::from_millis(80));
            let r = bot.ask(line);
            spin.finish_and_clear();
            responder(&r);
        }
    }
}
