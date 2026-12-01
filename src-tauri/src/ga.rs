//! Algoritmo genético que busca los mejores hiperparámetros de la red neuronal.
//! Cromosoma = (neuronas ocultas, tasa de aprendizaje, épocas). Aptitud = precisión en datos de validación.
use crate::nn::{Hyper, Mlp, Rng};
use serde::Serialize;

pub type Data = Vec<(Vec<(usize, f32)>, usize)>;

#[derive(Serialize, Clone)]
pub struct Generation {
    pub gen: usize,
    pub mejor: f32,
    pub promedio: f32,
    pub genes: Hyper,
}

#[derive(Serialize, Clone)]
pub struct Report {
    pub generaciones: Vec<Generation>,
    pub mejor: Hyper,
    pub precision_validacion: f32,
    pub poblacion: usize,
}

pub struct Config {
    pub poblacion: usize,
    pub generaciones: usize,
    pub mutacion: f32,
    pub elite: usize,
    pub torneo: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config { poblacion: 12, generaciones: 10, mutacion: 0.25, elite: 2, torneo: 3 }
    }
}

const HIDDEN: (usize, usize) = (4, 64);
const LR: (f32, f32) = (0.01, 0.5);
const EPOCHS: (usize, usize) = (10, 200);

fn random(rng: &mut Rng) -> Hyper {
    Hyper {
        hidden: HIDDEN.0 + rng.below(HIDDEN.1 - HIDDEN.0 + 1),
        lr: LR.0 + rng.f32() * (LR.1 - LR.0),
        epochs: EPOCHS.0 + rng.below(EPOCHS.1 - EPOCHS.0 + 1),
    }
}

/// Cruce uniforme: cada gen se hereda de uno de los dos padres al azar.
fn crossover(a: &Hyper, b: &Hyper, rng: &mut Rng) -> Hyper {
    Hyper {
        hidden: if rng.f32() < 0.5 { a.hidden } else { b.hidden },
        lr: if rng.f32() < 0.5 { a.lr } else { b.lr },
        epochs: if rng.f32() < 0.5 { a.epochs } else { b.epochs },
    }
}

/// Mutación: con probabilidad `p` cada gen se reemplaza por un valor aleatorio de su rango.
fn mutate(h: &mut Hyper, p: f32, rng: &mut Rng) {
    let r = random(rng);
    if rng.f32() < p { h.hidden = r.hidden; }
    if rng.f32() < p { h.lr = r.lr; }
    if rng.f32() < p { h.epochs = r.epochs; }
}

/// Aptitud: entrena con `train` y mide en `valid`. Pequeña penalización al tamaño para preferir redes ligeras.
fn fitness(h: &Hyper, train: &Data, valid: &Data, classes: usize) -> f32 {
    Mlp::train(train, classes, *h, 42).accuracy(valid) - 0.0002 * h.hidden as f32 - 0.00005 * h.epochs as f32
}

/// Divide los datos: 1 de cada 4 ejemplos va a validación.
pub fn split(data: &Data) -> (Data, Data) {
    let (v, t): (Vec<_>, Vec<_>) = data.iter().cloned().enumerate().partition(|(i, _)| i % 4 == 0);
    (t.into_iter().map(|x| x.1).collect(), v.into_iter().map(|x| x.1).collect())
}

pub fn evolve(data: &Data, classes: usize, cfg: &Config, seed: u64, mut progreso: impl FnMut(&Generation)) -> Report {
    let (train, valid) = split(data);
    let mut rng = Rng::new(seed);
    let mut pop: Vec<Hyper> = (0..cfg.poblacion).map(|_| random(&mut rng)).collect();
    let mut historial = Vec::new();
    let mut scored: Vec<(Hyper, f32)> = Vec::new();

    for gen in 1..=cfg.generaciones {
        // 1) Evaluación
        scored = pop.iter().map(|h| (*h, fitness(h, &train, &valid, classes))).collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        let g = Generation {
            gen,
            mejor: scored[0].1,
            promedio: scored.iter().map(|s| s.1).sum::<f32>() / scored.len() as f32,
            genes: scored[0].0,
        };
        progreso(&g);
        historial.push(g);
        if gen == cfg.generaciones {
            break;
        }
        // 2) Elitismo: los mejores pasan intactos
        let mut next: Vec<Hyper> = scored.iter().take(cfg.elite).map(|s| s.0).collect();
        // 3) Selección por torneo + cruce + mutación
        let torneo = |rng: &mut Rng| (0..cfg.torneo).map(|_| &scored[rng.below(scored.len())]).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
        while next.len() < cfg.poblacion {
            let (a, b) = (torneo(&mut rng), torneo(&mut rng));
            let mut hijo = crossover(&a, &b, &mut rng);
            mutate(&mut hijo, cfg.mutacion, &mut rng);
            next.push(hijo);
        }
        pop = next;
    }
    let mejor = scored[0].0;
    Report { precision_validacion: Mlp::train(&train, classes, mejor, 42).accuracy(&valid), mejor, generaciones: historial, poblacion: cfg.poblacion }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nn::features;

    #[test]
    fn la_aptitud_no_empeora() {
        let raw = [("pantalla negra", 0), ("monitor apagado", 0), ("imagen azul", 0), ("no hay sonido", 1), ("bocinas mudas", 1), ("audio roto", 1), ("monitor parpadea", 0), ("volumen bajo", 1)];
        let data: Data = raw.iter().map(|(t, y)| (features(t), *y)).collect();
        let r = evolve(&data, 2, &Config { poblacion: 6, generaciones: 4, ..Default::default() }, 1, |_| {});
        assert_eq!(r.generaciones.len(), 4);
        // Con elitismo, la mejor aptitud nunca baja entre generaciones
        assert!(r.generaciones.windows(2).all(|w| w[1].mejor >= w[0].mejor));
    }
}
