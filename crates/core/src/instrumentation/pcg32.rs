/// Generador pseudoaleatorio PCG32 (período 2^64, salida de 32 bits).
#[derive(Debug, Clone)]
pub struct Pcg32 {
    state: u64,
    inc: u64,
    cached_gaussian: Option<f64>,
}

impl Pcg32 {
    /// Crea un nuevo generador con semilla `seed` e identificador de secuencia `stream`.
    pub fn new(seed: u64, stream: u64) -> Self {
        let mut rng = Self {
            state: 0,
            inc: (stream << 1) | 1,
            cached_gaussian: None,
        };

        // Primer avance de estado
        rng.next_u32();
        // Suma de la semilla con desbordamiento
        rng.state = rng.state.wrapping_add(seed);
        // Segundo avance de estado
        rng.next_u32();

        rng
    }

    /// Genera el siguiente entero pseudoaleatorio de 32 bits.
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;

        // Avanza el estado LCG interno
        self.state = old
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(self.inc);

        // Permutación de salida XSH-RR
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;

        xorshifted.rotate_right(rot)
    }

    /// Genera un número pseudoaleatorio en el intervalo [0.0, 1.0) con distribución uniforme.
    ///
    /// Utiliza 53 bits de aleatoriedad (precisión completa de la mantisa de `f64`).
    pub fn next_f64(&mut self) -> f64 {
        // Necesitamos 53 bits, así que llamamos a next_u32() dos veces (32 + 32 = 64 bits)
        let high = self.next_u32() as u64;
        let low = self.next_u32() as u64;

        // Combinamos ambos u32 en un solo u64
        let combined = (high << 32) | low;

        // Extraemos exactamente 53 bits desplazando 11 bits a la derecha (64 - 11 = 53)
        // Esto nos da un entero en el rango [0, 2^53 - 1]
        let bits_53 = combined >> 11;

        // Convertimos a f64 y dividimos por 2^53 (9_007_199_254_740_992.0)
        // El valor máximo posible es (2^53 - 1) / 2^53, garantizando que nunca devuelva 1.0
        (bits_53 as f64) / ((1u64 << 53) as f64)
    }
}

use std::f64::consts::PI;

/// Transforma un par de valores uniformes en [0.0, 1.0) en dos valores normales estándar N(0, 1) independientes.
///
/// Protege numéricamente contra `ln(0)` utilizando `1.0 - u1`.
pub fn box_muller(u1: f64, u2: f64) -> (f64, f64) {
    // Definimos u1' = 1.0 - u1 para evitar ln(0).
    // Como u1 pertenece a [0.0, 1.0), u1' estará estrictamente en (0.0, 1.0].
    let u1_prime = 1.0 - u1;

    // Calculamos el radio R de las coordenadas polares
    let r = (-2.0 * u1_prime.ln()).sqrt();

    // Calculamos el ángulo theta
    let theta = 2.0 * PI * u2;

    // Calculamos simultáneamente el seno y el coseno (es más rápido que llamarlos por separado)
    let (sin_theta, cos_theta) = theta.sin_cos();

    // Proyectamos a coordenadas cartesianas
    let z0 = r * cos_theta;
    let z1 = r * sin_theta;

    (z0, z1)
}

use crate::traits::NoiseSource;

impl NoiseSource for Pcg32 {
    /// Genera una muestra de ruido con distribución normal estándar N(0, 1).
    ///
    /// Alterna entre entregar un valor cacheado y computar un nuevo par mediante Box-Muller.
    fn sample(&mut self) -> f64 {
        if let Some(val) = self.cached_gaussian.take() {
            val
        } else {
            let u1 = self.next_f64();
            let u2 = self.next_f64();
            let (z0, z1) = box_muller(u1, u2);
            self.cached_gaussian = Some(z1);
            z0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traits::NoiseSource;

    #[test]
    fn test_pcg32_reference_vector() {
        // Vector de prueba oficial de referencia de PCG32
        let mut rng = Pcg32::new(42, 54);
        assert_eq!(rng.next_u32(), 0xa15c_02b7);
        assert_eq!(rng.next_u32(), 0x7b47_f409);
        assert_eq!(rng.next_u32(), 0xba1d_3330);
    }

    #[test]
    fn test_pcg32_reproducibility() {
        let mut rng1 = Pcg32::new(12345, 1);
        let mut rng2 = Pcg32::new(12345, 1);
        for _ in 0..100 {
            assert_eq!(rng1.next_u32(), rng2.next_u32());
        }
    }

    #[test]
    fn test_pcg32_different_seeds_produce_different_sequences() {
        let mut rng1 = Pcg32::new(1, 1);
        let mut rng2 = Pcg32::new(2, 1);
        assert_ne!(rng1.next_u32(), rng2.next_u32());
    }

    #[test]
    fn test_pcg32_next_f64_range() {
        let mut rng = Pcg32::new(999, 1);
        for _ in 0..10_000 {
            let val = rng.next_f64();
            assert!(
                (0.0..1.0).contains(&val),
                "El valor {val} está fuera del rango [0.0, 1.0)"
            );
        }
    }

    #[test]
    fn test_pcg32_next_f64_mean() {
        let mut rng = Pcg32::new(123_456, 1);
        let n = 10_000;
        let sum: f64 = (0..n).map(|_| rng.next_f64()).sum();
        let mean = sum / (n as f64);

        // La media teórica de U[0, 1) es 0.5. Con N=10000, el error estándar es ~0.0029.
        // Tolerancia de 0.015 (~5 desvíos estándar de la media).
        assert!(
            (mean - 0.5).abs() < 0.015,
            "La media empírica {mean} difiere demasiado de 0.5"
        );
    }

    #[test]
    fn test_box_muller_known_values() {
        // Con u1 = 0.5 (u1' = 0.5) y u2 = 0.0:
        // R = sqrt(-2 * ln(0.5)) = sqrt(2 * ln(2)) ~= 1.1774100225154747
        // theta = 2 * PI * 0.0 = 0 -> cos(0) = 1, sin(0) = 0
        let (z0, z1) = box_muller(0.5, 0.0);
        let expected_r = (-2.0 * (0.5_f64).ln()).sqrt();
        assert!((z0 - expected_r).abs() < 1e-12);
        assert!(z1.abs() < 1e-12);
    }

    #[test]
    fn test_box_muller_avoids_ln_zero() {
        // u1 = 0.0 podría provocar ln(0) = -inf si no se protege
        let (z0, z1) = box_muller(0.0, 0.5);
        assert!(z0.is_finite(), "z0 debe ser finito cuando u1 = 0.0");
        assert!(z1.is_finite(), "z1 debe ser finito cuando u1 = 0.0");
    }

    #[test]
    fn test_box_muller_radius_identity() {
        // Propiedad geométrica: z0^2 + z1^2 == R^2 == -2 * ln(1.0 - u1)
        let u1 = 0.3;
        let u2 = 0.7;
        let (z0, z1) = box_muller(u1, u2);
        let expected_r2 = -2.0 * (1.0 - u1).ln();
        let calculated_r2 = z0 * z0 + z1 * z1;
        assert!((calculated_r2 - expected_r2).abs() < 1e-12);
    }

    #[test]
    fn test_pcg32_noise_source_reproducibility() {
        let mut rng1 = Pcg32::new(777, 10);
        let mut rng2 = Pcg32::new(777, 10);
        for _ in 0..1_000 {
            assert_eq!(rng1.sample(), rng2.sample());
        }
    }
    #[test]
    fn test_pcg32_noise_source_statistics() {
        let mut rng = Pcg32::new(42, 1);
        let n = 10_000;
        let samples: Vec<f64> = (0..n).map(|_| rng.sample()).collect();
        let mean = samples.iter().sum::<f64>() / (n as f64);
        let variance = samples.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / ((n - 1) as f64);
        let std_dev = variance.sqrt();
        // 1. Media teórica = 0. Error estándar con N=10000 es sigma / sqrt(N) = 1 / 100 = 0.01.
        // Tolerancia de 0.035 (~3.5 errores estándar).
        assert!(
            mean.abs() < 0.035,
            "La media empírica {mean} difiere demasiado de 0"
        );
        // 2. Desviación estándar teórica = 1.0. Debe estar dentro del 5 % de 1 (0.95 <= std_dev <= 1.05).
        assert!(
            (std_dev - 1.0).abs() < 0.05,
            "El desvío estándar empírico {std_dev} no está dentro del 5 % de 1.0"
        );
    }
}
