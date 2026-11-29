use crate::instrumentation::FirstOrder;
use crate::traits::Actuator;

#[derive(Debug, Clone, PartialEq)]
pub struct Valve {
    dynamics: FirstOrder,
    fj_min: f64,
    fj_max: f64,
}

impl Valve {
    pub fn clamp_cmd(cmd: f64) -> f64 {
        cmd.clamp(0.0, 100.0)
    }

    pub fn new(tau_v: f64, fj_min: f64, fj_max: f64, initial_pos_pct: f64) -> Self {
        let initial_pos_clamped = Self::clamp_cmd(initial_pos_pct);
        Self {
            dynamics: FirstOrder::new(tau_v, initial_pos_clamped),
            fj_min,
            fj_max,
        }
    }

    pub fn position_pct(&self) -> f64 {
        self.dynamics.value()
    }

    pub fn flow(&self) -> f64 {
        self.fj_min + (self.fj_max - self.fj_min) * (self.position_pct() / 100.0)
    }

    pub fn reset_pct(&mut self, pos_pct: f64) {
        self.dynamics.reset(Self::clamp_cmd(pos_pct));
    }
}

impl Actuator for Valve {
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
        let tau_test = 1.0;
        let fj_min_test = 0.0;
        let fj_max_test = 0.05;

        let valve_under = Valve::new(tau_test, fj_min_test, fj_max_test, -15.0);
        assert_eq!(valve_under.position_pct(), 0.0);

        let valve_over = Valve::new(tau_test, fj_min_test, fj_max_test, 120.0);
        assert_eq!(valve_over.position_pct(), 100.0);

        let valve_ok = Valve::new(tau_test, fj_min_test, fj_max_test, 55.0);
        assert_eq!(valve_ok.position_pct(), 55.0);
    }

    #[test]
    fn test_valve_actuator_limits() {
        let mut valve = Valve::new(0.5, 0.001, 0.05, 50.0);

        let mut fj = 0.0;
        for _ in 0..100 {
            fj = valve.step(-50.0, 0.1);
        }
        assert!(valve.position_pct().abs() < 1e-6);
        assert!((fj - 0.001).abs() < 1e-6);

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

        while t < tau - 1e-9 {
            fj = valve.step(100.0, dt);
            t += dt;
        }

        let expected_pct = 100.0 * (1.0 - (-1.0_f64).exp());
        assert!((valve.position_pct() - expected_pct).abs() < 1e-4);

        let expected_fj = fj_min + (fj_max - fj_min) * (expected_pct / 100.0);
        assert!((fj - expected_fj).abs() < 1e-6);
    }

    #[test]
    fn test_valve_flow_getter() {
        let valve = Valve::new(1.0, 0.01, 0.05, 50.0);
        assert!((valve.flow() - 0.03).abs() < 1e-6);
    }
}
