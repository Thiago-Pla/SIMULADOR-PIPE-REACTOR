pub mod adaptive;
pub mod room;
pub mod sala;

pub use adaptive::{MAX_SUBSTEPS, rk4_adaptive, rk4_step_doubling};
pub use room::{RoomSimulator, SimulationCheckpoint};
pub use sala::{Lectura, SalaSim};

use crate::traits::{Actuator, Dynamics, Sensor, StateVector};
use crate::types::{Inputs, State};

pub fn rk4_step<S: StateVector, D: Dynamics<S>>(system: &D, x: &S, u: &Inputs, dt: f64) -> S {
    rk4_core(system, x, u, dt, false)
}

pub fn rk4_step_safe<S: StateVector, D: Dynamics<S>>(system: &D, x: &S, u: &Inputs, dt: f64) -> S {
    rk4_core(system, x, u, dt, true)
}

fn rk4_core<S: StateVector, D: Dynamics<S>>(
    system: &D,
    x: &S,
    u: &Inputs,
    dt: f64,
    clamp: bool,
) -> S {
    // x + h * k, opcionalmente proyectado al dominio físico
    let stage = |k: &S, h: f64| -> S {
        let mut s = x.add(&k.scale(h));
        if clamp {
            s.clamp_physical();
        }
        s
    };

    let k1 = system.deriv(x, u);
    let k2 = system.deriv(&stage(&k1, 0.5 * dt), u);
    let k3 = system.deriv(&stage(&k2, 0.5 * dt), u);
    let k4 = system.deriv(&stage(&k3, dt), u);

    let weighted_deriv = k1
        .add(&k2.scale(2.0))
        .add(&k3.scale(2.0))
        .add(&k4)
        .scale(1.0 / 6.0);

    let mut next = x.add(&weighted_deriv.scale(dt));
    if clamp {
        next.clamp_physical();
    }
    next
}

pub struct Plant<D: Dynamics, A: Actuator, S: Sensor> {
    pub model: D,
    pub valve: A,
    pub sensor_temp: S,
    pub state: State,
    pub inputs: Inputs,
}

impl<D: Dynamics, A: Actuator, S: Sensor> Plant<D, A, S> {
    pub fn new(
        model: D,
        valve: A,
        sensor_temp: S,
        initial_state: State,
        base_inputs: Inputs,
    ) -> Self {
        Self {
            model,
            valve,
            sensor_temp,
            state: initial_state,
            inputs: base_inputs,
        }
    }

    pub fn step(&mut self, cmd: f64, dt: f64) -> f64 {
        let fj = self.valve.step(cmd, dt);
        self.inputs.fj = fj;

        self.state = rk4_step(&self.model, &self.state, &self.inputs, dt);

        self.sensor_temp.measure(self.state.t, dt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traits::{Actuator, Dynamics, Sensor};
    use crate::types::{Inputs, State};

    fn dummy_inputs() -> Inputs {
        Inputs {
            f: 0.0,
            ca0: 0.0,
            cb0: 0.0,
            t0: 0.0,
            fj: 0.0,
            tj0: 0.0,
        }
    }

    struct ExponentialDecay;

    impl Dynamics for ExponentialDecay {
        fn deriv(&self, x: &State, _u: &Inputs) -> State {
            State {
                ca: -x.ca,
                cb: 0.0,
                t: 0.0,
                tj: 0.0,
            }
        }
    }

    struct LinearTwoStateSystem;

    impl Dynamics for LinearTwoStateSystem {
        fn deriv(&self, x: &State, _u: &Inputs) -> State {
            State {
                ca: x.cb,
                cb: -x.ca,
                t: 0.0,
                tj: 0.0,
            }
        }
    }

    struct MockActuator {
        scale: f64,
    }

    impl Actuator for MockActuator {
        fn step(&mut self, cmd: f64, _dt: f64) -> f64 {
            cmd * self.scale
        }
    }

    struct MockSensor {
        offset: f64,
    }

    impl Sensor for MockSensor {
        fn measure(&mut self, truth: f64, _dt: f64) -> f64 {
            truth + self.offset
        }
    }

    struct MockThermalDynamics;

    impl Dynamics for MockThermalDynamics {
        fn deriv(&self, x: &State, u: &Inputs) -> State {
            State {
                ca: 0.0,
                cb: 0.0,
                t: -0.1 * x.t + u.fj,
                tj: 0.0,
            }
        }
    }

    #[test]
    fn test_rk4_exponential_decay_single_step() {
        let sys = ExponentialDecay;
        let u = dummy_inputs();
        let x0 = State {
            ca: 1.0,
            cb: 0.0,
            t: 0.0,
            tj: 0.0,
        };
        let dt: f64 = 0.1;

        let x1 = rk4_step(&sys, &x0, &u, dt);
        let exact = (-dt).exp();

        let error = (x1.ca - exact).abs();
        assert!(error < 1e-6, "Error {error} superó umbral esperado");
    }

    #[test]
    fn test_rk4_order_of_convergence() {
        let sys = ExponentialDecay;
        let u = dummy_inputs();
        let x0 = State {
            ca: 1.0,
            cb: 0.0,
            t: 0.0,
            tj: 0.0,
        };
        let t_final: f64 = 2.0;

        let run_sim = |dt: f64| -> f64 {
            let steps = (t_final / dt).round() as usize;
            let mut x = x0;
            for _ in 0..steps {
                x = rk4_step(&sys, &x, &u, dt);
            }
            let exact = (-t_final).exp();
            (x.ca - exact).abs()
        };

        let dt1: f64 = 0.2;
        let dt2: f64 = 0.1;

        let error1 = run_sim(dt1);
        let error2 = run_sim(dt2);

        let ratio = error1 / error2;
        assert!(
            ratio > 14.0 && ratio < 17.5,
            "Ratio {ratio} no cumple orden 4 (~16)"
        );
    }

    #[test]
    fn test_rk4_linear_two_state_system() {
        let sys = LinearTwoStateSystem;
        let u = dummy_inputs();
        let mut x = State {
            ca: 1.0,
            cb: 0.0,
            t: 0.0,
            tj: 0.0,
        };
        let dt: f64 = 0.05;
        let t_target: f64 = 1.0;
        let steps = (t_target / dt).round() as usize;

        for _ in 0..steps {
            x = rk4_step(&sys, &x, &u, dt);
        }

        let exact_ca = t_target.cos();
        let exact_cb = -t_target.sin();

        assert!((x.ca - exact_ca).abs() < 1e-5);
        assert!((x.cb - exact_cb).abs() < 1e-5);
    }

    #[test]
    fn test_plant_step_execution_and_data_flow() {
        let model = MockThermalDynamics;
        let valve = MockActuator { scale: 0.5 };
        let sensor = MockSensor { offset: 1.5 };
        let initial_state = State {
            ca: 0.0,
            cb: 0.0,
            t: 10.0,
            tj: 0.0,
        };
        let base_inputs = dummy_inputs();

        let mut plant = Plant::new(model, valve, sensor, initial_state, base_inputs);

        let dt: f64 = 0.1;
        let cmd: f64 = 20.0; // Debería producir fj = 10.0

        let measured_pv = plant.step(cmd, dt);

        assert_eq!(plant.inputs.fj, 10.0);
        assert!(plant.state.t > 10.0);
        assert_eq!(measured_pv, plant.state.t + 1.5);
    }
}
