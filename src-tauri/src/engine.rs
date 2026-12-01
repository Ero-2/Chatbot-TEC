//! Motor de inferencia del sistema experto: compara los hechos del mensaje contra las reglas SI-ENTONCES.
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Clone)]
pub struct Rule {
    pub id: String,
    pub tema: String,
    pub si: Vec<String>,
    pub entonces: String,
}

#[derive(Serialize, Clone, Default)]
pub struct Reply {
    pub texto: String,
    pub regla: Option<String>,
    pub hechos: Vec<String>,
    pub certeza: f32,
}

pub struct Engine {
    rules: Vec<Rule>,
    last: Option<Reply>,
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
    pub fn new(json: &str) -> Self {
        Engine { rules: serde_json::from_str(json).expect("base de conocimiento inválida"), last: None }
    }

    pub fn ask(&mut self, input: &str) -> Reply {
        let hechos = facts(input);
        let frase = format!(" {} ", hechos.join(" "));
        if frase.contains(" porque ") || frase.contains(" por que ") {
            return self.explain();
        }
        // Cada regla suma un punto por cada condición presente; gana la de mayor puntaje.
        let best = self
            .rules
            .iter()
            .map(|r| (r, r.si.iter().filter(|c| hechos.contains(c)).cloned().collect::<Vec<_>>()))
            .max_by_key(|(_, m)| m.len());
        let reply = match best {
            Some((r, m)) if !m.is_empty() => Reply {
                texto: r.entonces.clone(),
                regla: Some(format!("{} ({})", r.id, r.tema)),
                certeza: (m.len() as f32 / 2.0).min(1.0),
                hechos: m,
            },
            _ => Reply {
                texto: "No tengo una regla para eso. Describe el problema con otras palabras (ej. \"mi laptop está lenta\" o \"no tengo internet\").".into(),
                ..Default::default()
            },
        };
        self.last = Some(reply.clone());
        reply
    }

    /// Módulo de explicación: justifica la última conclusión.
    fn explain(&self) -> Reply {
        let texto = match &self.last {
            Some(Reply { regla: Some(r), hechos, .. }) => {
                format!("Concluí eso porque se activó la regla {r}, ya que detecté los hechos: {}.", hechos.join(", "))
            }
            _ => "Aún no he llegado a ninguna conclusión que explicar.".into(),
        };
        Reply { texto, regla: Some("Explicación".into()), ..Default::default() }
    }

    pub fn temas(&self) -> Vec<String> {
        self.rules.iter().map(|r| r.tema.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostica_y_explica() {
        let mut e = Engine::new(include_str!("knowledge.json"));
        assert!(e.ask("Mi laptop está MUY lenta y se traba").regla.unwrap().starts_with("R3"));
        let exp = e.ask("¿Por qué?").texto;
        assert!(exp.starts_with("Concluí") && exp.contains("lenta, traba"), "{exp}");
        assert!(e.ask("porque").texto.starts_with("Concluí"));
        assert!(e.ask("no tengo conexión wifi").regla.unwrap().starts_with("R2"));
        assert!(e.ask("xyz").regla.is_none());
    }
}
