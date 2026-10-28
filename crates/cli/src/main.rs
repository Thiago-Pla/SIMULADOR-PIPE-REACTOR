use core::model::{CstrModel, ReactorParams, find_steady_states};
use core::pid::{ControllerType, LoopProcess, TuningRule, ZieglerNichols};
use core::sim::Plant;
use core::traits::{Actuator, Sensor};
use core::types::{Inputs, State};
use std::env;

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

/// Proceso de lazo cerrado que adapta la `Plant` del `CstrModel` a la interfaz `LoopProcess`.
///
/// Dado que el reactor es refrigerado por camisa, un incremento de la apertura de válvula
/// disminuye la temperatura (acción de enfriamiento). Para sintonizar con la convención estándar
/// del relé de Åström-Hägglund (donde un comando positivo busca calentar y uno negativo enfriar),
/// el comando a la válvula se calcula como acción directa: `valve_cmd = 2 * u_bias - u_relay`.
struct CstrPlantProcess {
    plant: Plant<CstrModel, FirstOrderValve, BasicSensor>,
    u_bias: f64,
    initial_state: State,
    initial_inputs: Inputs,
}

impl CstrPlantProcess {
    fn new(
        model: CstrModel,
        valve: FirstOrderValve,
        sensor: BasicSensor,
        initial_state: State,
        initial_inputs: Inputs,
        u_bias: f64,
    ) -> Self {
        let plant = Plant::new(model, valve, sensor, initial_state, initial_inputs);
        Self {
            plant,
            u_bias,
            initial_state,
            initial_inputs,
        }
    }
}

impl LoopProcess for CstrPlantProcess {
    fn step(&mut self, u_relay: f64, dt: f64) -> f64 {
        // Enfriamiento: cuando el relé pide calentar (u_relay > u_bias) cerramos la válvula;
        // cuando pide enfriar (u_relay < u_bias) abrimos la válvula.
        let valve_cmd = 2.0 * self.u_bias - u_relay;
        self.plant.step(valve_cmd, dt)
    }

    fn reset(&mut self) {
        self.plant.state = self.initial_state;
        self.plant.inputs = self.initial_inputs;
        self.plant.valve = FirstOrderValve::new(1.0, 0.05);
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
    let model = CstrModel::with_reference_params();

    // Tabla analítica de estados estacionarios y multiplicidad
    println!("# ==========================================================================");
    println!("# Análisis analítico de estados estacionarios y multiplicidad (Van Heerden)");
    println!("# cmd_pct | fj (m^3/s) | N_ss | T_ss (K)               | CA_ss (mol/m^3)");
    println!("# --------+------------+------+------------------------+--------------------");
    for &pct in &[0.0, 5.0, 10.0, 15.0, 20.0, 50.0, 100.0] {
        let mut u_test = ReactorParams::default_reference_inputs();
        u_test.fj = (pct / 100.0) * 0.05;
        let ss = find_steady_states(&model, &u_test);
        let temps = ss
            .iter()
            .map(|s| format!("{:.1}", s.t))
            .collect::<Vec<_>>()
            .join(", ");
        let cas = ss
            .iter()
            .map(|s| format!("{:.1}", s.ca))
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "# {:6.1}% | {:10.5} | {:4} | {:22} | {}",
            pct,
            u_test.fj,
            ss.len(),
            temps,
            cas
        );
    }
    println!("# ==========================================================================");

    let dt: f64 = 0.1;
    let sweep_duration: f64 = 500.0;
    let steps_per_ramp = (sweep_duration / dt).round() as usize;

    let mut base_inputs = ReactorParams::default_reference_inputs();
    base_inputs.fj = 0.0;
    let initial_steady = find_steady_states(&model, &base_inputs);
    let initial_state = initial_steady.first().copied().unwrap_or(State {
        ca: 20.3,
        cb: 20.3,
        t: 387.4,
        tj: 387.4,
    });

    let mut plant = Plant::new(
        model,
        FirstOrderValve::new(0.5, 0.05),
        BasicSensor,
        initial_state,
        base_inputs,
    );

    println!("direction,valve_cmd_pct,ca,temp_k,measured_pv");

    // 1. Rampa ascendente: apertura de 0% a 100%
    for i in 0..=steps_per_ramp {
        let cmd = (i as f64 / steps_per_ramp as f64) * 100.0;
        let measured_pv = plant.step(cmd, dt);

        if i % 50 == 0 {
            println!(
                "ramp_up,{:.2},{:.4},{:.2},{:.2}",
                cmd, plant.state.ca, plant.state.t, measured_pv
            );
        }
    }

    // 2. Rampa descendente: cierre de 100% a 0%
    for i in (0..=steps_per_ramp).rev() {
        let cmd = (i as f64 / steps_per_ramp as f64) * 100.0;
        let measured_pv = plant.step(cmd, dt);

        if i % 50 == 0 {
            println!(
                "ramp_down,{:.2},{:.4},{:.2},{:.2}",
                cmd, plant.state.ca, plant.state.t, measured_pv
            );
        }
    }
}

fn run_ziegler_tuning() {
    let model = CstrModel::with_reference_params();
    let base_inputs = ReactorParams::default_reference_inputs();
    let u_bias = 10.0; // 10 % de apertura nominal (fj = 0.005 m^3/s)

    // Condición inicial en torno al estado estacionario de referencia
    let initial_state = State {
        ca: 1795.5,
        cb: 1795.5,
        t: 305.89,
        tj: 297.77,
    };

    let mut process = CstrPlantProcess::new(
        model,
        FirstOrderValve::new(1.0, 0.05),
        BasicSensor,
        initial_state,
        base_inputs,
        u_bias,
    );

    let sp = initial_state.t;
    let relay_amplitude = 3.0; // % variación de la válvula: [7%, 13%]
    let dt = 0.1;
    let max_time = 300.0;

    println!("==========================================================================");
    println!(" Sintonización Ziegler-Nichols (Método del Relé de Åström-Hägglund)      ");
    println!("==========================================================================");
    println!("Punto de consigna (SP):       {:.2} K", sp);
    println!(
        "Apertura de polarización:     {:.1} % (fj = {:.5} m³/s)",
        u_bias, base_inputs.fj
    );
    println!("Amplitud del relé (d):        ±{:.1} %", relay_amplitude);
    println!("Paso de simulación (dt):      {:.2} s", dt);
    println!("--------------------------------------------------------------------------");

    match ZieglerNichols::find_ku_pu_relay(&mut process, sp, u_bias, relay_amplitude, dt, max_time)
    {
        Ok(critical) => {
            println!("Parámetros críticos identificados:");
            println!("  Ganancia última (Ku):       {:.2} %/K", critical.ku);
            println!("  Período último (Pu):        {:.2} s", critical.pu);
            println!("--------------------------------------------------------------------------");
            println!("Reglas de sintonía recomendadas:");
            println!("Regla               | Tipo |   Kp (%/K)   |    Ti (s)    |    Td (s)");
            println!("--------------------+------+--------------+--------------+-------------");

            let rules = [
                (
                    TuningRule::ClassicZieglerNichols,
                    ControllerType::P,
                    "ZN Clásico",
                ),
                (
                    TuningRule::ClassicZieglerNichols,
                    ControllerType::PI,
                    "ZN Clásico",
                ),
                (
                    TuningRule::ClassicZieglerNichols,
                    ControllerType::PID,
                    "ZN Clásico",
                ),
                (
                    TuningRule::TyreusLuyben,
                    ControllerType::PI,
                    "Tyreus-Luyben",
                ),
                (
                    TuningRule::TyreusLuyben,
                    ControllerType::PID,
                    "Tyreus-Luyben",
                ),
                (
                    TuningRule::NoOvershoot,
                    ControllerType::PID,
                    "Sin sobrepaso",
                ),
                (
                    TuningRule::PessenIntegral,
                    ControllerType::PID,
                    "Pessen Integral",
                ),
            ];

            for (rule, ctype, name) in rules {
                if let Ok(cfg) = ZieglerNichols::calculate_tuning(critical, rule, ctype) {
                    let ti_str = if cfg.ti.is_infinite() {
                        "     ∞    ".to_string()
                    } else {
                        format!("{:10.2}", cfg.ti)
                    };
                    let type_str = match ctype {
                        ControllerType::P => "P  ",
                        ControllerType::PI => "PI ",
                        ControllerType::PID => "PID",
                    };
                    println!(
                        "{:19} | {}  | {:12.2} | {} | {:11.2}",
                        name, type_str, cfg.kp, ti_str, cfg.td
                    );
                }
            }
            println!("==========================================================================");
        }
        Err(e) => {
            eprintln!("Error al determinar parámetros críticos: {:?}", e);
            std::process::exit(1);
        }
    }
}

fn run_ziegler_tuning() {
    let model = CstrModel::with_reference_params();
    let base_inputs = ReactorParams::default_reference_inputs();
    let u_bias = 10.0; // 10 % de apertura nominal (fj = 0.005 m^3/s)

    // Condición inicial en torno al estado estacionario de referencia
    let initial_state = State {
        ca: 1795.5,
        cb: 1795.5,
        t: 305.89,
        tj: 297.77,
    };

    let mut process = CstrPlantProcess::new(
        model,
        FirstOrderValve::new(1.0, 0.05),
        BasicSensor,
        initial_state,
        base_inputs,
        u_bias,
    );

    let sp = initial_state.t;
    let relay_amplitude = 3.0; // % variación de la válvula: [7%, 13%]
    let dt = 0.1;
    let max_time = 300.0;

    println!("==========================================================================");
    println!(" Sintonización Ziegler-Nichols (Método del Relé de Åström-Hägglund)      ");
    println!("==========================================================================");
    println!("Punto de consigna (SP):       {:.2} K", sp);
    println!(
        "Apertura de polarización:     {:.1} % (fj = {:.5} m³/s)",
        u_bias, base_inputs.fj
    );
    println!("Amplitud del relé (d):        ±{:.1} %", relay_amplitude);
    println!("Paso de simulación (dt):      {:.2} s", dt);
    println!("--------------------------------------------------------------------------");

    match ZieglerNichols::find_ku_pu_relay(&mut process, sp, u_bias, relay_amplitude, dt, max_time) {
        Ok(critical) => {
            println!("Parámetros críticos identificados:");
            println!("  Ganancia última (Ku):       {:.2} %/K", critical.ku);
            println!("  Período último (Pu):        {:.2} s", critical.pu);
            println!("--------------------------------------------------------------------------");
            println!("Reglas de sintonía recomendadas:");
            println!("Regla               | Tipo |   Kp (%/K)   |    Ti (s)    |    Td (s)");
            println!("--------------------+------+--------------+--------------+-------------");

            let rules = [
                (
                    TuningRule::ClassicZieglerNichols,
                    ControllerType::P,
                    "ZN Clásico",
                ),
                (
                    TuningRule::ClassicZieglerNichols,
                    ControllerType::PI,
                    "ZN Clásico",
                ),
                (
                    TuningRule::ClassicZieglerNichols,
                    ControllerType::PID,
                    "ZN Clásico",
                ),
                (
                    TuningRule::TyreusLuyben,
                    ControllerType::PI,
                    "Tyreus-Luyben",
                ),
                (
                    TuningRule::TyreusLuyben,
                    ControllerType::PID,
                    "Tyreus-Luyben",
                ),
                (
                    TuningRule::NoOvershoot,
                    ControllerType::PID,
                    "Sin sobrepaso",
                ),
                (
                    TuningRule::PessenIntegral,
                    ControllerType::PID,
                    "Pessen Integral",
                ),
            ];

            for (rule, ctype, name) in rules {
                if let Ok(cfg) = ZieglerNichols::calculate_tuning(critical, rule, ctype) {
                    let ti_str = if cfg.ti.is_infinite() {
                        "     ∞    ".to_string()
                    } else {
                        format!("{:10.2}", cfg.ti)
                    };
                    let type_str = match ctype {
                        ControllerType::P => "P  ",
                        ControllerType::PI => "PI ",
                        ControllerType::PID => "PID",
                    };
                    println!(
                        "{:19} | {}  | {:12.2} | {} | {:11.2}",
                        name, type_str, cfg.kp, ti_str, cfg.td
                    );
                }
            }
            println!("==========================================================================");
        }
        Err(e) => {
            eprintln!("Error al determinar parámetros críticos: {:?}", e);
            std::process::exit(1);
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("step");

    match mode {
        "hysteresis" => run_hysteresis_sweep(),
        "step" => run_step_response(),
        "ziegler" => run_ziegler_tuning(),
        _ => {
            eprintln!(
                "Modo no reconocido: '{}'. Modos válidos: 'step', 'hysteresis', 'ziegler'",
                mode
            );
            std::process::exit(1);
        }
    }
}
