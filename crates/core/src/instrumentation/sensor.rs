use crate::instrumentation::{DelayLine, FirstOrder};

/// Instrumento de medición (termocupla/transmisor) con imperfecciones físicas.
#[derive(Debug, Clone, PartialEq)]
pub struct Sensor {
    lag: FirstOrder,
    delay: DelayLine,
    last_value: f64,
}

impl Sensor {
    /// Crea un nuevo sensor con:
    /// - `tau_s`: Constante de tiempo de lag térmico [s].
    /// - `delay_samples`: Retardo de transporte puro [número de muestras].
    /// - `initial_truth`: Valor inicial del proceso [K] (para inicializar lag y buffer).
    pub fn new(tau_s: f64, delay_samples: usize, initial_truth: f64) -> Self {
        Self {
            lag: FirstOrder::new(tau_s, initial_truth),
            delay: DelayLine::new(delay_samples, initial_truth),
            last_value: initial_truth,
        }
    }

    /// Procesa el valor verdadero `truth` [K] a través del lag y la línea de retardo.
    pub fn measure(&mut self, truth: f64, dt: f64) -> f64 {
        // 1. Aplicamos el lag térmico de la vaina metálica
        let lagged = self.lag.step(truth, dt);

        // 2. Pasamos el resultado por el retardo de transporte
        let delayed = self.delay.step(lagged);

        // 3. Guardamos el valor final para consultas
        self.last_value = delayed;

        delayed
    }

    /// Retorna la última medición disponible [K].
    pub fn value(&self) -> f64 {
        self.last_value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sensor_lag_tau_zero_instantaneous() {
        // Con delay = 0 y tau_s = 0, respuesta instantánea
        let mut sensor = Sensor::new(0.0, 0, 300.0);
        let measured = sensor.measure(350.0, 0.1);
        assert_eq!(measured, 350.0);
        assert_eq!(sensor.value(), 350.0);
    }

    #[test]
    fn test_sensor_lag_step_response_at_tau() {
        let tau_s = 3.0;
        let initial_t = 300.0;
        // Sin retardo puro (delay = 0)
        let mut sensor = Sensor::new(tau_s, 0, initial_t);

        let dt = 0.05;
        let mut t = 0.0;
        let truth = 380.0;
        let mut measured = initial_t;

        while t < tau_s - 1e-9 {
            measured = sensor.measure(truth, dt);
            t += dt;
        }

        let delta = truth - initial_t;
        let expected = initial_t + delta * (1.0 - (-1.0_f64).exp());
        assert!((measured - expected).abs() < 1e-4);
        assert!((sensor.value() - measured).abs() < 1e-12);
    }

    #[test]
    fn test_sensor_lag_and_delay_step_response() {
        let tau_s = 1.0;
        let delay_samples = 3;
        let initial_t = 300.0;
        let mut sensor = Sensor::new(tau_s, delay_samples, initial_t);

        let dt = 0.1;
        let truth = 350.0; // Escalón de 50 K

        // Los primeros N pasos (0, 1, 2) deben dar exactamente el valor inicial 300 K
        for step_i in 0..delay_samples {
            let m = sensor.measure(truth, dt);
            assert_eq!(
                m, initial_t,
                "En el paso {step_i} la medición debe ser {initial_t} por el retardo puro"
            );
        }

        // En el paso delay_samples (cuarto paso), debe salir la primera muestra con lag
        let m_after_delay = sensor.measure(truth, dt);
        assert!(
            m_after_delay > initial_t,
            "Tras N pasos, la medición debe comenzar a subir: {m_after_delay} > {initial_t}"
        );
        assert!(
            m_after_delay < truth,
            "La medición debe estar suavizada por el lag: {m_after_delay} < {truth}"
        );
    }
}
