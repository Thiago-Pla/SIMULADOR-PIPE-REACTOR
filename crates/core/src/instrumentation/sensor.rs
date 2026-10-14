use crate::instrumentation::FirstOrder;

/// Instrumento de medición (termocupla/transmisor) con imperfecciones físicas.
#[derive(Debug, Clone, PartialEq)]
pub struct Sensor {
    lag: FirstOrder,
}

impl Sensor {
    /// Crea un nuevo sensor con constante de tiempo térmica `tau_s` [s] y lectura inicial `initial_truth` [K].
    pub fn new(tau_s: f64, initial_truth: f64) -> Self {
        Self {
            lag: FirstOrder::new(tau_s, initial_truth),
        }
    }

    /// Procesa el valor verdadero `truth` [K] durante un paso `dt` [s] a través del lag térmico.
    pub fn measure(&mut self, truth: f64, dt: f64) -> f64 {
        self.lag.step(truth, dt)
    }

    /// Retorna el último valor medido por el sensor [K].
    pub fn value(&self) -> f64 {
        self.lag.value()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sensor_lag_tau_zero_instantaneous() {
        // Con tau_s = 0, el sensor debe reflejar la verdad sin inercia
        let mut sensor = Sensor::new(0.0, 300.0);
        let measured = sensor.measure(350.0, 0.1);
        assert_eq!(measured, 350.0);
        assert_eq!(sensor.value(), 350.0);
    }

    #[test]
    fn test_sensor_lag_step_response_at_tau() {
        let tau_s = 3.0; // 3 segundos de constante térmica
        let initial_t = 300.0; // 300 K inicial
        let mut sensor = Sensor::new(tau_s, initial_t);

        let dt = 0.05;
        let mut t = 0.0;
        let truth = 380.0; // Salto térmico a 380 K (delta = 80 K)
        let mut measured = initial_t;

        while t < tau_s - 1e-9 {
            measured = sensor.measure(truth, dt);
            t += dt;
        }

        // En t = tau_s, debe haber subido el 63.212 % del salto (300 + 80 * 0.63212 = 350.5696 K)
        let delta = truth - initial_t;
        let expected = initial_t + delta * (1.0 - (-1.0_f64).exp());
        assert!(
            (measured - expected).abs() < 1e-4,
            "En t = tau_s la medición {measured} difiere del valor esperado {expected}"
        );
        assert!((sensor.value() - measured).abs() < 1e-12);
    }
}
