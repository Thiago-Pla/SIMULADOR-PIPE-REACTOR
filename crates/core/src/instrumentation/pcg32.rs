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
}
