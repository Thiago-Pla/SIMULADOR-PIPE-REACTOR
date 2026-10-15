use core::sim::{Plant, rk4_step};
use core::traits::{Actuator, Dynamics, Sensor};
use core::types::{Inputs, State};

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

struct SyntheticHysteresisReactor;

impl Dynamics for SyntheticHysteresisReactor {
    fn deriv(&self, x: &State, u: &Inputs) -> State {
        let rate = 5.0 * (-120.0 / (x.t + 1e-3)).exp() * x.ca;
        let d_ca = (u.ca0 - x.ca) * 0.1 - rate;
        let d_cb = (u.cb0 - x.cb) * 0.1 + rate;
        let heat_reaction = 80.0 * rate;
        let heat_removal = (1.5 + 15.0 * u.fj) * (x.t - u.tj0);
        let heat_convection = 0.1 * (u.t0 - x.t);
        let d_t = heat_convection + heat_reaction - heat_removal;
        let d_tj = (u.tj0 - x.tj) * 0.2 + 0.05 * (x.t - x.tj);

        State {
            ca: d_ca,
            cb: d_cb,
            t: d_t,
            tj: d_tj,
        }
    }
}

#[test]
fn test_rk4_comparison_against_fine_step_reference() {
    let sys = SyntheticHysteresisReactor;
    let u = Inputs {
        f: 1.0,
        ca0: 10.0,
        cb0: 0.0,
        t0: 350.0,
        fj: 0.01,
        tj0: 290.0,
    };
    let x0 = State {
        ca: 10.0,
        cb: 0.0,
        t: 350.0,
        tj: 300.0,
    };
    let t_target: f64 = 10.0; // 10 segundos de horizonte simulado

    // 1. Simulación estándar con dt = 0.1 s
    let dt_coarse: f64 = 0.1;
    let steps_coarse = (t_target / dt_coarse).round() as usize;
    let mut x_coarse = x0;
    for _ in 0..steps_coarse {
        x_coarse = rk4_step(&sys, &x_coarse, &u, dt_coarse);
    }

    // 2. Simulación de referencia de alta resolución: paso 10x menor (dt = 0.01 s)
    let dt_fine: f64 = 0.01;
    let steps_fine = (t_target / dt_fine).round() as usize;
    let mut x_fine = x0;
    for _ in 0..steps_fine {
        x_fine = rk4_step(&sys, &x_fine, &u, dt_fine);
    }

    // 3. Verificación de discrepancia: debe ser mínima (< 1e-4 o 0.01%)
    let diff_t = (x_coarse.t - x_fine.t).abs();
    let diff_ca = (x_coarse.ca - x_fine.ca).abs();

    assert!(
        diff_t < 1e-3,
        "Discrepancia en temperatura ({diff_t} K) superó la cota de tolerancia"
    );
    assert!(
        diff_ca < 1e-4,
        "Discrepancia en concentración CA ({diff_ca}) superó la cota de tolerancia"
    );
}
