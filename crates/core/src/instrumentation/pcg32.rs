/// Generador pseudoaleatorio PCG32 (período 2^64, salida de 32 bits).
#[derive(Debug, Clone)]
pub struct Pcg32 {
    state: u64,
    inc: u64,
}

impl Pcg32 {
    /// Crea un nuevo generador con semilla `seed` e identificador de secuencia `stream`.
    pub fn new(seed: u64, stream: u64) -> Self {
        let mut rng = Self {
            state: 0,
            inc: (stream << 1) | 1,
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
