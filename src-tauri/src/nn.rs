//! Red neuronal (perceptrón multicapa) escrita desde cero: clasifica la intención del mensaje
//! cuando ninguna regla coincide. Entrada: bolsa de palabras + trigramas de caracteres (hashing).
use crate::engine::facts;

pub const DIM: usize = 1024;

/// Generador pseudoaleatorio xorshift64 (sin dependencias, reproducible con la misma semilla).
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    /// Número uniforme en [0, 1)
    pub fn f32(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn hash(s: &str) -> usize {
    // FNV-1a
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) as usize % DIM
}

/// Palabras vacías: no ayudan a distinguir el problema (artículos, pronombres y nombres genéricos del equipo).
const STOP: [&str; 44] = [
    "el", "la", "los", "las", "un", "una", "de", "del", "a", "al", "en", "y", "o", "que", "se", "me", "mi", "mis", "mas",
    "no", "si", "es", "esta", "va", "muy", "lo", "le", "por", "para", "con", "nada", "todo", "ya", "ni", "tengo", "tiene",
    "computadora", "compu", "pc", "laptop", "equipo", "maquina", "super", "cuando",
];

/// Convierte un texto en un vector disperso normalizado: (índice, valor).
/// Los trigramas permiten reconocer palabras mal escritas o con otra terminación ("lentisima" ~ "lenta").
pub fn features(text: &str) -> Vec<(usize, f32)> {
    let mut v = vec![0f32; DIM];
    for w in facts(text).into_iter().filter(|w| !STOP.contains(&w.as_str())) {
        v[hash(&format!("w:{w}"))] += 1.0;
        let chars: Vec<char> = format!("#{w}#").chars().collect();
        for t in chars.windows(3) {
            v[hash(&t.iter().collect::<String>())] += 1.0;
        }
    }
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    v.iter().enumerate().filter(|(_, x)| **x != 0.0).map(|(i, x)| (i, x / norm)).collect()
}

/// Hiperparámetros: son los "genes" que optimiza el algoritmo genético.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Hyper {
    pub hidden: usize,
    pub lr: f32,
    pub epochs: usize,
}

impl Default for Hyper {
    fn default() -> Self {
        Hyper { hidden: 24, lr: 0.15, epochs: 120 }
    }
}

/// Perceptrón multicapa: entrada (DIM) → capa oculta ReLU (hidden) → salida softmax (clases).
pub struct Mlp {
    w1: Vec<Vec<f32>>, // [hidden][DIM]
    b1: Vec<f32>,
    w2: Vec<Vec<f32>>, // [clases][hidden]
    b2: Vec<f32>,
}

impl Mlp {
    fn new(classes: usize, hyper: Hyper, rng: &mut Rng) -> Self {
        let mut init = |n_in: usize, rows: usize, cols: usize| {
            let s = (2.0 / n_in as f32).sqrt(); // inicialización He
            (0..rows).map(|_| (0..cols).map(|_| (rng.f32() * 2.0 - 1.0) * s).collect()).collect()
        };
        Mlp { w1: init(30, hyper.hidden, DIM), b1: vec![0.0; hyper.hidden], w2: init(hyper.hidden, classes, hyper.hidden), b2: vec![0.0; classes] }
    }

    /// Propagación hacia adelante: devuelve (activaciones ocultas, probabilidades).
    fn forward(&self, x: &[(usize, f32)]) -> (Vec<f32>, Vec<f32>) {
        let h: Vec<f32> = self.w1.iter().zip(&self.b1).map(|(w, b)| (b + x.iter().map(|(i, v)| w[*i] * v).sum::<f32>()).max(0.0)).collect();
        let z: Vec<f32> = self.w2.iter().zip(&self.b2).map(|(w, b)| b + w.iter().zip(&h).map(|(a, c)| a * c).sum::<f32>()).collect();
        let m = z.iter().cloned().fold(f32::MIN, f32::max);
        let e: Vec<f32> = z.iter().map(|v| (v - m).exp()).collect();
        let s: f32 = e.iter().sum();
        (h, e.iter().map(|v| v / s).collect())
    }

    /// Entrenamiento con descenso de gradiente estocástico y retropropagación (entropía cruzada).
    pub fn train(data: &[(Vec<(usize, f32)>, usize)], classes: usize, hyper: Hyper, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut net = Mlp::new(classes, hyper, &mut rng);
        let mut order: Vec<usize> = (0..data.len()).collect();
        for _ in 0..hyper.epochs {
            for i in (1..order.len()).rev() {
                order.swap(i, rng.below(i + 1)); // barajar (Fisher-Yates)
            }
            for &k in &order {
                let (x, y) = &data[k];
                let (h, p) = net.forward(x);
                // Gradiente de la salida: p - one_hot(y)
                let d2: Vec<f32> = p.iter().enumerate().map(|(c, v)| v - (c == *y) as u8 as f32).collect();
                // Gradiente de la capa oculta (derivada de ReLU)
                let d1: Vec<f32> = (0..h.len()).map(|j| if h[j] > 0.0 { d2.iter().zip(&net.w2).map(|(d, w)| d * w[j]).sum() } else { 0.0 }).collect();
                for (c, d) in d2.iter().enumerate() {
                    for j in 0..h.len() {
                        net.w2[c][j] -= hyper.lr * d * h[j];
                    }
                    net.b2[c] -= hyper.lr * d;
                }
                for (j, d) in d1.iter().enumerate().filter(|(_, d)| **d != 0.0) {
                    for (i, v) in x {
                        net.w1[j][*i] -= hyper.lr * d * v;
                    }
                    net.b1[j] -= hyper.lr * d;
                }
            }
        }
        net
    }

    /// Probabilidad de cada clase.
    pub fn probs(&self, x: &[(usize, f32)]) -> Vec<f32> {
        self.forward(x).1
    }

    /// Devuelve (clase más probable, probabilidad).
    pub fn predict(&self, x: &[(usize, f32)]) -> (usize, f32) {
        let p = self.probs(x);
        p.iter().enumerate().map(|(i, v)| (i, *v)).fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a })
    }

    pub fn accuracy(&self, data: &[(Vec<(usize, f32)>, usize)]) -> f32 {
        data.iter().filter(|(x, y)| self.predict(x).0 == *y).count() as f32 / data.len().max(1) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aprende_un_problema_sencillo() {
        let raw = [("pantalla negra", 0), ("monitor apagado", 0), ("no hay sonido", 1), ("bocinas mudas", 1)];
        let data: Vec<_> = raw.iter().map(|(t, y)| (features(t), *y)).collect();
        let net = Mlp::train(&data, 2, Hyper::default(), 7);
        assert_eq!(net.accuracy(&data), 1.0);
        assert_eq!(net.predict(&features("la pantalla se ve negra")).0, 0);
    }
}
