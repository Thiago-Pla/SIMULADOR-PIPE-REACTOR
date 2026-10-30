use common::csv::to_csv;
use common::protocol::dto::{
    ActiveUserDto, BatchOpDto, BatchOpRequest, BatchPhaseDto, CommandPayload, CreateRoomRequest,
    JoinRoomRequest, JoinRoomResponse, PerturbationKind, ReactorType, RoomSnapshot, SimSpeed,
    TelemetryResponse, TelemetrySample,
};
use simulator_core::instrumentation::{Pcg32, Sensor, Valve};
use simulator_core::model::{BatchModel, CstrModel, PfrModel, ReactorParams};
use simulator_core::pid::{ControlMode, PidConfig};
use simulator_core::sim::RoomSimulator;
use simulator_core::telemetry::{TelemetryData, TelemetryLog};
use simulator_core::types::{BatchOp, BatchPhase, Inputs, PFR_CELLS, PfrState, ReactorKind, State};

pub const DEFAULT_TELEMETRY_CAPACITY: usize = 10_000;

pub enum RoomReactor {
    Cstr {
        simulator: RoomSimulator<State, CstrModel>,
    },
    Batch {
        simulator: RoomSimulator<State, BatchModel>,
        batch_phase: BatchPhase,
    },
    Pfr {
        simulator: Box<RoomSimulator<PfrState, PfrModel>>,
    },
}

impl RoomReactor {
    #[must_use]
    pub fn new(reactor_type: ReactorType, random_seed: u64) -> Self {
        let initial_state = State::new(1000.0, 1000.0, 310.0, 300.0);
        let cooling_valve = Valve::new(5.0, 0.0, 0.01, 50.0);
        let temperature_sensor =
            Sensor::new(2.0, 5, 0.3, Pcg32::new(random_seed, 1), initial_state.t);
        let pid_config = PidConfig::new(2.0, 50.0, 0.0);
        let initial_setpoint_k = 310.0;
        let time_step_dt = 0.1;
        let error_tolerance = 1e-4;

        match reactor_type {
            ReactorType::Cstr => {
                let reference_inputs = ReactorParams::default_reference_inputs();
                let simulator = RoomSimulator::new(
                    ReactorKind::Cstr,
                    CstrModel::with_reference_params(),
                    initial_state,
                    reference_inputs,
                    cooling_valve,
                    temperature_sensor,
                    pid_config,
                    initial_setpoint_k,
                    |state: &State| state.t,
                    time_step_dt,
                    error_tolerance,
                );
                RoomReactor::Cstr { simulator }
            }
            ReactorType::Batch => {
                let mut batch_inputs = ReactorParams::default_reference_inputs();
                batch_inputs.f = 0.0;

                let simulator = RoomSimulator::new(
                    ReactorKind::Batch,
                    BatchModel::with_reference_params(),
                    initial_state,
                    batch_inputs,
                    cooling_valve,
                    temperature_sensor,
                    pid_config,
                    initial_setpoint_k,
                    |state: &State| state.t,
                    time_step_dt,
                    error_tolerance,
                );
                RoomReactor::Batch {
                    simulator,
                    batch_phase: BatchPhase::Idle,
                }
            }
            ReactorType::Pfr => {
                let pfr_initial_state = PfrState::uniform(initial_state);
                let reference_inputs = ReactorParams::default_reference_inputs();
                let simulator = RoomSimulator::new(
                    ReactorKind::Pfr,
                    PfrModel::with_reference_params(),
                    pfr_initial_state,
                    reference_inputs,
                    cooling_valve,
                    temperature_sensor,
                    pid_config,
                    initial_setpoint_k,
                    |pfr_state: &PfrState| pfr_state.cells[PFR_CELLS - 1].t,
                    time_step_dt,
                    error_tolerance,
                );
                RoomReactor::Pfr {
                    simulator: Box::new(simulator),
                }
            }
        }
    }

    pub fn step(&mut self) {
        match self {
            RoomReactor::Cstr { simulator } => {
                simulator.step();
            }
            RoomReactor::Batch {
                simulator,
                batch_phase,
            } => {
                // En Batch la reacción química avanza durante la fase Reacting;
                // en las demás fases mantenemos el estado cargado/inactivo mientras corre el reloj.
                let saved_state = *simulator.state();
                simulator.step();
                if *batch_phase != BatchPhase::Reacting {
                    simulator.set_state(saved_state);
                }
            }
            RoomReactor::Pfr { simulator } => {
                simulator.step();
            }
        }
    }

    pub fn rewind_to(&mut self, target_time_s: f64) -> (u64, f64) {
        match self {
            RoomReactor::Cstr { simulator } => simulator.rewind_to(target_time_s),
            RoomReactor::Batch { simulator, .. } => simulator.rewind_to(target_time_s),
            RoomReactor::Pfr { simulator } => simulator.rewind_to(target_time_s),
        }
    }

    pub fn set_pid_params(&mut self, kp: f64, ti: f64, td: f64) -> Result<(), String> {
        let res = match self {
            RoomReactor::Cstr { simulator } => simulator.set_pid_params(kp, ti, td),
            RoomReactor::Batch { simulator, .. } => simulator.set_pid_params(kp, ti, td),
            RoomReactor::Pfr { simulator } => simulator.set_pid_params(kp, ti, td),
        };
        res.map_err(|e| format!("Parámetros PID inválidos: {e:?}"))
    }

    pub fn set_pid_auto(&mut self, auto: bool, setpoint_k: f64) {
        match self {
            RoomReactor::Cstr { simulator } => simulator.set_pid_auto(auto, setpoint_k),
            RoomReactor::Batch { simulator, .. } => simulator.set_pid_auto(auto, setpoint_k),
            RoomReactor::Pfr { simulator } => simulator.set_pid_auto(auto, setpoint_k),
        }
    }

    pub fn set_valve_manual(&mut self, opening_pct: f64) {
        match self {
            RoomReactor::Cstr { simulator } => simulator.set_valve_manual(opening_pct),
            RoomReactor::Batch { simulator, .. } => simulator.set_valve_manual(opening_pct),
            RoomReactor::Pfr { simulator } => simulator.set_valve_manual(opening_pct),
        }
    }

    pub fn set_feed(&mut self, f: f64, ca0: f64, cb0: f64, t0: f64) {
        match self {
            RoomReactor::Cstr { simulator } => simulator.set_feed(f, ca0, cb0, t0),
            RoomReactor::Batch { simulator, .. } => simulator.set_feed(0.0, ca0, cb0, t0),
            RoomReactor::Pfr { simulator } => simulator.set_feed(f, ca0, cb0, t0),
        }
    }

    pub fn set_jacket_inlet_temp(&mut self, tj0: f64) {
        match self {
            RoomReactor::Cstr { simulator } => simulator.set_jacket_inlet_temp(tj0),
            RoomReactor::Batch { simulator, .. } => simulator.set_jacket_inlet_temp(tj0),
            RoomReactor::Pfr { simulator } => simulator.set_jacket_inlet_temp(tj0),
        }
    }

    pub fn apply_batch_op(&mut self, op: BatchOp) -> Result<BatchPhase, String> {
        match self {
            RoomReactor::Batch {
                simulator,
                batch_phase,
            } => {
                let next_phase = batch_phase.apply_op(op).map_err(|e| e.to_string())?;
                *batch_phase = next_phase;
                let u = *simulator.inputs();
                match next_phase {
                    BatchPhase::Charging => {
                        simulator.set_state(State::new(u.ca0, u.cb0, u.t0, u.tj0));
                    }
                    BatchPhase::Draining => {
                        let current_t = simulator.state().t;
                        let current_tj = simulator.state().tj;
                        simulator.set_state(State::new(0.0, 0.0, current_t, current_tj));
                    }
                    BatchPhase::Idle | BatchPhase::Reacting => {}
                }
                Ok(next_phase)
            }
            _ => Err("Operación de lote solo disponible en reactor Batch".to_string()),
        }
    }

    #[must_use]
    pub fn simulation_time_seconds(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.sim_time_s(),
            RoomReactor::Batch { simulator, .. } => simulator.sim_time_s(),
            RoomReactor::Pfr { simulator } => simulator.sim_time_s(),
        }
    }

    #[must_use]
    pub fn real_temperature_k(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.t_real(),
            RoomReactor::Batch { simulator, .. } => simulator.t_real(),
            RoomReactor::Pfr { simulator } => simulator.t_real(),
        }
    }

    #[must_use]
    pub fn measured_temperature_k(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.t_measured(),
            RoomReactor::Batch { simulator, .. } => simulator.t_measured(),
            RoomReactor::Pfr { simulator } => simulator.t_measured(),
        }
    }

    #[must_use]
    pub fn ca_concentration(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.state().ca,
            RoomReactor::Batch { simulator, .. } => simulator.state().ca,
            RoomReactor::Pfr { simulator } => simulator.state().cells[PFR_CELLS - 1].ca,
        }
    }

    #[must_use]
    pub fn cb_concentration(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.state().cb,
            RoomReactor::Batch { simulator, .. } => simulator.state().cb,
            RoomReactor::Pfr { simulator } => simulator.state().cells[PFR_CELLS - 1].cb,
        }
    }

    #[must_use]
    pub fn jacket_temperature_k(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.state().tj,
            RoomReactor::Batch { simulator, .. } => simulator.state().tj,
            RoomReactor::Pfr { simulator } => simulator.state().cells[PFR_CELLS - 1].tj,
        }
    }

    #[must_use]
    pub fn valve_opening_percent(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.valve_cmd_pct(),
            RoomReactor::Batch { simulator, .. } => simulator.valve_cmd_pct(),
            RoomReactor::Pfr { simulator } => simulator.valve_cmd_pct(),
        }
    }

    #[must_use]
    pub fn pid_setpoint_k(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.pid_setpoint(),
            RoomReactor::Batch { simulator, .. } => simulator.pid_setpoint(),
            RoomReactor::Pfr { simulator } => simulator.pid_setpoint(),
        }
    }

    #[must_use]
    pub fn has_numerical_stiffness_warning(&self) -> bool {
        match self {
            RoomReactor::Cstr { simulator } => simulator.stiffness_warning(),
            RoomReactor::Batch { simulator, .. } => simulator.stiffness_warning(),
            RoomReactor::Pfr { simulator } => simulator.stiffness_warning(),
        }
    }

    #[must_use]
    pub fn current_batch_phase(&self) -> Option<BatchPhase> {
        match self {
            RoomReactor::Batch { batch_phase, .. } => Some(*batch_phase),
            _ => None,
        }
    }

    #[must_use]
    pub fn inputs(&self) -> &Inputs {
        match self {
            RoomReactor::Cstr { simulator } => simulator.inputs(),
            RoomReactor::Batch { simulator, .. } => simulator.inputs(),
            RoomReactor::Pfr { simulator } => simulator.inputs(),
        }
    }

    #[must_use]
    pub fn pid_params(&self) -> (f64, f64, f64) {
        let pid = match self {
            RoomReactor::Cstr { simulator } => simulator.pid(),
            RoomReactor::Batch { simulator, .. } => simulator.pid(),
            RoomReactor::Pfr { simulator } => simulator.pid(),
        };
        let cfg = pid.config();
        (cfg.kp, cfg.ti, cfg.td)
    }

    #[must_use]
    pub fn is_pid_auto(&self) -> bool {
        let pid = match self {
            RoomReactor::Cstr { simulator } => simulator.pid(),
            RoomReactor::Batch { simulator, .. } => simulator.pid(),
            RoomReactor::Pfr { simulator } => simulator.pid(),
        };
        pid.mode() == ControlMode::Auto
    }

    #[must_use]
    pub fn axial_profiles(&self) -> (Option<Vec<f64>>, Option<Vec<f64>>) {
        match self {
            RoomReactor::Pfr { simulator } => {
                let cells = &simulator.state().cells;
                let ca = cells.iter().map(|c| c.ca).collect();
                let t = cells.iter().map(|c| c.t).collect();
                (Some(ca), Some(t))
            }
            _ => (None, None),
        }
    }
}

fn to_batch_phase_dto(phase: BatchPhase) -> BatchPhaseDto {
    match phase {
        BatchPhase::Idle => BatchPhaseDto::Idle,
        BatchPhase::Charging => BatchPhaseDto::Charging,
        BatchPhase::Reacting => BatchPhaseDto::Reacting,
        BatchPhase::Draining => BatchPhaseDto::Draining,
    }
}

fn from_batch_op_dto(op: BatchOpDto) -> BatchOp {
    match op {
        BatchOpDto::Charge => BatchOp::Charge,
        BatchOpDto::StartReaction => BatchOp::StartReaction,
        BatchOpDto::Drain => BatchOp::Drain,
    }
}

fn core_sample_to_dto(
    s: &simulator_core::telemetry::TelemetrySample,
    axial_ca: Option<Vec<f64>>,
    axial_t: Option<Vec<f64>>,
) -> TelemetrySample {
    TelemetrySample {
        seq_id: s.seq_id,
        epoch: s.epoch,
        sim_time_s: s.t_sim,
        ca: s.ca,
        cb: s.cb,
        t_real: s.temp_real,
        t_measured: s.temp_medida,
        tj: s.tj,
        valve_cmd_pct: s.salida_pid,
        pid_sp: s.consigna,
        stiffness_warning: s.rigidez,
        batch_phase: s.fase_lote.map(to_batch_phase_dto),
        axial_ca,
        axial_t,
    }
}

pub struct Sala {
    pub room_id: String,
    pub reactor_type: ReactorType,
    pub reactor: RoomReactor,
    pub log: TelemetryLog,
    pub speed: SimSpeed,
    pub users: Vec<ActiveUserDto>,
    pub rewound_to_sim_time_s: Option<f64>,
}

impl Sala {
    /// Inicializa una nueva sala de simulación con el reactor solicitado.
    #[must_use]
    pub fn new(room_id: String, req: CreateRoomRequest) -> Self {
        let reactor = RoomReactor::new(req.reactor_type, req.seed);

        Self {
            room_id,
            reactor_type: req.reactor_type,
            reactor,
            log: TelemetryLog::new(DEFAULT_TELEMETRY_CAPACITY),
            speed: SimSpeed::X1,
            users: Vec::new(),
            rewound_to_sim_time_s: None,
        }
    }

    /// Genera una foto completa (`RoomSnapshot`) del estado actual de la sala.
    #[must_use]
    pub fn snapshot(&self) -> RoomSnapshot {
        let (kp, ti, td) = self.reactor.pid_params();
        let inputs = self.reactor.inputs();
        let (axial_ca, axial_t) = self.reactor.axial_profiles();

        let latest_sample = if let Some(sample) = self.log.latest() {
            core_sample_to_dto(sample, axial_ca, axial_t)
        } else {
            TelemetrySample {
                seq_id: 0,
                epoch: self.log.current_epoch(),
                sim_time_s: self.reactor.simulation_time_seconds(),
                ca: self.reactor.ca_concentration(),
                cb: self.reactor.cb_concentration(),
                t_real: self.reactor.real_temperature_k(),
                t_measured: self.reactor.measured_temperature_k(),
                tj: self.reactor.jacket_temperature_k(),
                valve_cmd_pct: self.reactor.valve_opening_percent(),
                pid_sp: self.reactor.pid_setpoint_k(),
                stiffness_warning: self.reactor.has_numerical_stiffness_warning(),
                batch_phase: self.reactor.current_batch_phase().map(to_batch_phase_dto),
                axial_ca,
                axial_t,
            }
        };

        RoomSnapshot {
            room_id: self.room_id.clone(),
            reactor_type: self.reactor_type,
            batch_phase: self.reactor.current_batch_phase().map(to_batch_phase_dto),
            epoch: self.log.current_epoch(),
            latest_seq_id: latest_sample.seq_id,
            sim_time_s: self.reactor.simulation_time_seconds(),
            speed: self.speed,
            pid_auto: self.reactor.is_pid_auto(),
            pid_sp_k: self.reactor.pid_setpoint_k(),
            kp,
            ti,
            td,
            f: inputs.f,
            ca0: inputs.ca0,
            cb0: inputs.cb0,
            t0: inputs.t0,
            tj0: inputs.tj0,
            latest_sample,
            active_users: self.users.clone(),
        }
    }

    /// Registra un usuario en la sala y devuelve la foto inicial del estado.
    pub fn join(&mut self, req: JoinRoomRequest) -> JoinRoomResponse {
        if let Some(user) = self.users.iter_mut().find(|u| u.user_name == req.user_name) {
            user.role = req.role;
        } else {
            self.users.push(ActiveUserDto {
                user_name: req.user_name,
                role: req.role,
                last_control: None,
            });
        }

        JoinRoomResponse {
            snapshot: self.snapshot(),
        }
    }

    fn record_user_action(&mut self, user_name: Option<&str>, action: &str) {
        if let Some(name) = user_name {
            if let Some(u) = self.users.iter_mut().find(|u| u.user_name == name) {
                u.last_control = Some(action.to_string());
            }
        }
    }

    /// Valida y aplica un comando de control o simulación a la sala.
    pub fn apply_command(
        &mut self,
        user_name: Option<&str>,
        cmd: CommandPayload,
    ) -> Result<(), String> {
        match cmd {
            CommandPayload::SetValveManual { opening_pct, .. } => {
                if !opening_pct.is_finite() || !(0.0..=100.0).contains(&opening_pct) {
                    return Err("La apertura manual debe estar entre 0% y 100%".to_string());
                }
                self.reactor.set_valve_manual(opening_pct);
                self.record_user_action(user_name, "set_valve_manual");
                Ok(())
            }
            CommandPayload::SetPidMode {
                auto, setpoint_k, ..
            } => {
                if !setpoint_k.is_finite() || !(250.0..=500.0).contains(&setpoint_k) {
                    return Err("La consigna debe estar entre 250 K y 500 K".to_string());
                }
                self.reactor.set_pid_auto(auto, setpoint_k);
                self.record_user_action(user_name, "set_pid_mode");
                Ok(())
            }
            CommandPayload::SetPidParams { kp, ti, td, .. } => {
                if !kp.is_finite() || !ti.is_finite() || !td.is_finite() {
                    return Err("Los parámetros PID deben ser números finitos".to_string());
                }
                if kp <= 0.0 || ti <= 0.0 || td < 0.0 {
                    return Err("Se requiere kp > 0, ti > 0 y td >= 0".to_string());
                }
                self.reactor.set_pid_params(kp, ti, td)?;
                self.record_user_action(user_name, "set_pid_params");
                Ok(())
            }
            CommandPayload::SetFeed {
                f, ca0, cb0, t0, ..
            } => {
                if !f.is_finite()
                    || !ca0.is_finite()
                    || !cb0.is_finite()
                    || !t0.is_finite()
                    || f < 0.0
                    || ca0 < 0.0
                    || cb0 < 0.0
                    || !(250.0..=500.0).contains(&t0)
                {
                    return Err("Parámetros de alimentación fuera de rango físico".to_string());
                }
                self.reactor.set_feed(f, ca0, cb0, t0);
                self.record_user_action(user_name, "set_feed");
                Ok(())
            }
            CommandPayload::InjectPerturbation { kind, .. } => {
                let u = *self.reactor.inputs();
                match kind {
                    PerturbationKind::FeedTempStep { delta_t0_k } => {
                        let next_t0 = (u.t0 + delta_t0_k).clamp(250.0, 500.0);
                        self.reactor.set_feed(u.f, u.ca0, u.cb0, next_t0);
                    }
                    PerturbationKind::FeedFlowStep { delta_f } => {
                        let next_f = (u.f + delta_f).max(0.0);
                        self.reactor.set_feed(next_f, u.ca0, u.cb0, u.t0);
                    }
                    PerturbationKind::FeedConcStep {
                        delta_ca0,
                        delta_cb0,
                    } => {
                        let next_ca0 = (u.ca0 + delta_ca0).max(0.0);
                        let next_cb0 = (u.cb0 + delta_cb0).max(0.0);
                        self.reactor.set_feed(u.f, next_ca0, next_cb0, u.t0);
                    }
                    PerturbationKind::JacketTempStep { delta_tj0_k } => {
                        let next_tj0 = (u.tj0 + delta_tj0_k).clamp(250.0, 500.0);
                        self.reactor.set_jacket_inlet_temp(next_tj0);
                    }
                }
                self.record_user_action(user_name, "inject_perturbation");
                Ok(())
            }
            CommandPayload::SetSimSpeed { speed } => {
                self.speed = speed;
                self.record_user_action(user_name, "set_sim_speed");
                Ok(())
            }
            CommandPayload::Rewind { target_sim_time_s } => {
                if !target_sim_time_s.is_finite() || target_sim_time_s < 0.0 {
                    return Err("El tiempo objetivo de rebobinado debe ser >= 0".to_string());
                }
                let (_sim_epoch, restored_s) = self.reactor.rewind_to(target_sim_time_s);
                self.log.rewind_to(restored_s);
                self.rewound_to_sim_time_s = Some(restored_s);
                self.record_user_action(user_name, "rewind");
                Ok(())
            }
        }
    }

    /// Aplica una operación de lote al reactor Batch (Charge, StartReaction, Drain)
    pub fn apply_batch_op(
        &mut self,
        user_name: Option<&str>,
        req: BatchOpRequest,
    ) -> Result<BatchPhaseDto, String> {
        let phase = self.reactor.apply_batch_op(from_batch_op_dto(req.op))?;
        self.record_user_action(user_name, "batch_op");
        Ok(to_batch_phase_dto(phase))
    }

    /// Avanza 1 tick base de reloj (ejecutando 0, 1, 5, 10 o 50 pasos de 0,1 s según self.speed)
    pub fn tick(&mut self) -> Vec<TelemetrySample> {
        let steps: usize = match self.speed {
            SimSpeed::Paused => 0,
            SimSpeed::X1 => 1,
            SimSpeed::X5 => 5,
            SimSpeed::X10 => 10,
            SimSpeed::X50 => 50,
        };

        let mut generated = Vec::with_capacity(steps);
        for _ in 0..steps {
            self.reactor.step();
            let sample = self.log.push(TelemetryData {
                t_sim: self.reactor.simulation_time_seconds(),
                temp_real: self.reactor.real_temperature_k(),
                temp_medida: self.reactor.measured_temperature_k(),
                ca: self.reactor.ca_concentration(),
                cb: self.reactor.cb_concentration(),
                tj: self.reactor.jacket_temperature_k(),
                salida_pid: self.reactor.valve_opening_percent(),
                consigna: self.reactor.pid_setpoint_k(),
                rigidez: self.reactor.has_numerical_stiffness_warning(),
                fase_lote: self.reactor.current_batch_phase(),
            });
            let (axial_ca, axial_t) = self.reactor.axial_profiles();
            generated.push(core_sample_to_dto(&sample, axial_ca, axial_t));
        }
        generated
    }

    /// Devuelve el delta de telemetría desde since_seq o adjunta un snapshot si hubo desfase/cambio de época.
    #[must_use]
    pub fn telemetry_since(&self, since_seq: u64, client_epoch: u64) -> TelemetryResponse {
        let (axial_ca, axial_t) = self.reactor.axial_profiles();
        match self.log.get_since(since_seq, client_epoch) {
            Ok(core_samples) => {
                let len = core_samples.len();
                let samples = core_samples
                    .into_iter()
                    .enumerate()
                    .map(|(idx, s)| {
                        if idx + 1 == len {
                            core_sample_to_dto(&s, axial_ca.clone(), axial_t.clone())
                        } else {
                            core_sample_to_dto(&s, None, None)
                        }
                    })
                    .collect();

                TelemetryResponse {
                    epoch: self.log.current_epoch(),
                    speed: self.speed,
                    rewound_to_sim_time_s: self.rewound_to_sim_time_s,
                    samples,
                    snapshot: None,
                    active_users: self.users.clone(),
                }
            }
            Err(_) => TelemetryResponse {
                epoch: self.log.current_epoch(),
                speed: self.speed,
                rewound_to_sim_time_s: self.rewound_to_sim_time_s,
                samples: Vec::new(),
                snapshot: Some(self.snapshot()),
                active_users: self.users.clone(),
            },
        }
    }

    #[must_use]
    pub fn export_csv(&self) -> String {
        let dto_samples: Vec<TelemetrySample> = self
            .log
            .all_samples()
            .iter()
            .map(|s| core_sample_to_dto(s, None, None))
            .collect();
        to_csv(&dto_samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::protocol::dto::Role;

    #[test]
    fn test_room_creation_for_all_reactors() {
        let cstr = Sala::new(
            "sala-cstr".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Cstr,
                seed: 42,
            },
        );
        assert_eq!(cstr.reactor_type, ReactorType::Cstr);
        assert_eq!(cstr.reactor.current_batch_phase(), None);

        let batch = Sala::new(
            "sala-batch".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Batch,
                seed: 42,
            },
        );
        assert_eq!(batch.reactor.current_batch_phase(), Some(BatchPhase::Idle));

        let pfr = Sala::new(
            "sala-pfr".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Pfr,
                seed: 42,
            },
        );
        let (ax_ca, ax_t) = pfr.reactor.axial_profiles();
        assert_eq!(ax_ca.map(|v| v.len()), Some(PFR_CELLS));
        assert_eq!(ax_t.map(|v| v.len()), Some(PFR_CELLS));
    }

    #[test]
    fn test_invalid_command_is_rejected_without_mutating_state() {
        let mut sala = Sala::new(
            "sala-1".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Cstr,
                seed: 1,
            },
        );
        let res = sala.apply_command(
            None,
            CommandPayload::SetPidParams {
                kp: -5.0,
                ti: 10.0,
                td: 0.0,
                client_seq: 1,
            },
        );
        assert!(res.is_err());
        assert_eq!(sala.reactor.pid_params().0, 2.0);
    }

    #[test]
    fn test_tick_speed_and_rewind_increments_epoch() {
        let mut sala = Sala::new(
            "sala-rewind".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Cstr,
                seed: 99,
            },
        );
        sala.apply_command(
            None,
            CommandPayload::SetSimSpeed {
                speed: SimSpeed::X50,
            },
        )
        .expect("velocidad válida");

        // 2 ticks a X50 = 100 pasos = 10.0 s
        sala.tick();
        sala.tick();
        assert_eq!(sala.log.len(), 100);
        assert!((sala.reactor.simulation_time_seconds() - 10.0).abs() < 1e-9);

        let epoch_before = sala.log.current_epoch();
        sala.apply_command(
            None,
            CommandPayload::Rewind {
                target_sim_time_s: 5.0,
            },
        )
        .expect("rebobinado válido");

        assert_eq!(sala.log.current_epoch(), epoch_before + 1);
        assert_eq!(sala.rewound_to_sim_time_s, Some(5.0));
        assert_eq!(sala.log.len(), 50);

        let csv = sala.export_csv();
        assert_eq!(csv.lines().count(), 51); // 1 header + 50 filas
    }

    #[test]
    fn test_user_join_and_batch_transitions() {
        let mut sala = Sala::new(
            "sala-batch".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Batch,
                seed: 7,
            },
        );
        let join = sala.join(JoinRoomRequest {
            user_name: "Thiago".to_string(),
            role: Role::Student,
        });
        assert_eq!(join.snapshot.active_users.len(), 1);

        let p1 = sala
            .apply_batch_op(
                Some("Thiago"),
                BatchOpRequest {
                    op: BatchOpDto::Charge,
                    client_seq: 1,
                },
            )
            .expect("Charge desde Idle debe funcionar");
        assert_eq!(p1, BatchPhaseDto::Charging);

        let p2 = sala
            .apply_batch_op(
                Some("Thiago"),
                BatchOpRequest {
                    op: BatchOpDto::StartReaction,
                    client_seq: 2,
                },
            )
            .expect("StartReaction desde Charging debe funcionar");
        assert_eq!(p2, BatchPhaseDto::Reacting);
    }
}
