use std::collections::VecDeque;

use crate::instrumentation::{Pcg32, Sensor, Valve};
use crate::pid::{ControlMode, PidConfig, PidController};
use crate::sim::rk4_adaptive;
use crate::traits::{Actuator as _, Dynamics, Sensor as _, StateVector};
use crate::types::{Inputs, ReactorKind, StepResult};

pub const CHECKPOINT_INTERVAL_S: f64 = 5.0;
pub const MAX_CHECKPOINTS: usize = 120;

#[derive(Clone)]
pub struct SimulationCheckpoint<S: StateVector> {
    pub ticks: u64,
    state: S,
    inputs: Inputs,
    valve: Valve,
    sensor: Sensor<Pcg32>,
    pid: PidController,
    pid_sp: f64,
    last_pv: f64,
    last_cmd: f64,
    stiffness_warning: bool,
}

/// Simulador de sala: reactor + válvula + sensor + PID + ruido + checkpoints
pub struct RoomSimulator<S: StateVector, D: Dynamics<S>> {
    kind: ReactorKind,
    model: D,
    state: S,
    inputs: Inputs,
    valve: Valve,
    sensor: Sensor<Pcg32>,
    pid: PidController,
    pid_sp: f64,
    temp_of: fn(&S) -> f64,
    dt: f64,
    tol: f64,
    ticks: u64,
    checkpoint_every: u64,
    epoch: u64,
    last_pv: f64,
    last_cmd: f64,
    stiffness_warning: bool,
    checkpoints: VecDeque<SimulationCheckpoint<S>>,
}

impl<S: StateVector, D: Dynamics<S>> RoomSimulator<S, D> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: ReactorKind,
        model: D,
        initial_state: S,
        inputs: Inputs,
        valve: Valve,
        sensor: Sensor<Pcg32>,
        pid_config: PidConfig,
        pid_sp: f64,
        temp_of: fn(&S) -> f64,
        dt: f64,
        tol: f64,
    ) -> Self {
        let mut sim = Self {
            kind,
            model,
            state: initial_state,
            inputs,
            valve,
            sensor,
            pid: PidController::new(pid_config),
            pid_sp,
            temp_of,
            dt,
            tol,
            ticks: 0,
            checkpoint_every: (CHECKPOINT_INTERVAL_S / dt).round().max(1.0) as u64,
            epoch: 0,
            last_pv: temp_of(&initial_state),
            last_cmd: 0.0,
            stiffness_warning: false,
            checkpoints: VecDeque::with_capacity(MAX_CHECKPOINTS),
        };
        sim.push_checkpoint(); // checkpoint en t = 0
        sim
    }

    /// Avanza un tick de dt segundos y devuelve el resultado de la integración.
    pub fn step(&mut self) -> StepResult<S> {
        // Medición (lag + retardo + ruido Pcg32) de la temperatura real
        let t_real = (self.temp_of)(&self.state);
        self.last_pv = self.sensor.measure(t_real, self.dt);
        // Control: el PID ya devuelve la salida manual si está en modo manual
        self.last_cmd = self.pid.step(self.last_pv, self.pid_sp, self.dt);
        // Válvula -> caudal de camisa
        self.inputs.fj = self.valve.step(self.last_cmd, self.dt);
        // Física con control de error
        let result = rk4_adaptive(&self.model, &self.state, &self.inputs, self.dt, self.tol);
        self.state = result.state;
        self.stiffness_warning = result.stiffness_warning;
        // Reloj entero y checkpoint periódico
        self.ticks += 1;
        if self.ticks.is_multiple_of(self.checkpoint_every) {
            self.push_checkpoint();
        }
        result
    }

    pub fn rewind_to(&mut self, target_time_s: f64) -> (u64, f64) {
        let target_ticks = (target_time_s.max(0.0) / self.dt).floor() as u64;
        // Si el objetivo es más viejo que el buffer, se usa el checkpoint más antiguo
        let idx = self
            .checkpoints
            .iter()
            .rposition(|c| c.ticks <= target_ticks)
            .unwrap_or(0);

        self.checkpoints.truncate(idx + 1);
        let cp = self.checkpoints[idx].clone();

        self.ticks = cp.ticks;
        self.state = cp.state;
        self.inputs = cp.inputs;
        self.valve = cp.valve;
        self.sensor = cp.sensor;
        self.pid = cp.pid;
        self.pid_sp = cp.pid_sp;
        self.last_pv = cp.last_pv;
        self.last_cmd = cp.last_cmd;
        self.stiffness_warning = cp.stiffness_warning;

        self.epoch += 1;
        (self.epoch, self.sim_time_s())
    }

    fn push_checkpoint(&mut self) {
        if self.checkpoints.len() == MAX_CHECKPOINTS {
            self.checkpoints.pop_front();
        }
        self.checkpoints.push_back(SimulationCheckpoint {
            ticks: self.ticks,
            state: self.state,
            inputs: self.inputs,
            valve: self.valve.clone(),
            sensor: self.sensor.clone(),
            pid: self.pid.clone(),
            pid_sp: self.pid_sp,
            last_pv: self.last_pv,
            last_cmd: self.last_cmd,
            stiffness_warning: self.stiffness_warning,
        });
    }

    pub fn kind(&self) -> ReactorKind {
        self.kind
    }
    pub fn state(&self) -> &S {
        &self.state
    }
    pub fn inputs(&self) -> &Inputs {
        &self.inputs
    }
    pub fn sim_time_s(&self) -> f64 {
        self.ticks as f64 * self.dt
    }
    pub fn ticks(&self) -> u64 {
        self.ticks
    }
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn t_real(&self) -> f64 {
        (self.temp_of)(&self.state)
    }

    pub fn t_measured(&self) -> f64 {
        self.last_pv
    }

    pub fn valve_cmd_pct(&self) -> f64 {
        self.last_cmd
    }
    pub fn stiffness_warning(&self) -> bool {
        self.stiffness_warning
    }
    pub fn pid_setpoint(&self) -> f64 {
        self.pid_sp
    }
    pub fn checkpoint_count(&self) -> usize {
        self.checkpoints.len()
    }

    pub fn set_pid_params(
        &mut self,
        kp: f64,
        ti: f64,
        td: f64,
    ) -> Result<(), crate::pid::PidError> {
        self.pid.set_parameters(kp, ti, td)
    }
    pub fn set_pid_auto(&mut self, auto: bool, setpoint_k: f64) {
        self.pid_sp = setpoint_k;
        self.pid.set_mode(if auto {
            ControlMode::Auto
        } else {
            ControlMode::Manual
        });
    }
    pub fn set_valve_manual(&mut self, opening_pct: f64) {
        self.pid.set_manual_output(opening_pct);
        self.last_cmd = opening_pct;
    }

    pub fn set_feed(&mut self, f: f64, ca0: f64, cb0: f64, t0: f64) {
        self.inputs.f = f;
        self.inputs.ca0 = ca0;
        self.inputs.cb0 = cb0;
        self.inputs.t0 = t0;
    }
    pub fn set_jacket_inlet_temp(&mut self, tj0: f64) {
        self.inputs.tj0 = tj0;
    }

    pub fn pid(&self) -> &PidController {
        &self.pid
    }

    pub fn inputs_mut(&mut self) -> &mut Inputs {
        &mut self.inputs
    }

    pub fn set_state(&mut self, new_state: S) {
        self.state = new_state;
        self.last_pv = (self.temp_of)(&self.state);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reset_to_scenario(
        &mut self,
        initial_state: S,
        inputs: Inputs,
        pid_auto: bool,
        setpoint_k: f64,
        kp: f64,
        ti: f64,
        td: f64,
    ) {
        self.ticks = 0;
        self.state = initial_state;
        self.inputs = inputs;
        self.pid_sp = setpoint_k;
        let _ = self.pid.set_parameters(kp, ti, td);
        self.pid.set_mode(if pid_auto {
            ControlMode::Auto
        } else {
            ControlMode::Manual
        });
        self.last_pv = (self.temp_of)(&self.state);
        self.last_cmd = self.pid.step(self.last_pv, self.pid_sp, self.dt);
        self.stiffness_warning = false;
        self.epoch += 1;
        self.checkpoints.clear();
        self.push_checkpoint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instrumentation::{Pcg32, Sensor, Valve};
    use crate::model::{CstrModel, ReactorParams};
    use crate::pid::PidConfig;
    use crate::types::{ReactorKind, State};

    fn make_sim(seed: u64) -> RoomSimulator<State, CstrModel> {
        let initial = State::new(1000.0, 1000.0, 310.0, 300.0);
        let u = ReactorParams::default_reference_inputs();
        RoomSimulator::new(
            ReactorKind::Cstr,
            CstrModel::with_reference_params(),
            initial,
            u,
            Valve::new(5.0, 0.0, 0.01, 50.0),
            Sensor::new(2.0, 5, 0.3, Pcg32::new(seed, 1), initial.t),
            PidConfig::new(2.0, 50.0, 0.0),
            310.0,
            |s| s.t,
            0.1,
            1e-4,
        )
    }

    #[test]
    fn time_advances_with_integer_ticks() {
        let mut sim = make_sim(1);
        for _ in 0..100 {
            sim.step();
        }
        assert_eq!(sim.ticks(), 100);
        assert_eq!(sim.sim_time_s(), 10.0);
        assert_eq!(sim.epoch(), 0);
    }

    #[test]
    fn checkpoints_are_saved_every_five_seconds() {
        let mut sim = make_sim(1);
        assert_eq!(sim.checkpoint_count(), 1); // t = 0
        for _ in 0..200 {
            sim.step(); // 20 s
        }
        assert_eq!(sim.checkpoint_count(), 5); // 0, 5, 10, 15, 20
    }

    #[test]
    fn rewind_is_bit_exact_deterministic() {
        let mut sim = make_sim(42);
        let mut original = Vec::new();
        for _ in 0..300 {
            sim.step();
            original.push((sim.t_measured().to_bits(), sim.t_real().to_bits()));
        }

        let (epoch, restored) = sim.rewind_to(10.0);
        assert_eq!(epoch, 1);
        assert_eq!(restored, 10.0);
        assert_eq!(sim.ticks(), 100);

        let mut replay = Vec::new();
        for _ in 0..200 {
            sim.step();
            replay.push((sim.t_measured().to_bits(), sim.t_real().to_bits()));
        }
        assert_eq!(replay, original[100..300]);
    }

    #[test]
    fn rewind_between_checkpoints_goes_to_previous_one() {
        let mut sim = make_sim(7);
        for _ in 0..200 {
            sim.step();
        }
        let (_, restored) = sim.rewind_to(12.3);
        assert_eq!(restored, 10.0);
        assert_eq!(sim.checkpoint_count(), 3); // 0, 5, 10
    }

    #[test]
    fn rewind_before_start_goes_to_zero_and_epoch_counts() {
        let mut sim = make_sim(7);
        for _ in 0..120 {
            sim.step();
        }
        assert_eq!(sim.rewind_to(-5.0), (1, 0.0));
        assert_eq!(sim.rewind_to(0.0), (2, 0.0));
    }
}
