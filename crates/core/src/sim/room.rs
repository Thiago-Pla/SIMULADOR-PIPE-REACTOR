use std::collections::VecDeque;

use crate::instrumentation::{Pcg32, Sensor, Valve};
use crate::pid::{ControlMode, PidConfig, PidController};
use crate::sim::rk4_adaptive;
use crate::traits::{Actuator as _, Dynamics, Sensor as _, StateVector};
use crate::types::{Inputs, ReactorKind, StepResult};

pub const CHECKPOINT_INTERVAL_S: f64 = 1.0;
pub const MAX_CHECKPOINTS: usize = 600;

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
    /// Rango de ticks re-simulados en la última invocación exitosa a `rewind_to`:
    /// `Some((from_ticks, to_ticks))` donde `from_ticks` es el tick del checkpoint base restaurado
    /// y `to_ticks` es el tick alcanzado tras el fast-forward exacto.
    last_rewind_range: Option<(u64, u64)>,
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
        let initial_cmd = valve.position_pct();
        let mut pid = PidController::new(pid_config.with_reverse_action(true));
        pid.set_output_bias(initial_cmd);

        let mut sim = Self {
            kind,
            model,
            state: initial_state,
            inputs,
            valve,
            sensor,
            pid,
            pid_sp,
            temp_of,
            dt,
            tol,
            ticks: 0,
            checkpoint_every: (CHECKPOINT_INTERVAL_S / dt).round().max(1.0) as u64,
            epoch: 0,
            last_pv: temp_of(&initial_state),
            last_cmd: initial_cmd,
            stiffness_warning: false,
            checkpoints: VecDeque::with_capacity(MAX_CHECKPOINTS),
            last_rewind_range: None,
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

    /// Rebobina la simulación al instante `target_time_s` realizando una restauración
    /// de checkpoint base y posterior fast-forward determinista hasta el tick exacto.
    ///
    /// # Comportamiento y casos borde:
    /// - **Target negativo o no finito (`NaN`/`Inf`)**: Se clampa a `target_ticks = 0` (tiempo $0{,}0\text{ s}$).
    /// - **Target mayor al tiempo actual**: Un rebobinado hacia el futuro es inválido; no se altera el estado,
    ///   no se incrementa la época y se retorna el tiempo actual `(self.epoch, self.sim_time_s())`.
    /// - **Target anterior al checkpoint más viejo**: Si la simulación superó `MAX_CHECKPOINTS` y descartó
    ///   checkpoints iniciales, se restaura el checkpoint más antiguo preservado en memoria.
    /// - **Fast-Forward exacto**: Tras restaurar el checkpoint previo más cercano con `ticks <= target_ticks`,
    ///   se avanza mediante `self.step()` hasta que `self.ticks == target_ticks` exactamente.
    /// - **Eliminación del futuro**: Se descartan los checkpoints posteriores al checkpoint base restaurado
    ///   para garantizar que la historia alternativa futura no quede viva.
    ///
    /// # Sincronización con el Módulo C (`crates/room/src/sala.rs`)
    /// Al completar el salto, almacena `(from_ticks, target_ticks)` en `last_rewind_range()`.
    /// `Sala` puede consultar este método para sincronizar estados discretos como `batch_phase`.
    pub fn rewind_to(&mut self, target_time_s: f64) -> (u64, f64) {
        let target_ticks = if target_time_s <= 0.0 || !target_time_s.is_finite() {
            0
        } else {
            (target_time_s / self.dt).round() as u64
        };

        if target_ticks > self.ticks {
            return (self.epoch, self.sim_time_s());
        }

        let idx = self
            .checkpoints
            .iter()
            .rposition(|c| c.ticks <= target_ticks)
            .unwrap_or(0);

        self.checkpoints.truncate(idx + 1);
        let cp = self.checkpoints[idx].clone();
        let from_ticks = cp.ticks;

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

        while self.ticks < target_ticks {
            self.step();
        }

        self.last_rewind_range = Some((from_ticks, self.ticks));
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
        let t_now = (self.temp_of)(&new_state);
        self.state = new_state;
        self.sensor.reset_to(t_now);
        self.last_pv = t_now;
    }

    /// Reemplaza el estado físico y sincroniza sensor, válvula y controlador PID
    /// para evitar saltos derivativos o retardos residuales tras aplicar un escenario.
    pub fn set_state_and_sync(&mut self, new_state: S, valve_pct: f64) {
        let t_now = (self.temp_of)(&new_state);
        self.state = new_state;
        self.sensor.reset_to(t_now);
        self.last_pv = t_now;
        let clamped_v = valve_pct.clamp(0.0, 100.0);
        self.valve.reset_pct(clamped_v);
        self.last_cmd = clamped_v;
        self.inputs.fj = self.valve.flow();
        self.pid.reset_at(t_now, self.pid_sp, clamped_v);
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
        self.pid.set_output_bias(self.valve.position_pct());
        self.last_cmd = self.pid.step(self.last_pv, self.pid_sp, self.dt);
        self.stiffness_warning = false;
        self.epoch += 1;
        self.last_rewind_range = None;
        self.checkpoints.clear();
        self.push_checkpoint();
    }

    /// Retorna el rango de ticks re-simulados en la última invocación exitosa a `rewind_to`:
    /// `Some((from_ticks, to_ticks))` donde `from_ticks` es el tick del checkpoint base restaurado
    /// y `to_ticks` es el tick alcanzado tras el fast-forward exacto.
    ///
    /// Este hook/dato es utilizado por el Módulo C (`crates/room/src/sala.rs`) para sincronizar
    /// la máquina de estados discreta de `batch_phase` en reactores Batch.
    #[must_use]
    pub fn last_rewind_range(&self) -> Option<(u64, u64)> {
        self.last_rewind_range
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
    fn checkpoints_are_saved_every_one_second() {
        let mut sim = make_sim(1);
        assert_eq!(sim.checkpoint_count(), 1); // t = 0
        for _ in 0..200 {
            sim.step(); // 20 s con dt = 0.1
        }
        // Con CHECKPOINT_INTERVAL_S = 1.0, se guardan snapshots en t = 0, 1, 2, ..., 20 s (21 en total)
        assert_eq!(sim.checkpoint_count(), 21);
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
        assert!((restored - 10.0).abs() < 1e-12);
        assert_eq!(sim.ticks(), 100);

        let mut replay = Vec::new();
        for _ in 0..200 {
            sim.step();
            replay.push((sim.t_measured().to_bits(), sim.t_real().to_bits()));
        }
        assert_eq!(replay, original[100..300]);
    }

    #[test]
    fn rewind_to_fractional_time_is_exact() {
        let mut sim = make_sim(7);
        for _ in 0..300 {
            sim.step(); // 30.0 s
        }

        // Rebobinar a 23.4 s fraccionario
        let (epoch1, restored1) = sim.rewind_to(23.4);
        assert_eq!(epoch1, 1);
        assert!((restored1 - 23.4).abs() < 1e-12);
        assert_eq!(sim.ticks(), 234);
        assert_eq!(sim.last_rewind_range(), Some((230, 234)));

        // Rebobinar a 11.7 s fraccionario
        let (epoch2, restored2) = sim.rewind_to(11.7);
        assert_eq!(epoch2, 2);
        assert!((restored2 - 11.7).abs() < 1e-12);
        assert_eq!(sim.ticks(), 117);
        assert_eq!(sim.last_rewind_range(), Some((110, 117)));
    }

    #[test]
    fn rewind_bit_exact_matches_clean_simulation() {
        let mut sim_clean = make_sim(12345);
        for _ in 0..234 {
            sim_clean.step(); // 23.4 s exactos
        }

        let mut sim_rewound = make_sim(12345);
        for _ in 0..500 {
            sim_rewound.step(); // 50.0 s
        }
        let (_, restored) = sim_rewound.rewind_to(23.4);
        assert!((restored - 23.4).abs() < 1e-12);
        assert_eq!(sim_rewound.ticks(), 234);

        // Verificamos determinismo bit a bit en todas las variables físicas e instrumentales
        assert_eq!(
            sim_clean.state().ca.to_bits(),
            sim_rewound.state().ca.to_bits(),
            "ca bit mismatch"
        );
        assert_eq!(
            sim_clean.state().cb.to_bits(),
            sim_rewound.state().cb.to_bits(),
            "cb bit mismatch"
        );
        assert_eq!(
            sim_clean.state().t.to_bits(),
            sim_rewound.state().t.to_bits(),
            "t bit mismatch"
        );
        assert_eq!(
            sim_clean.state().tj.to_bits(),
            sim_rewound.state().tj.to_bits(),
            "tj bit mismatch"
        );
        assert_eq!(
            sim_clean.t_real().to_bits(),
            sim_rewound.t_real().to_bits(),
            "t_real bit mismatch"
        );
        assert_eq!(
            sim_clean.t_measured().to_bits(),
            sim_rewound.t_measured().to_bits(),
            "t_measured bit mismatch"
        );
        assert_eq!(
            sim_clean.valve_cmd_pct().to_bits(),
            sim_rewound.valve_cmd_pct().to_bits(),
            "valve_cmd_pct bit mismatch"
        );
        assert_eq!(
            sim_clean.inputs().fj.to_bits(),
            sim_rewound.inputs().fj.to_bits(),
            "fj bit mismatch"
        );
    }

    #[test]
    fn consecutive_rewinds_and_forward_advance() {
        let mut sim = make_sim(88);
        for _ in 0..400 {
            sim.step(); // 40.0 s
        }

        // Varios rewinds consecutivos hacia atrás
        assert_eq!(sim.rewind_to(30.5).0, 1);
        assert_eq!(sim.ticks(), 305);

        assert_eq!(sim.rewind_to(20.2).0, 2);
        assert_eq!(sim.ticks(), 202);

        assert_eq!(sim.rewind_to(10.1).0, 3);
        assert_eq!(sim.ticks(), 101);

        // Continuar avanzando normalmente hacia adelante
        for _ in 0..50 {
            sim.step();
        }
        assert_eq!(sim.ticks(), 151);
        assert!((sim.sim_time_s() - 15.1).abs() < 1e-12);
        assert_eq!(sim.epoch(), 3);
    }

    #[test]
    fn rewind_future_target_leaves_state_and_epoch_intact() {
        let mut sim = make_sim(99);
        for _ in 0..100 {
            sim.step(); // 10.0 s
        }

        // Intento de viaje al futuro (t = 15.0 s > 10.0 s)
        let (epoch, restored) = sim.rewind_to(15.0);
        assert_eq!(epoch, 0, "No debe incrementar época");
        assert_eq!(restored, 10.0, "Debe mantenerse en el tiempo actual");
        assert_eq!(sim.ticks(), 100);
    }

    #[test]
    fn rewind_before_start_goes_to_zero_and_epoch_counts() {
        let mut sim = make_sim(7);
        for _ in 0..120 {
            sim.step();
        }
        assert_eq!(sim.rewind_to(-5.0), (1, 0.0));
        assert_eq!(sim.ticks(), 0);
        assert_eq!(sim.rewind_to(0.0), (2, 0.0));
        assert_eq!(sim.ticks(), 0);
    }

    #[test]
    fn rewind_older_than_purged_buffer_restores_oldest_available() {
        // Reducimos MAX_CHECKPOINTS simulado corriendo 650 segundos con dt = 0.1 (6500 pasos).
        // Para que el test sea rápido en CPU, usamos un simulador con dt = 1.0 (650 pasos)
        let initial = State::new(1000.0, 1000.0, 310.0, 300.0);
        let u = ReactorParams::default_reference_inputs();
        let mut sim = RoomSimulator::new(
            ReactorKind::Cstr,
            CstrModel::with_reference_params(),
            initial,
            u,
            Valve::new(5.0, 0.0, 0.01, 50.0),
            Sensor::new(2.0, 5, 0.3, Pcg32::new(1, 1), initial.t),
            PidConfig::new(2.0, 50.0, 0.0),
            310.0,
            |s| s.t,
            1.0, // dt = 1.0 s
            1e-4,
        );

        // 650 segundos: supera MAX_CHECKPOINTS (600)
        for _ in 0..650 {
            sim.step();
        }
        assert_eq!(sim.checkpoint_count(), MAX_CHECKPOINTS);

        // Pedimos t = 5.0 s, el cual ya fue purgado del buffer circular
        let (epoch, restored) = sim.rewind_to(5.0);
        assert_eq!(epoch, 1);
        // Debe haber restaurado el checkpoint más viejo disponible (alrededor de 51 s)
        assert!(restored > 5.0);
        assert!(restored <= 60.0);
    }

    #[test]
    fn pid_auto_opens_cooling_valve_when_temp_exceeds_setpoint() {
        // Caso 1: T_med > SP -> el PID de enfriamiento debe abrir más la válvula (> 50%)
        let hot_initial = State::new(1000.0, 1000.0, 325.0, 300.0);
        let mut sim_hot = RoomSimulator::new(
            ReactorKind::Cstr,
            CstrModel::with_reference_params(),
            hot_initial,
            ReactorParams::default_reference_inputs(),
            Valve::new(5.0, 0.0, 0.01, 50.0),
            Sensor::new(0.0, 0, 0.0, Pcg32::new(1, 1), hot_initial.t),
            PidConfig::new(2.0, 50.0, 0.0),
            310.0,
            |s| s.t,
            0.1,
            1e-4,
        );
        let baseline_cmd = sim_hot.valve_cmd_pct();
        assert_eq!(baseline_cmd, 50.0);
        sim_hot.step();
        assert!(
            sim_hot.t_measured() > sim_hot.pid_setpoint(),
            "Se esperaba T_med > SP"
        );
        assert!(
            sim_hot.valve_cmd_pct() > baseline_cmd,
            "Cuando T_med > SP, la válvula de enfriamiento debe abrirse más (got {}, baseline {})",
            sim_hot.valve_cmd_pct(),
            baseline_cmd
        );

        // Caso 2: T_med < SP -> el PID debe cerrar la válvula (< 50%)
        let cold_initial = State::new(1000.0, 1000.0, 300.0, 295.0);
        let mut sim_cold = RoomSimulator::new(
            ReactorKind::Cstr,
            CstrModel::with_reference_params(),
            cold_initial,
            ReactorParams::default_reference_inputs(),
            Valve::new(5.0, 0.0, 0.01, 50.0),
            Sensor::new(0.0, 0, 0.0, Pcg32::new(1, 1), cold_initial.t),
            PidConfig::new(2.0, 50.0, 0.0),
            310.0,
            |s| s.t,
            0.1,
            1e-4,
        );
        sim_cold.step();
        assert!(
            sim_cold.t_measured() < sim_cold.pid_setpoint(),
            "Se esperaba T_med < SP"
        );
        assert!(
            sim_cold.valve_cmd_pct() < 50.0,
            "Cuando T_med < SP, la válvula de enfriamiento debe cerrarse (got {})",
            sim_cold.valve_cmd_pct()
        );
    }
}
