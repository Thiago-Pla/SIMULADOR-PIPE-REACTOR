/// Línea de retardo discreta (buffer circular de N muestras).
#[derive(Debug, Clone, PartialEq)]
pub struct DelayLine {
    buffer: Vec<f64>,
    index: usize,
    delay_samples: usize,
}

impl DelayLine {
    /// Crea una nueva línea de retardo de `delay_samples` muestras,
    /// inicializando todo el buffer con `initial_value`.
    pub fn new(delay_samples: usize, initial_value: f64) -> Self {
        Self {
            // Si delay_samples es 0, macro vec! crea un vector vacío de forma segura
            buffer: vec![initial_value; delay_samples],
            index: 0,
            delay_samples,
        }
    }

    /// Ingresa un nuevo valor a la línea de retardo y extrae el valor de hace N muestras.
    pub fn step(&mut self, input: f64) -> f64 {
        if self.delay_samples == 0 {
            return input;
        }

        // 1. Leemos el valor más antiguo
        let output = self.buffer[self.index];

        // 2. Sobrescribimos con la nueva muestra
        self.buffer[self.index] = input;

        // 3. Avanzamos el puntero de forma circular
        self.index = (self.index + 1) % self.delay_samples;

        // 4. Retornamos el valor antiguo
        output
    }

    /// Reinicia todo el buffer circular con `initial_value`.
    pub fn reset(&mut self, initial_value: f64) {
        self.buffer.fill(initial_value);
        self.index = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_delay_line_zero_delay() {
        // Con delay 0, la salida es instantánea (pasa directo)
        let mut dl = DelayLine::new(0, 300.0);
        assert_eq!(dl.step(350.0), 350.0);
        assert_eq!(dl.step(360.0), 360.0);
    }

    #[test]
    fn test_delay_line_one_sample_delay() {
        // Con delay 1, la salida es la muestra del paso anterior
        let mut dl = DelayLine::new(1, 300.0);

        // Al inicio debe entregar el valor con el que fue inicializado
        assert_eq!(dl.step(310.0), 300.0);
        // En el siguiente paso entrega la muestra 310.0
        assert_eq!(dl.step(320.0), 310.0);
        assert_eq!(dl.step(330.0), 320.0);
    }

    #[test]
    fn test_delay_line_n_samples_impulse() {
        let delay_samples = 4;
        let initial_val = 298.15;
        let mut dl = DelayLine::new(delay_samples, initial_val);

        // Los primeros N pasos deben entregar el valor inicial
        for _ in 0..delay_samples {
            assert_eq!(dl.step(0.0), initial_val);
        }

        // Ingresamos un impulso (valor 100.0) en t = delay_samples
        let out_impulse_in = dl.step(100.0);
        assert_eq!(out_impulse_in, 0.0);

        // Durante los siguientes (delay_samples - 1) pasos debe salir 0.0
        for _ in 0..(delay_samples - 1) {
            assert_eq!(dl.step(0.0), 0.0);
        }

        // Exactamente N pasos después de ingresar el 100.0, debe salir el 100.0
        assert_eq!(dl.step(0.0), 100.0);

        // Luego vuelve a 0.0
        assert_eq!(dl.step(0.0), 0.0);
    }
}
