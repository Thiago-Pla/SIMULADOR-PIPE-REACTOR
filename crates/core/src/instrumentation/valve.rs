use crate::instrumentation::FirstOrder;

/// Válvula de control con dinámica de primer orden y límites de apertura [0, 100] %.
#[derive(Debug, Clone, PartialEq)]
pub struct Valve {
    dynamics: FirstOrder,
    fj_min: f64,
    fj_max: f64,
}

impl Valve {
    /// Satura cualquier comando de apertura al rango físicamente válido [0.0, 100.0] %.
    pub fn clamp_cmd(cmd: f64) -> f64 {
        cmd.clamp(0.0, 100.0)
    }

    /// Crea una nueva válvula de control.
    ///
    /// # Parámetros
    /// - `tau_v`: Constante de tiempo del actuador [s].
    /// - `fj_min`: Caudal con 0 % de apertura [m^3 / s].
    /// - `fj_max`: Caudal con 100 % de apertura [m^3 / s].
    /// - `initial_pos_pct`: Posición inicial de apertura [%], saturada a [0, 100].
    pub fn new(tau_v: f64, fj_min: f64, fj_max: f64, initial_pos_pct: f64) -> Self {
        let initial_pos_clamped = Self::clamp_cmd(initial_pos_pct);
        Self {
            dynamics: FirstOrder::new(tau_v, initial_pos_clamped),
            fj_min,
            fj_max,
        }
    }

    /// Retorna la posición actual de apertura en porcentaje [0.0, 100.0] %.
    pub fn position_pct(&self) -> f64 {
        self.dynamics.value()
    }

    /// Retorna el caudal actual fj [m^3 / s] correspondiente a la posición de apertura.
    pub fn flow(&self) -> f64 {
        self.fj_min + (self.fj_max - self.fj_min) * (self.position_pct() / 100.0)
    }

    /// Retorna el caudal máximo con 100 % de apertura [m^3 / s].
    pub fn max_flow(&self) -> f64 {
        self.fj_max
    }

    /// Fuerza la posición interna de apertura en porcentaje [0.0, 100.0] %.
    pub fn reset_pct(&mut self, pos_pct: f64) {
        self.dynamics.reset(Self::clamp_cmd(pos_pct));
    }
}

use crate::traits::Actuator;

impl Actuator for Valve {
    /// Aplica un comando de apertura `cmd` [%] durante un paso `dt` [s] y retorna el caudal efectivo `fj` [m^3 / s].
    fn step(&mut self, cmd: f64, dt: f64) -> f64 {
        let cmd_sat = Self::clamp_cmd(cmd);
        self.dynamics.step(cmd_sat, dt);
        self.flow()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valve_clamp_cmd() {
        assert_eq!(Valve::clamp_cmd(-25.0), 0.0);
        assert_eq!(Valve::clamp_cmd(0.0), 0.0);
        assert_eq!(Valve::clamp_cmd(42.5), 42.5);
        assert_eq!(Valve::clamp_cmd(100.0), 100.0);
        assert_eq!(Valve::clamp_cmd(135.0), 100.0);
    }

    #[test]
    fn test_valve_initial_state_clamped() {
        // Parámetros de prueba
        let tau_test = 1.0;
        let fj_min_test = 0.0;
        let fj_max_test = 0.05;

        // Si se pide posición inicial negativa, debe saturar a 0 %
        let valve_under = Valve::new(tau_test, fj_min_test, fj_max_test, -15.0);
        assert_eq!(valve_under.position_pct(), 0.0);

        // Si se pide posición inicial > 100 %, debe saturar a 100 %
        let valve_over = Valve::new(tau_test, fj_min_test, fj_max_test, 120.0);
        assert_eq!(valve_over.position_pct(), 100.0);

        // Posición válida
        let valve_ok = Valve::new(tau_test, fj_min_test, fj_max_test, 55.0);
        assert_eq!(valve_ok.position_pct(), 55.0);
    }

    #[test]
    fn test_valve_actuator_limits() {
        // Válvula de prueba con tau = 0.5 s, fj en [0.001, 0.05] m^3/s
        let mut valve = Valve::new(0.5, 0.001, 0.05, 50.0);

        // Simulamos comando extremo negativo durante tiempo suficiente (10 s)
        let mut fj = 0.0;
        for _ in 0..100 {
            fj = valve.step(-50.0, 0.1);
        }
        assert!(valve.position_pct().abs() < 1e-6);
        assert!((fj - 0.001).abs() < 1e-6);

        // Simulamos comando extremo superior (150 %)
        for _ in 0..100 {
            fj = valve.step(150.0, 0.1);
        }
        assert!((valve.position_pct() - 100.0).abs() < 1e-6);
        assert!((fj - 0.05).abs() < 1e-6);
    }

    #[test]
    fn test_valve_actuator_step_response_at_tau() {
        let tau = 2.0;
        let fj_min = 0.0;
        let fj_max = 0.1;
        let mut valve = Valve::new(tau, fj_min, fj_max, 0.0);

        let dt = 0.05;
        let mut t = 0.0;
        let mut fj = 0.0;

        // Simulamos hasta t = tau ante escalón a 100 %
        while t < tau - 1e-9 {
            fj = valve.step(100.0, dt);
            t += dt;
        }

        // En t = tau, la posición debe alcanzar el 63.212 % y el caudal proporcional
        let expected_pct = 100.0 * (1.0 - (-1.0_f64).exp());
        assert!((valve.position_pct() - expected_pct).abs() < 1e-4);

        let expected_fj = fj_min + (fj_max - fj_min) * (expected_pct / 100.0);
        assert!((fj - expected_fj).abs() < 1e-6);
    }

    #[test]
    fn test_valve_flow_getter() {
        let valve = Valve::new(1.0, 0.01, 0.05, 50.0);
        // A 50 % de apertura, caudal debe ser el promedio exacto: 0.03 m^3/s
        assert!((valve.flow() - 0.03).abs() < 1e-6);
    }
}
