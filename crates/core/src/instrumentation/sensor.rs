use crate::instrumentation::{DelayLine, FirstOrder};
use crate::traits::{NoiseSource, Sensor as SensorTrait};

/// Instrumento de medición (termocupla/transmisor) con lag, retardo y ruido aditivo.
#[derive(Debug, Clone, PartialEq)]
pub struct Sensor<N: NoiseSource> {
    lag: FirstOrder,
    delay: DelayLine,
    sigma: f64,
    noise_source: N,
    last_value: f64,
}

impl<N: NoiseSource> Sensor<N> {
    /// Crea un nuevo sensor configurando:
    /// - `tau_s`: Constante de tiempo de lag térmico [s].
    /// - `delay_samples`: Retardo de transporte [muestras].
    /// - `sigma`: Desvío estándar del ruido gaussiano aditivo [K].
    /// - `noise_source`: Generador de ruido pseudoaleatorio.
    /// - `initial_truth`: Valor inicial del proceso [K].
    pub fn new(
        tau_s: f64,
        delay_samples: usize,
        sigma: f64,
        noise_source: N,
        initial_truth: f64,
    ) -> Self {
        Self {
            lag: FirstOrder::new(tau_s, initial_truth),
            delay: DelayLine::new(delay_samples, initial_truth),
            sigma,
            noise_source,
            last_value: initial_truth,
        }
    }

    /// Retorna la última medición disponible [K].
    pub fn value(&self) -> f64 {
        self.last_value
    }

    /// Acceso mutable a la fuente de ruido (útil para pruebas y reinicio).
    pub fn noise_source_mut(&mut self) -> &mut N {
        &mut self.noise_source
    }

    /// Sincroniza el filtro lag, la línea de retardo y la última medición con `truth`
    /// sin reiniciar el generador de ruido.
    pub fn reset_to(&mut self, truth: f64) {
        self.lag.reset(truth);
        self.delay.reset(truth);
        self.last_value = truth;
    }
}

impl<N: NoiseSource> SensorTrait for Sensor<N> {
    /// Procesa el valor real `truth` [K] a través de:
    /// `truth -> lag (1.er orden) -> retardo (N muestras) -> + ruido(sigma)`
    fn measure(&mut self, truth: f64, dt: f64) -> f64 {
        // 1. Dinámica de primer orden (inercia térmica)
        let lagged = self.lag.step(truth, dt);

        // 2. Tiempo muerto de transporte
        let delayed = self.delay.step(lagged);

        // 3. Ruido aditivo (solo consumimos RNG si hay ruido)
        let final_val = if self.sigma > 0.0 {
            delayed + self.sigma * self.noise_source.sample()
        } else {
            delayed
        };

        // 4. Actualizamos y retornamos
        self.last_value = final_val;
        final_val
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instrumentation::Pcg32;
    use crate::traits::Sensor as SensorTrait;

    #[test]
    fn test_sensor_lag_tau_zero_instantaneous() {
        // Con sigma = 0.0, sin ruido
        let rng = Pcg32::new(1, 1);
        let mut sensor = Sensor::new(0.0, 0, 0.0, rng, 300.0);
        let measured = sensor.measure(350.0, 0.1);
        assert_eq!(measured, 350.0);
        assert_eq!(sensor.value(), 350.0);
    }

    #[test]
    fn test_sensor_lag_step_response_at_tau() {
        let tau_s = 3.0;
        let initial_t = 300.0;
        let rng = Pcg32::new(1, 1);
        let mut sensor = Sensor::new(tau_s, 0, 0.0, rng, initial_t);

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
        let rng = Pcg32::new(1, 1);
        let mut sensor = Sensor::new(tau_s, delay_samples, 0.0, rng, initial_t);

        let dt = 0.1;
        let truth = 350.0;

        for step_i in 0..delay_samples {
            let m = sensor.measure(truth, dt);
            assert_eq!(
                m, initial_t,
                "En el paso {step_i} la medición debe ser {initial_t} por el retardo puro"
            );
        }

        let m_after_delay = sensor.measure(truth, dt);
        assert!(m_after_delay > initial_t);
        assert!(m_after_delay < truth);
    }

    #[test]
    fn test_sensor_noise_reproducibility_and_sigma_scaling() {
        let rng1 = Pcg32::new(42, 5);
        let rng2 = Pcg32::new(42, 5);
        let sigma = 0.5; // 0.5 K de ruido
        let mut sensor1 = Sensor::new(0.0, 0, sigma, rng1, 300.0);
        let mut sensor2 = Sensor::new(0.0, 0, sigma, rng2, 300.0);

        // Con misma semilla, la secuencia ruidosa debe ser idéntica
        for _ in 0..100 {
            let m1 = sensor1.measure(300.0, 0.1);
            let m2 = sensor2.measure(300.0, 0.1);
            assert_eq!(m1, m2);
            // El valor medido debe fluctuar alrededor de 300 K
            assert_ne!(m1, 300.0);
        }
    }

    #[test]
    fn test_sensor_zero_sigma_does_not_consume_noise_source() {
        let rng = Pcg32::new(123, 1);
        let mut rng_copy = rng.clone();
        let mut sensor = Sensor::new(0.0, 0, 0.0, rng, 300.0);

        // Hacemos 50 mediciones con sigma = 0
        for _ in 0..50 {
            let m = sensor.measure(300.0, 0.1);
            assert_eq!(m, 300.0);
        }

        // Si no consumió el generador, el generador interno debe seguir en el mismo estado inicial
        assert_eq!(sensor.noise_source_mut().next_u32(), rng_copy.next_u32());
    }

    #[test]
    fn test_sensor_does_not_modify_truth_value() {
        let rng = Pcg32::new(999, 1);
        let mut sensor = Sensor::new(1.0, 2, 1.0, rng, 300.0);
        let truth = 350.123456789;
        let truth_before = truth;
        let _ = sensor.measure(truth, 0.1);
        assert_eq!(truth, truth_before, "El valor real no debe ser modificado");
    }
}
