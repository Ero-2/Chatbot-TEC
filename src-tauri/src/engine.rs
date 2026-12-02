//! Motor de inferencia híbrido de TecBot. Resuelve cada mensaje en cascada:
//!   1. Sistema experto (reglas SI-ENTONCES)      → Unidad 2
//!   2. Red neuronal (si ninguna regla coincide)   → Unidad 4 (hiperparámetros por algoritmo genético, Unidad 3)
//!   3. LLM local con llama.cpp / Ollama (si la red no está segura y hay un servidor activo)
use crate::ga::{self, Data, Report};
use crate::llm::{self, Llm};
use crate::nn::{features, Hyper, Mlp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Probabilidad mínima para aceptar la clasificación de la red neuronal.
pub const UMBRAL_RED: f32 = 0.8;

#[derive(Deserialize, Clone)]
pub struct Rule {
    pub id: String,
    pub tema: String,
    pub si: Vec<String>,
    pub entonces: String,
    /// Peso de la regla al desempatar: saludo y despedida valen menos que un problema real.
    #[serde(default = "uno")]
    pub peso: f32,
}

fn uno() -> f32 {
    1.0
}

#[derive(Serialize, Clone, Default)]
pub struct Reply {
    pub texto: String,
    pub regla: Option<String>,
    pub hechos: Vec<String>,
    pub certeza: f32,
    /// "Regla", "Red neuronal", "LLM", "Explicación" o "Ninguna"
    pub fuente: String,
}

pub struct Engine {
    rules: Vec<Rule>,
    data: Data,
    net: Mlp,
    pub llm: Option<Llm>,
    last: Option<Reply>,
    /// Últimos intercambios (pregunta, respuesta) que se le pasan al LLM como contexto.
    hist: Vec<(String, String)>,
}

/// Quita acentos, pasa a minúsculas y separa en palabras (hechos de la memoria de trabajo).
pub fn facts(input: &str) -> Vec<String> {
    let clean: String = input
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    clean.split_whitespace().map(String::from).collect()
}

impl Engine {
    /// `kb`: reglas; `training`: frases de ejemplo por regla para entrenar la red neuronal.
    pub fn new(kb: &str, training: &str) -> Self {
        let rules: Vec<Rule> = serde_json::from_str(kb).expect("base de conocimiento inválida");
        let ejemplos: BTreeMap<String, Vec<String>> = serde_json::from_str(training).expect("datos de entrenamiento inválidos");
        // Cada regla es una clase. Las palabras clave de la regla también sirven como ejemplo.
        let mut data = Data::new();
        for (c, r) in rules.iter().enumerate() {
            for frase in ejemplos.get(&r.id).into_iter().flatten().chain(&r.si) {
                data.push((features(frase), c));
            }
        }
        let net = Mlp::train(&data, rules.len(), Hyper::default(), 42);
        Engine { rules, data, net, llm: None, last: None, hist: vec![] }
    }

    pub fn ask(&mut self, input: &str) -> Reply {
        let hechos = facts(input);
        let frase = format!(" {} ", hechos.join(" "));
        if frase.contains(" porque ") || frase.contains(" por que ") {
            return self.explain();
        }
        let reply = self.por_reglas(&hechos).or_else(|| self.por_red(input)).unwrap_or_else(|| self.por_llm(input));
        self.hist.push((input.to_string(), reply.texto.clone()));
        if self.hist.len() > 3 {
            self.hist.remove(0);
        }
        self.last = Some(reply.clone());
        reply
    }

    /// Nivel 1 — sistema experto: gana la regla con más condiciones presentes en los hechos.
    fn por_reglas(&self, hechos: &[String]) -> Option<Reply> {
        let (r, m) = self
            .rules
            .iter()
            .map(|r| (r, r.si.iter().filter(|c| hechos.contains(c)).cloned().collect::<Vec<_>>()))
            .max_by(|a, b| (a.1.len() as f32 * a.0.peso).total_cmp(&(b.1.len() as f32 * b.0.peso)))?;
        (!m.is_empty()).then(|| Reply {
            texto: r.entonces.clone(),
            regla: Some(format!("{} ({})", r.id, r.tema)),
            certeza: (m.len() as f32 / 2.0).min(1.0),
            hechos: m,
            fuente: "Regla".into(),
        })
    }

    /// Nivel 2 — red neuronal: clasifica la intención aunque no haya palabras clave exactas.
    fn por_red(&self, input: &str) -> Option<Reply> {
        let (c, p) = self.net.predict(&features(input));
        let r = &self.rules[c];
        (p >= UMBRAL_RED).then(|| Reply {
            texto: r.entonces.clone(),
            regla: Some(format!("{} ({})", r.id, r.tema)),
            hechos: vec![],
            certeza: p,
            fuente: "Red neuronal".into(),
        })
    }

    /// Nivel 3 — LLM local. Se le pasan las 2 reglas más probables según la red como contexto (RAG simple).
    fn por_llm(&mut self, input: &str) -> Reply {
        if self.llm.is_none() {
            self.llm = llm::detect();
        }
        let sin_respuesta = Reply {
            texto: "No tengo una regla para eso. Describe el problema con otras palabras (ej. \"mi laptop está lenta\" o \"no tengo internet\").".into(),
            fuente: "Ninguna".into(),
            ..Default::default()
        };
        let Some(llm) = &self.llm else { return sin_respuesta };
        let mut probs: Vec<(usize, f32)> = self.net.probs(&features(input)).into_iter().enumerate().collect();
        probs.sort_by(|a, b| b.1.total_cmp(&a.1));
        let contexto: String = probs.iter().take(2).map(|(c, _)| format!("[{}] {}\n", self.rules[*c].tema, self.rules[*c].entonces)).collect();
        match llm.chat(input, &contexto, &self.hist) {
            Ok(texto) => Reply { texto, regla: Some(format!("{} · {}", llm.servidor, llm.modelo)), hechos: vec![llm::nombre_corto(&llm.modelo)], fuente: "LLM".into(), ..Default::default() },
            Err(_) => {
                self.llm = None; // el servidor se cayó; se vuelve a buscar en la próxima pregunta
                sin_respuesta
            }
        }
    }

    /// Módulo de explicación: justifica la última conclusión según quién la produjo.
    fn explain(&self) -> Reply {
        let texto = match &self.last {
            Some(Reply { fuente, regla: Some(r), hechos, certeza, .. }) => match fuente.as_str() {
                "Regla" => format!("Concluí eso porque se activó la regla {r}, ya que detecté los hechos: {}.", hechos.join(", ")),
                "Red neuronal" => format!(
                    "Tu mensaje no tenía palabras clave exactas, así que mi red neuronal (entrenada con frases de ejemplo) lo interpretó como {r} con {:.0}% de confianza y apliqué esa solución.",
                    certeza * 100.0
                ),
                _ => format!("No reconocí el problema en mi base de conocimiento, así que la respuesta la redactó la IA local ({}, con {}) en tu propia computadora, usando mis soluciones más parecidas como referencia.", hechos.first().map_or(r.as_str(), |n| n.as_str()), r.split(" · ").next().unwrap_or("")),
            },
            _ => "Aún no he llegado a ninguna conclusión que explicar.".into(),
        };
        Reply { texto, regla: Some("Explicación".into()), fuente: "Explicación".into(), ..Default::default() }
    }

    pub fn temas(&self) -> Vec<String> {
        self.rules.iter().map(|r| r.tema.clone()).collect()
    }

    /// Copia de los datos para correr el algoritmo genético sin bloquear el motor.
    pub fn dataset(&self) -> (Data, usize) {
        (self.data.clone(), self.rules.len())
    }

    /// Reentrena la red con los hiperparámetros ganadores del algoritmo genético.
    pub fn retrain(&mut self, h: Hyper) {
        self.net = Mlp::train(&self.data, self.rules.len(), h, 42);
    }
}

/// Corre el algoritmo genético sobre los datos de entrenamiento.
pub fn evolucionar(data: &Data, clases: usize, progreso: impl FnMut(&ga::Generation)) -> Report {
    ga::evolve(data, clases, &ga::Config::default(), 2026, progreso)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Engine {
        Engine::new(include_str!("knowledge.json"), include_str!("training.json"))
    }

    #[test]
    fn diagnostica_y_explica() {
        let mut e = engine();
        assert!(e.ask("Mi laptop está MUY lenta y se traba").regla.unwrap().starts_with("R3"));
        let exp = e.ask("¿Por qué?").texto;
        assert!(exp.starts_with("Concluí") && exp.contains("lenta, traba"), "{exp}");
        assert!(e.ask("porque").texto.starts_with("Concluí"));
        assert!(e.ask("no tengo conexión wifi").regla.unwrap().starts_with("R2"));
    }

    #[test]
    fn nombre_de_modelo_legible() {
        assert_eq!(llm::nombre_corto("bartowski/Llama-3.2-3B-Instruct-GGUF:Q4_K_M"), "Llama 3.2 3B Instruct");
    }

    #[test]
    fn la_red_entiende_frases_sin_palabras_clave() {
        let mut e = engine();
        for (frase, regla) in [("la computadora va super despacio", "R3"), ("no se escucha nada", "R9"), ("me aparecen ventanas extrañas", "R6")] {
            let r = e.ask(frase);
            assert_eq!(r.fuente, "Red neuronal", "{frase}");
            assert!(r.regla.as_deref().unwrap().starts_with(regla), "{frase} -> {:?}", r.regla);
        }
        assert!(e.ask("¿por qué?").texto.contains("red neuronal"));
    }

    #[test]
    fn el_saludo_no_tapa_el_problema_y_hay_reglas_nuevas() {
        let mut e = engine();
        assert!(e.ask("hola, no tengo internet").regla.unwrap().starts_with("R2"));
        assert!(e.ask("mi teclado no escribe").regla.unwrap().starts_with("R11"));
        assert!(e.ask("el bluetooth no se activa").regla.unwrap().starts_with("R14"));
    }
}
