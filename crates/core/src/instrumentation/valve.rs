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
}
