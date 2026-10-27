use core::model::{CstrModel, ReactorParams};
use core::sim::Plant;
use core::traits::{Actuator, Dynamics, Sensor};
use core::types::{Inputs, State};
use std::env;

/// Modelo dinámico sintético no lineal con comportamiento tipo S-curve (Semana 2).
/// Contiene una fuente de generación de calor fuertemente no lineal (Arrhenius simplificada)
/// y un término de remoción de calor por camisa para exhibir biestabilidad/histéresis[cite: 1, 4].
struct SyntheticHysteresisReactor;

impl Dynamics for SyntheticHysteresisReactor {
    fn deriv(&self, x: &State, u: &Inputs) -> State {
        // Tasa no lineal inspirada en Arrhenius: f(T) = k0 * exp(-E / T)
        let rate = 5.0 * (-120.0 / (x.t + 1e-3)).exp() * x.ca;

        let d_ca = (u.ca0 - x.ca) * 0.1 - rate;
        let d_cb = (u.cb0 - x.cb) * 0.1 + rate;

        // Balance de energía: calor de reacción - enfriamiento por refrigerante fj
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

/// Válvula lineal de primer orden
struct FirstOrderValve {
    opening_pct: f64,
    tau: f64,
    max_flow: f64,
}

impl FirstOrderValve {
    fn new(tau: f64, max_flow: f64) -> Self {
        Self {
            opening_pct: 0.0,
            tau,
            max_flow,
        }
    }
}

impl Actuator for FirstOrderValve {
    fn step(&mut self, cmd: f64, dt: f64) -> f64 {
        let target = cmd.clamp(0.0, 100.0);
        let alpha = dt / (self.tau + dt);
        self.opening_pct += alpha * (target - self.opening_pct);
        (self.opening_pct / 100.0) * self.max_flow
    }
}

/// Sensor instrumental ideal
struct BasicSensor;

impl Sensor for BasicSensor {
    fn measure(&mut self, truth: f64, _dt: f64) -> f64 {
        truth
    }
}

fn run_step_response() {
    let dt: f64 = 0.1;
    let total_time: f64 = 60.0;
    let steps = (total_time / dt).round() as usize;

    let base_inputs = ReactorParams::default_reference_inputs();
    // Condición inicial en torno al estado estacionario de referencia
    let initial_state = State {
        ca: 1795.5,
        cb: 1795.5,
        t: 305.9,
        tj: 297.8,
    };

    let model = CstrModel::with_reference_params();
    let mut plant = Plant::new(
        model,
        FirstOrderValve::new(1.0, 0.05),
        BasicSensor,
        initial_state,
        base_inputs,
    );

    println!("mode,time_s,cmd_pct,fj_flow,ca,temp_k,measured_pv");

    let mut t = 0.0;
    for step_idx in 0..steps {
        let cmd = if t >= 10.0 { 60.0 } else { 10.0 };
        let measured_pv = plant.step(cmd, dt);

        if step_idx % 10 == 0 {
            println!(
                "step,{:.1},{:.1},{:.5},{:.4},{:.2},{:.2}",
                t, cmd, plant.inputs.fj, plant.state.ca, plant.state.t, measured_pv
            );
        }
        t += dt;
    }
}

fn run_hysteresis_sweep() {
    let dt: f64 = 0.1;
    // Rampa muy lenta para emular evolución cuasiestacionaria
    // 0% -> 100% en 100 segundos y 100% -> 0% en otros 100 segundos
    let sweep_duration: f64 = 100.0;
    let steps_per_ramp = (sweep_duration / dt).round() as usize;

    let initial_state = State {
        ca: 10.0,
        cb: 0.0,
        t: 370.0,
        tj: 300.0,
    };
    let base_inputs = Inputs {
        f: 1.0,
        ca0: 10.0,
        cb0: 0.0,
        t0: 350.0,
        fj: 0.0,
        tj0: 290.0,
    };

    let mut plant = Plant::new(
        SyntheticHysteresisReactor,
        FirstOrderValve::new(0.5, 0.05),
        BasicSensor,
        initial_state,
        base_inputs,
    );

    println!("direction,valve_cmd_pct,ca,temp_k,measured_pv");

    // 1. Rampa ascendente: apertura de 0% a 100%[cite: 2]
    for i in 0..=steps_per_ramp {
        let cmd = (i as f64 / steps_per_ramp as f64) * 100.0;
        let measured_pv = plant.step(cmd, dt);

        if i % 20 == 0 {
            println!(
                "ramp_up,{:.2},{:.4},{:.2},{:.2}",
                cmd, plant.state.ca, plant.state.t, measured_pv
            );
        }
    }

    // 2. Rampa descendente: cierre de 100% a 0%[cite: 2]
    for i in (0..=steps_per_ramp).rev() {
        let cmd = (i as f64 / steps_per_ramp as f64) * 100.0;
        let measured_pv = plant.step(cmd, dt);

        if i % 20 == 0 {
            println!(
                "ramp_down,{:.2},{:.4},{:.2},{:.2}",
                cmd, plant.state.ca, plant.state.t, measured_pv
            );
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("step");

    match mode {
        "hysteresis" => run_hysteresis_sweep(),
        "step" => run_step_response(),
        _ => {
            eprintln!(
                "Modo no reconocido: '{}'. Modos válidos: 'step', 'hysteresis'",
                mode
            );
            std::process::exit(1);
        }
    }
}
