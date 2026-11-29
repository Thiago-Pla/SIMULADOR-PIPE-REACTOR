use std::f64::consts::PI;


#[derive(Debug, Clone)]
pub struct Pcg32 {
    state: u64,
    inc: u64,
    cached_gaussian: Option<f64>,
}

impl Pcg32 {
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

    // Genera el siguiente entero pseudoaleatorio de 32 bits.
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;

        self.state = old
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(self.inc);

        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;

        xorshifted.rotate_right(rot)
    }

    pub fn next_f64(&mut self) -> f64 {
        let high = self.next_u32() as u64;
        let low = self.next_u32() as u64;

        let combined = (high << 32) | low;

        let bits_53 = combined >> 11;

        (bits_53 as f64) / ((1u64 << 53) as f64)
    }
}


pub fn box_muller(u1: f64, u2: f64) -> (f64, f64) {
    let u1_prime = 1.0 - u1;

    let r = (-2.0 * u1_prime.ln()).sqrt();

    let theta = 2.0 * PI * u2;

    let (sin_theta, cos_theta) = theta.sin_cos();

    let z0 = r * cos_theta;
    let z1 = r * sin_theta;

    (z0, z1)
}

use crate::traits::NoiseSource;

impl NoiseSource for Pcg32 {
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

        assert!(
            (mean - 0.5).abs() < 0.015,
            "La media empírica {mean} difiere demasiado de 0.5"
        );
    }

    #[test]
    fn test_box_muller_known_values() {
        let (z0, z1) = box_muller(0.5, 0.0);
        let expected_r = (-2.0 * (0.5_f64).ln()).sqrt();
        assert!((z0 - expected_r).abs() < 1e-12);
        assert!(z1.abs() < 1e-12);
    }

    #[test]
    fn test_box_muller_avoids_ln_zero() {
        let (z0, z1) = box_muller(0.0, 0.5);
        assert!(z0.is_finite(), "z0 debe ser finito cuando u1 = 0.0");
        assert!(z1.is_finite(), "z1 debe ser finito cuando u1 = 0.0");
    }

    #[test]
    fn test_box_muller_radius_identity() {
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

        assert!(
            mean.abs() < 0.035,
            "La media empírica {mean} difiere demasiado de 0"
        );
        assert!(
            (std_dev - 1.0).abs() < 0.05,
            "El desvío estándar empírico {std_dev} no está dentro del 5 % de 1.0"
        );
    }
}
