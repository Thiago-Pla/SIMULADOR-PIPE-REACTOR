use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};

use common::csv::to_csv;
use common::protocol::dto::{
    AccessMode, ActiveUserDto, BatchOpDto, BatchOpRequest, BatchPhaseDto, CommandPayload,
    CreateRoomRequest, GuestAccessPolicy, JoinRoomRequest, JoinRoomResponse, PerturbationKind,
    ReactorType, Role, RoomControlState, RoomEvent, RoomSnapshot, ScenarioKind, SimSpeed,
    TelemetryResponse, TelemetrySample,
};
use fnv::FnvHasher;
use simulator_core::instrumentation::{Pcg32, Sensor, Valve};
use simulator_core::model::{BatchModel, CstrModel, PfrModel, ReactorParams};
use simulator_core::pid::{ControlMode, PidConfig};
use simulator_core::sim::RoomSimulator;
use simulator_core::telemetry::{TelemetryData, TelemetryLog};
use simulator_core::types::{BatchOp, BatchPhase, Inputs, PFR_CELLS, PfrState, State};

pub const DEFAULT_TELEMETRY_CAPACITY: usize = 100_000;
pub const MAX_ROOM_EVENTS: usize = 50;

pub enum RoomReactor {
    Cstr {
        simulator: RoomSimulator<State, CstrModel>,
    },
    Batch {
        simulator: RoomSimulator<State, BatchModel>,
        batch_phase: BatchPhase,
        phase_history: Vec<(u64, BatchPhase)>,
    },
    Pfr {
        simulator: Box<RoomSimulator<PfrState, PfrModel>>,
    },
}

impl RoomReactor {
    pub fn new(reactor_type: ReactorType, random_seed: u64) -> Self {
        match reactor_type {
            ReactorType::Cstr => {
                let cstr_params = ReactorParams::reference();
                let initial_state = State::new(1800.0, 1800.0, 310.0, 298.0);
                let reference_inputs = ReactorParams::default_reference_inputs();
                let cooling_valve = Valve::new(5.0, 0.0, 0.01, 50.0);
                let temperature_sensor =
                    Sensor::new(2.0, 5, 0.3, Pcg32::new(random_seed, 1), initial_state.t);
                let pid_config = PidConfig::new(2.0, 50.0, 0.0);
                let initial_setpoint_k = 310.0;
                let time_step_dt = 0.1;
                let error_tolerance = 1e-4;

                let simulator = RoomSimulator::new(
                    CstrModel::new(cstr_params),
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
                let initial_state = State::new(2000.0, 2000.0, 310.0, 300.0);
                let mut batch_inputs = ReactorParams::default_reference_inputs();
                batch_inputs.f = 0.0;

                let cooling_valve = Valve::new(5.0, 0.0, 0.025, 50.0);
                let temperature_sensor =
                    Sensor::new(2.0, 5, 0.3, Pcg32::new(random_seed, 1), initial_state.t);
                let pid_config = PidConfig::new(2.0, 50.0, 0.0);
                let initial_setpoint_k = 310.0;
                let time_step_dt = 0.1;
                let error_tolerance = 1e-4;

                let simulator = RoomSimulator::new(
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
                    phase_history: vec![(0, BatchPhase::Idle)],
                }
            }
            ReactorType::Pfr => {
                let initial_cell_state = State::new(1800.0, 1800.0, 310.0, 298.0);
                let pfr_initial_state = PfrState::uniform(initial_cell_state);
                let reference_inputs = ReactorParams::default_reference_inputs();
                let cooling_valve = Valve::new(5.0, 0.0, 0.025, 50.0);
                let temperature_sensor = Sensor::new(
                    2.0,
                    5,
                    0.3,
                    Pcg32::new(random_seed, 1),
                    initial_cell_state.t,
                );
                let pid_config = PidConfig::new(2.0, 50.0, 0.0);
                let initial_setpoint_k = 310.0;
                let time_step_dt = 0.1;
                let error_tolerance = 1e-4;

                let simulator = RoomSimulator::new(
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

    pub fn simulation_time_seconds(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.sim_time_s(),
            RoomReactor::Batch { simulator, .. } => simulator.sim_time_s(),
            RoomReactor::Pfr { simulator } => simulator.sim_time_s(),
        }
    }

    pub fn epoch(&self) -> u64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.epoch(),
            RoomReactor::Batch { simulator, .. } => simulator.epoch(),
            RoomReactor::Pfr { simulator } => simulator.epoch(),
        }
    }

    pub fn real_temperature_k(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.t_real(),
            RoomReactor::Batch { simulator, .. } => simulator.t_real(),
            RoomReactor::Pfr { simulator } => simulator.t_real(),
        }
    }

    pub fn measured_temperature_k(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.t_measured(),
            RoomReactor::Batch { simulator, .. } => simulator.t_measured(),
            RoomReactor::Pfr { simulator } => simulator.t_measured(),
        }
    }

    pub fn ca_concentration(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.state().ca,
            RoomReactor::Batch { simulator, .. } => simulator.state().ca,
            RoomReactor::Pfr { simulator } => simulator.state().cells[PFR_CELLS - 1].ca,
        }
    }

    pub fn cb_concentration(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.state().cb,
            RoomReactor::Batch { simulator, .. } => simulator.state().cb,
            RoomReactor::Pfr { simulator } => simulator.state().cells[PFR_CELLS - 1].cb,
        }
    }

    pub fn jacket_temperature_k(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.state().tj,
            RoomReactor::Batch { simulator, .. } => simulator.state().tj,
            RoomReactor::Pfr { simulator } => simulator.state().cells[PFR_CELLS - 1].tj,
        }
    }

    pub fn valve_opening_percent(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.valve_cmd_pct(),
            RoomReactor::Batch { simulator, .. } => simulator.valve_cmd_pct(),
            RoomReactor::Pfr { simulator } => simulator.valve_cmd_pct(),
        }
    }

    pub fn pid_setpoint_k(&self) -> f64 {
        match self {
            RoomReactor::Cstr { simulator } => simulator.pid_setpoint(),
            RoomReactor::Batch { simulator, .. } => simulator.pid_setpoint(),
            RoomReactor::Pfr { simulator } => simulator.pid_setpoint(),
        }
    }

    pub fn has_numerical_stiffness_warning(&self) -> bool {
        match self {
            RoomReactor::Cstr { simulator } => simulator.stiffness_warning(),
            RoomReactor::Batch { simulator, .. } => simulator.stiffness_warning(),
            RoomReactor::Pfr { simulator } => simulator.stiffness_warning(),
        }
    }

    pub fn current_batch_phase(&self) -> Option<BatchPhase> {
        match self {
            RoomReactor::Batch { batch_phase, .. } => Some(*batch_phase),
            _ => None,
        }
    }

    pub fn inputs(&self) -> &Inputs {
        match self {
            RoomReactor::Cstr { simulator } => simulator.inputs(),
            RoomReactor::Batch { simulator, .. } => simulator.inputs(),
            RoomReactor::Pfr { simulator } => simulator.inputs(),
        }
    }

    pub fn pid_params(&self) -> (f64, f64, f64) {
        let pid = match self {
            RoomReactor::Cstr { simulator } => simulator.pid(),
            RoomReactor::Batch { simulator, .. } => simulator.pid(),
            RoomReactor::Pfr { simulator } => simulator.pid(),
        };
        let cfg = pid.config();
        (cfg.kp, cfg.ti, cfg.td)
    }

    pub fn is_pid_auto(&self) -> bool {
        let pid = match self {
            RoomReactor::Cstr { simulator } => simulator.pid(),
            RoomReactor::Batch { simulator, .. } => simulator.pid(),
            RoomReactor::Pfr { simulator } => simulator.pid(),
        };
        pid.mode() == ControlMode::Auto
    }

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

    pub fn step(&mut self) {
        match self {
            RoomReactor::Cstr { simulator } => {
                simulator.step();
            }
            RoomReactor::Batch {
                simulator,
                batch_phase,
                ..
            } => {
                if *batch_phase == BatchPhase::Reacting {
                    simulator.step();
                }
            }
            RoomReactor::Pfr { simulator } => {
                simulator.step();
            }
        }
    }

    pub fn set_valve_manual(&mut self, opening_pct: f64) {
        match self {
            RoomReactor::Cstr { simulator } => {
                simulator.set_pid_auto(false, simulator.pid_setpoint());
                simulator.set_valve_manual(opening_pct);
            }
            RoomReactor::Batch { simulator, .. } => {
                simulator.set_pid_auto(false, simulator.pid_setpoint());
                simulator.set_valve_manual(opening_pct);
            }
            RoomReactor::Pfr { simulator } => {
                simulator.set_pid_auto(false, simulator.pid_setpoint());
                simulator.set_valve_manual(opening_pct);
            }
        }
    }

    pub fn set_pid_auto(&mut self, auto: bool, setpoint_k: f64) {
        match self {
            RoomReactor::Cstr { simulator } => simulator.set_pid_auto(auto, setpoint_k),
            RoomReactor::Batch { simulator, .. } => simulator.set_pid_auto(auto, setpoint_k),
            RoomReactor::Pfr { simulator } => simulator.set_pid_auto(auto, setpoint_k),
        }
    }

    pub fn set_pid_params(&mut self, kp: f64, ti: f64, td: f64) -> Result<(), String> {
        let res = match self {
            RoomReactor::Cstr { simulator } => simulator.set_pid_params(kp, ti, td),
            RoomReactor::Batch { simulator, .. } => simulator.set_pid_params(kp, ti, td),
            RoomReactor::Pfr { simulator } => simulator.set_pid_params(kp, ti, td),
        };
        res.map_err(|e| format!("Parametros del PID invalidos: {:?}", e))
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

    pub fn apply_perturbation(&mut self, kind: &PerturbationKind) {
        let inp = *self.inputs();
        match kind {
            PerturbationKind::FeedTempStep { delta_t0_k } => {
                let new_t0 = (inp.t0 + delta_t0_k).max(1.0);
                self.set_feed(inp.f, inp.ca0, inp.cb0, new_t0);
            }
            PerturbationKind::FeedFlowStep { delta_f } => {
                let new_f = (inp.f + delta_f).max(0.0);
                self.set_feed(new_f, inp.ca0, inp.cb0, inp.t0);
            }
            PerturbationKind::FeedConcStep {
                delta_ca0,
                delta_cb0,
            } => {
                let new_ca0 = (inp.ca0 + delta_ca0).max(0.0);
                let new_cb0 = (inp.cb0 + delta_cb0).max(0.0);
                self.set_feed(inp.f, new_ca0, new_cb0, inp.t0);
            }
            PerturbationKind::JacketTempStep { delta_tj0_k } => {
                let new_tj0 = (inp.tj0 + delta_tj0_k).max(1.0);
                self.set_jacket_inlet_temp(new_tj0);
            }
        }
    }

    pub fn apply_scenario(&mut self, scenario: ScenarioKind) {
        match scenario {
            ScenarioKind::Startup => {
                let _ = self.set_pid_params(2.0, 50.0, 0.0);
                self.set_pid_auto(false, 310.0);
                self.set_feed(0.01, 2000.0, 2000.0, 300.0);
                self.set_jacket_inlet_temp(290.0);
                match self {
                    RoomReactor::Cstr { simulator } => {
                        if simulator.state().t > 320.0 {
                            simulator
                                .set_state_and_sync(State::new(1795.0, 1795.0, 306.0, 298.0), 50.0);
                        } else {
                            simulator.set_valve_manual(50.0);
                        }
                    }
                    RoomReactor::Batch { simulator, .. } => {
                        simulator.set_valve_manual(50.0);
                    }
                    RoomReactor::Pfr { simulator } => {
                        simulator.set_state_and_sync(
                            PfrState::uniform(State::new(1800.0, 1800.0, 305.0, 295.0)),
                            50.0,
                        );
                    }
                }
            }
            ScenarioKind::Servo => {
                let _ = self.set_pid_params(4.0, 25.0, 2.0);
                self.set_pid_auto(true, 340.0);
                match self {
                    RoomReactor::Cstr { simulator } => {
                        simulator.set_feed(0.01, 2000.0, 2000.0, 300.0);
                        simulator.set_jacket_inlet_temp(280.0);
                        if simulator.state().t < 335.0 || simulator.state().t > 343.0 {
                            simulator
                                .set_state_and_sync(State::new(832.4, 832.4, 340.0, 306.9), 58.7);
                        }
                    }
                    RoomReactor::Batch { simulator, .. } => {
                        simulator.set_feed(0.0, 2000.0, 2000.0, 300.0);
                        simulator.set_jacket_inlet_temp(290.0);
                    }
                    RoomReactor::Pfr { simulator } => {
                        let _ = simulator.set_pid_params(3.5, 35.0, 2.0);
                        simulator.set_feed(0.01, 2000.0, 2000.0, 308.0);
                        simulator.set_jacket_inlet_temp(290.0);
                        if simulator.state().cells[PFR_CELLS - 1].t < 330.0
                            || simulator.state().cells[PFR_CELLS - 1].t > 345.0
                        {
                            let mut cells = [State::new(0.0, 0.0, 0.0, 0.0); PFR_CELLS];
                            let denom = (PFR_CELLS - 1) as f64;
                            for (i, cell) in cells.iter_mut().enumerate() {
                                let frac = i as f64 / denom;
                                let ca = 1850.0 + (620.0 - 1850.0) * frac;
                                let t = 310.0 + (340.0 - 310.0) * frac;
                                let tj = 298.0 + (318.0 - 298.0) * frac;
                                *cell = State::new(ca, ca, t, tj);
                            }
                            simulator.set_state_and_sync(PfrState { cells }, 35.0);
                        }
                    }
                }
            }
            ScenarioKind::Regulatory => {
                let _ = self.set_pid_params(7.0, 15.0, 2.0);
                self.set_pid_auto(true, 350.0);
                match self {
                    RoomReactor::Cstr { simulator } => {
                        simulator.set_feed(0.01, 2000.0, 2000.0, 300.0);
                        simulator.set_jacket_inlet_temp(280.0);
                        if simulator.state().t < 346.0 {
                            simulator
                                .set_state_and_sync(State::new(599.0, 599.0, 350.0, 314.5), 49.2);
                        }
                    }
                    RoomReactor::Batch { simulator, .. } => {
                        simulator.set_feed(0.0, 2000.0, 2000.0, 300.0);
                        simulator.set_jacket_inlet_temp(285.0);
                    }
                    RoomReactor::Pfr { simulator } => {
                        simulator.set_feed(0.01, 2000.0, 2000.0, 310.0);
                        simulator.set_jacket_inlet_temp(288.0);
                    }
                }
            }
        }
    }

    pub fn apply_batch_op(&mut self, op: BatchOp) -> Result<BatchPhase, String> {
        match self {
            RoomReactor::Batch {
                simulator,
                batch_phase,
                phase_history,
            } => {
                let next = batch_phase.apply_op(op).map_err(|e| e.to_string())?;
                if next == BatchPhase::Charging {
                    let inp = *simulator.inputs();
                    let ca0 = inp.ca0.max(2000.0);
                    let cb0 = inp.cb0.max(2000.0);
                    simulator.set_feed(0.0, ca0, cb0, inp.t0);
                    simulator.set_state_and_sync(
                        State::new(ca0, cb0, 310.0, 300.0),
                        simulator.valve_cmd_pct(),
                    );
                }
                *batch_phase = next;
                let current_ticks = simulator.ticks();
                phase_history.push((current_ticks, next));
                Ok(next)
            }
            _ => Err("Operacion de batch no soportada en reactores CSTR/PFR".to_string()),
        }
    }

    pub fn rewind_to(&mut self, target_time_s: f64) -> (u64, f64) {
        match self {
            RoomReactor::Cstr { simulator } => simulator.rewind_to(target_time_s),
            RoomReactor::Batch {
                simulator,
                batch_phase,
                phase_history,
            } => {
                let (restored_epoch, restored_t) = simulator.rewind_to(target_time_s);
                let restored_ticks = simulator.ticks();
                if let Some((_, phase)) = phase_history
                    .iter()
                    .rev()
                    .find(|(t, _)| *t <= restored_ticks)
                {
                    *batch_phase = *phase;
                }
                phase_history.retain(|(t, _)| *t <= restored_ticks);
                (restored_epoch, restored_t)
            }
            RoomReactor::Pfr { simulator } => simulator.rewind_to(target_time_s),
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

#[must_use]
pub fn flows_from_feed(f: f64, ca0: f64, cb0: f64) -> (f64, f64) {
    let f_clean = if f.is_finite() { f.max(0.0) } else { 0.0 };
    let ca_clean = if ca0.is_finite() { ca0.max(0.0) } else { 0.0 };
    let cb_clean = if cb0.is_finite() { cb0.max(0.0) } else { 0.0 };
    let conc_sum = ca_clean + cb_clean;
    if conc_sum > 1e-9 {
        (
            f_clean * (ca_clean / conc_sum),
            f_clean * (cb_clean / conc_sum),
        )
    } else {
        (f_clean * 0.5, f_clean * 0.5)
    }
}

fn generate_creator_token(room_id: &str, seed: u64) -> String {
    let mut hasher = FnvHasher::default();
    room_id.hash(&mut hasher);
    seed.hash(&mut hasher);
    let mut rng = Pcg32::new(hasher.finish(), 1);
    format!("ct-{:08x}{:08x}", rng.next_u32(), rng.next_u32())
}

pub struct Sala {
    pub room_id: String,
    pub reactor_type: ReactorType,
    pub guest_policy: GuestAccessPolicy,
    pub creator_token: String,
    pub creator_user_name: Option<String>,
    pub reactor: RoomReactor,
    pub feed_flows: (f64, f64),
    pub log: TelemetryLog,
    pub speed: SimSpeed,
    pub users: Vec<ActiveUserDto>,
    pub rewound_to_sim_time_s: Option<f64>,
    pub events: VecDeque<RoomEvent>,
    pub next_event_id: u64,
    user_last_seen_tick: HashMap<String, u64>,
    presence_clock: u64,
}

impl Sala {
    pub fn new(room_id: String, req: CreateRoomRequest) -> Self {
        let reactor = RoomReactor::new(req.reactor_type, req.seed);
        let inp = reactor.inputs();
        let feed_flows = flows_from_feed(inp.f, inp.ca0, inp.cb0);
        let creator_token = generate_creator_token(&room_id, req.seed);

        Self {
            room_id,
            reactor_type: req.reactor_type,
            guest_policy: req.guest_policy,
            creator_token,
            creator_user_name: None,
            reactor,
            feed_flows,
            log: TelemetryLog::new(DEFAULT_TELEMETRY_CAPACITY),
            speed: SimSpeed::X1,
            users: Vec::new(),
            rewound_to_sim_time_s: None,
            events: VecDeque::with_capacity(MAX_ROOM_EVENTS),
            next_event_id: 1,
            user_last_seen_tick: HashMap::new(),
            presence_clock: 0,
        }
    }

    pub fn push_event(
        &mut self,
        user_name: Option<&str>,
        role_override: Option<Role>,
        description: String,
    ) {
        let name = user_name.unwrap_or("Sistema").to_string();
        let role = role_override.unwrap_or_else(|| {
            self.users
                .iter()
                .find(|u| u.user_name == name)
                .map(|u| u.role)
                .unwrap_or(Role::Teacher)
        });

        let event = RoomEvent {
            event_id: self.next_event_id,
            sim_time_s: self.reactor.simulation_time_seconds(),
            user_name: name,
            role,
            description,
        };
        self.next_event_id += 1;

        if self.events.len() >= MAX_ROOM_EVENTS {
            self.events.pop_back();
        }
        self.events.push_front(event);
    }

    pub fn snapshot(&self) -> RoomSnapshot {
        let (kp, ti, td) = self.reactor.pid_params();
        let inputs = self.reactor.inputs();
        let (axial_ca, axial_t) = self.reactor.axial_profiles();

        let latest_sample = if let Some(sample) = self.log.latest() {
            TelemetrySample {
                seq_id: sample.seq_id,
                epoch: sample.epoch,
                sim_time_s: sample.data.t_sim,
                ca: sample.data.ca,
                cb: sample.data.cb,
                t_real: sample.data.temp_real,
                t_measured: sample.data.temp_medida,
                tj: sample.data.tj,
                valve_cmd_pct: sample.data.salida_pid,
                pid_sp: sample.data.consigna,
                stiffness_warning: sample.data.rigidez,
                batch_phase: sample.data.fase_lote.map(to_batch_phase_dto),
                axial_ca,
                axial_t,
            }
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
            guest_policy: self.guest_policy,
            batch_phase: self.reactor.current_batch_phase().map(to_batch_phase_dto),
            epoch: self.log.current_epoch(),
            latest_seq_id: self.log.last_assigned_seq_id(),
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
            recent_events: self.events.iter().cloned().collect(),
        }
    }

    pub fn join(&mut self, req: JoinRoomRequest) -> JoinRoomResponse {
        let trimmed = req.user_name.trim();
        let base_name = if trimmed.is_empty() {
            "Operador 1".to_string()
        } else {
            trimmed.to_string()
        };

        let is_creator = req
            .creator_token
            .as_deref()
            .is_some_and(|tok| !tok.is_empty() && tok == self.creator_token);

        let assigned_access = if is_creator {
            AccessMode::Editor
        } else {
            match self.guest_policy {
                GuestAccessPolicy::EditorOrViewer => req.access_mode,
                GuestAccessPolicy::ViewerOnly => AccessMode::Viewer,
            }
        };

        let assigned_user_name = if is_creator {
            self.creator_user_name = Some(base_name.clone());
            base_name
        } else if self.creator_user_name.as_deref() == Some(base_name.as_str()) {
            let mut suffix = 2_u32;
            loop {
                let candidate = format!("{base_name} ({suffix})");
                let collides_creator =
                    self.creator_user_name.as_deref() == Some(candidate.as_str());
                let collides_different_mode = self
                    .users
                    .iter()
                    .any(|u| u.user_name == candidate && u.access_mode != assigned_access);
                if !collides_creator && !collides_different_mode {
                    break candidate;
                }
                suffix += 1;
            }
        } else {
            base_name
        };

        let role_desc = match req.role {
            Role::Teacher => "Docente",
            Role::Student => "Operador",
        };
        let access_desc = match assigned_access {
            AccessMode::Editor => "Editor",
            AccessMode::Viewer => "Visualizador",
        };
        let desc = format!("ingresó a la sala como {} ({})", role_desc, access_desc);
        self.push_event(Some(&assigned_user_name), Some(req.role), desc);

        if let Some(user) = self
            .users
            .iter_mut()
            .find(|u| u.user_name == assigned_user_name)
        {
            user.role = req.role;
            user.access_mode = assigned_access;
        } else {
            self.users.push(ActiveUserDto {
                user_name: assigned_user_name.clone(),
                role: req.role,
                access_mode: assigned_access,
                last_control: None,
            });
        }

        self.user_last_seen_tick
            .insert(assigned_user_name.clone(), self.presence_clock);

        JoinRoomResponse {
            snapshot: self.snapshot(),
            assigned_user_name,
            assigned_access,
        }
    }

    pub fn leave(&mut self, user_name: &str) -> bool {
        let trimmed = user_name.trim();
        if trimmed.is_empty() {
            return false;
        }
        let Some(pos) = self.users.iter().position(|u| u.user_name == trimmed) else {
            return false;
        };
        let removed = self.users.remove(pos);
        self.user_last_seen_tick.remove(&removed.user_name);
        self.push_event(
            Some(&removed.user_name),
            Some(removed.role),
            "salió de la sala".to_string(),
        );
        true
    }

    pub fn touch_user(&mut self, user_name: &str) {
        let trimmed = user_name.trim();
        if !trimmed.is_empty() && self.users.iter().any(|u| u.user_name == trimmed) {
            self.user_last_seen_tick
                .insert(trimmed.to_string(), self.presence_clock);
        }
    }

    pub fn advance_presence_clock(&mut self, max_idle_ticks: u64) -> Vec<String> {
        self.presence_clock = self.presence_clock.saturating_add(1);
        let now = self.presence_clock;
        let stale_users: Vec<String> = self
            .users
            .iter()
            .filter(|u| {
                let last_seen = self
                    .user_last_seen_tick
                    .get(&u.user_name)
                    .copied()
                    .unwrap_or(0);
                now.saturating_sub(last_seen) > max_idle_ticks
            })
            .map(|u| u.user_name.clone())
            .collect();

        for name in &stale_users {
            if let Some(pos) = self.users.iter().position(|u| u.user_name == *name) {
                let removed = self.users.remove(pos);
                self.user_last_seen_tick.remove(&removed.user_name);
                self.push_event(
                    Some(&removed.user_name),
                    Some(removed.role),
                    "se desconectó de la sala".to_string(),
                );
            }
        }

        stale_users
    }

    fn ensure_can_edit(&self, user_name: Option<&str>) -> Result<(), String> {
        if let Some(name) = user_name {
            if let Some(user) = self.users.iter().find(|u| u.user_name == name) {
                if user.access_mode == AccessMode::Viewer {
                    return Err(format!(
                        "FORBIDDEN: El usuario '{}' está en modo Visualizador (solo lectura)",
                        name
                    ));
                }
                return Ok(());
            }
            if self.guest_policy == GuestAccessPolicy::ViewerOnly {
                return Err(format!(
                    "FORBIDDEN: La sala solo permite edición al creador; '{}' no tiene permisos de Editor",
                    name
                ));
            }
            return Ok(());
        }
        if self.guest_policy == GuestAccessPolicy::ViewerOnly {
            return Err(
                "FORBIDDEN: Esta sala restringe la edición; se requiere usuario Editor".to_string(),
            );
        }
        Ok(())
    }

    pub fn tick(&mut self) -> Vec<TelemetrySample> {
        let steps = steps_for_speed(self.speed);
        let mut samples = Vec::with_capacity(steps);

        for idx in 0..steps {
            self.reactor.step();

            let (axial_ca, axial_t) = if idx + 1 == steps {
                self.reactor.axial_profiles()
            } else {
                (None, None)
            };
            let data = TelemetryData {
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
            };

            let log_sample = self.log.push(data);

            samples.push(TelemetrySample {
                seq_id: log_sample.seq_id,
                epoch: log_sample.epoch,
                sim_time_s: log_sample.data.t_sim,
                ca: log_sample.data.ca,
                cb: log_sample.data.cb,
                t_real: log_sample.data.temp_real,
                t_measured: log_sample.data.temp_medida,
                tj: log_sample.data.tj,
                valve_cmd_pct: log_sample.data.salida_pid,
                pid_sp: log_sample.data.consigna,
                stiffness_warning: log_sample.data.rigidez,
                batch_phase: log_sample.data.fase_lote.map(to_batch_phase_dto),
                axial_ca,
                axial_t,
            });
        }

        samples
    }

    pub fn rewind_to(&mut self, target_sim_time_s: f64) -> f64 {
        self.rewind_to_by(None, target_sim_time_s)
    }

    pub fn rewind_to_by(&mut self, user_name: Option<&str>, target_sim_time_s: f64) -> f64 {
        let prev_epoch = self.reactor.epoch();
        let (new_epoch, restored_t) = self.reactor.rewind_to(target_sim_time_s);
        if new_epoch == prev_epoch {
            return restored_t;
        }
        if self.reactor_type != ReactorType::Batch {
            let inp = self.reactor.inputs();
            self.feed_flows = flows_from_feed(inp.f, inp.ca0, inp.cb0);
        }
        self.log.rewind_to(restored_t);
        self.rewound_to_sim_time_s = Some(restored_t);
        let role_override = if user_name.is_none() {
            Some(Role::Teacher)
        } else {
            None
        };
        self.push_event(
            user_name,
            role_override,
            format!("rebobinó la simulación a t = {:.1} s", restored_t),
        );
        restored_t
    }

    pub fn apply_command(
        &mut self,
        user_name: Option<&str>,
        cmd: CommandPayload,
    ) -> Result<(), String> {
        self.ensure_can_edit(user_name)?;
        match cmd {
            CommandPayload::SetValveManual { opening_pct, .. } => {
                if !opening_pct.is_finite() || opening_pct < 0.0 || opening_pct > 100.0 {
                    return Err(format!(
                        "Apertura de valvula fuera de rango [0, 100]: {}",
                        opening_pct
                    ));
                }
                self.reactor.set_valve_manual(opening_pct);
                self.push_event(
                    user_name,
                    None,
                    format!("fijó apertura manual de válvula al {:.1}%", opening_pct),
                );
                self.update_user_last_control(user_name, "SetValveManual");
                Ok(())
            }
            CommandPayload::SetPidMode {
                auto, setpoint_k, ..
            } => {
                if !setpoint_k.is_finite() || setpoint_k <= 0.0 || setpoint_k > 1000.0 {
                    return Err(format!("Temperatura invalida: {} K", setpoint_k));
                }
                self.reactor.set_pid_auto(auto, setpoint_k);
                if auto {
                    self.push_event(
                        user_name,
                        None,
                        format!("activó modo PID AUTO con {:.1} K", setpoint_k),
                    );
                } else {
                    self.push_event(
                        user_name,
                        None,
                        "cambio a control MANUAL de válvula".to_string(),
                    );
                }
                self.update_user_last_control(user_name, "SetPidMode");
                Ok(())
            }
            CommandPayload::SetPidParams { kp, ti, td, .. } => {
                if !kp.is_finite() || kp <= 0.0 {
                    return Err(format!("Kp invalido (debe ser > 0): {}", kp));
                }
                if !ti.is_finite() || ti <= 0.0 {
                    return Err(format!(
                        "Tiempo integral Ti invalido (debe ser > 0): {}",
                        ti
                    ));
                }
                if !td.is_finite() || td < 0.0 {
                    return Err(format!(
                        "Tiempo derivativo Td invalido (debe ser >= 0): {}",
                        td
                    ));
                }
                self.reactor.set_pid_params(kp, ti, td)?;
                self.push_event(
                    user_name,
                    None,
                    format!("actualizó PID (Kp={:.2}, Ti={:.1}s, Td={:.2}s)", kp, ti, td),
                );
                self.update_user_last_control(user_name, "SetPidParams");
                Ok(())
            }
            CommandPayload::SetFeed {
                f, ca0, cb0, t0, ..
            } => {
                if !f.is_finite() || f < 0.0 {
                    return Err(format!("Caudal F invalido (debe ser >= 0): {}", f));
                }
                if !ca0.is_finite() || ca0 < 0.0 {
                    return Err(format!(
                        "Concentracion CA0 invalida (debe ser >= 0): {}",
                        ca0
                    ));
                }
                if !cb0.is_finite() || cb0 < 0.0 {
                    return Err(format!(
                        "Concentracion CB0 invalida (debe ser >= 0): {}",
                        cb0
                    ));
                }
                if !t0.is_finite() || t0 <= 0.0 || t0 > 1000.0 {
                    return Err(format!("Temperatura T0 invalida: {} K", t0));
                }
                self.feed_flows = flows_from_feed(f, ca0, cb0);
                self.reactor.set_feed(f, ca0, cb0, t0);
                self.push_event(
                    user_name,
                    None,
                    format!(
                        "ajuste de alimentación (F={:.3} m³/s, CA0={:.1}, CB0={:.1}, T0={:.1} K)",
                        f, ca0, cb0, t0
                    ),
                );
                self.update_user_last_control(user_name, "SetFeed");
                Ok(())
            }
            CommandPayload::InjectPerturbation { kind, .. } => {
                self.reactor.apply_perturbation(&kind);
                if self.reactor_type != ReactorType::Batch {
                    let inp = self.reactor.inputs();
                    self.feed_flows = flows_from_feed(inp.f, inp.ca0, inp.cb0);
                } else {
                    let inp = self.reactor.inputs();
                    let current_total = self.feed_flows.0 + self.feed_flows.1;
                    let new_total = match &kind {
                        PerturbationKind::FeedFlowStep { delta_f } => {
                            (current_total + delta_f).max(0.0)
                        }
                        _ => current_total,
                    };
                    self.feed_flows = flows_from_feed(new_total, inp.ca0, inp.cb0);
                }
                let desc = match &kind {
                    PerturbationKind::FeedTempStep { delta_t0_k } => {
                        format!(
                            "perturbación de temperatura de entrada {:+.1} K",
                            delta_t0_k
                        )
                    }
                    PerturbationKind::FeedFlowStep { delta_f } => {
                        format!("perturbación de caudal {:+.3} m³/s", delta_f)
                    }
                    PerturbationKind::FeedConcStep {
                        delta_ca0,
                        delta_cb0,
                    } => {
                        format!(
                            "perturbación de concentración (ΔCA0={:+.1}, ΔCB0={:+.1} mol/m³)",
                            delta_ca0, delta_cb0
                        )
                    }
                    PerturbationKind::JacketTempStep { delta_tj0_k } => {
                        format!(
                            "perturbación de temperatura de camisa {:+.1} K",
                            delta_tj0_k
                        )
                    }
                };
                self.push_event(user_name, None, format!("agregó perturbación: {}", desc));
                self.update_user_last_control(user_name, "InjectPerturbation");
                Ok(())
            }
            CommandPayload::SetSimSpeed { speed } => {
                self.speed = speed;
                let speed_str = match speed {
                    SimSpeed::Paused => "Pausado",
                    SimSpeed::X1 => "1x",
                    SimSpeed::X5 => "5x",
                    SimSpeed::X10 => "10x",
                    SimSpeed::X50 => "50x",
                };
                self.push_event(
                    user_name,
                    None,
                    format!("cambió velocidad de simulación a {}", speed_str),
                );
                self.update_user_last_control(user_name, "SetSimSpeed");
                Ok(())
            }
            CommandPayload::Rewind { target_sim_time_s } => {
                if !target_sim_time_s.is_finite() || target_sim_time_s < 0.0 {
                    return Err(format!(
                        "Tiempo de rewind invalido (debe ser >= 0): {}",
                        target_sim_time_s
                    ));
                }
                self.rewind_to_by(user_name, target_sim_time_s);
                self.update_user_last_control(user_name, "Rewind");
                Ok(())
            }
            CommandPayload::ApplyScenario { scenario, .. } => {
                self.reactor.apply_scenario(scenario);
                let inp = self.reactor.inputs();
                self.feed_flows = flows_from_feed(inp.f, inp.ca0, inp.cb0);
                let scen_str = match scenario {
                    ScenarioKind::Startup => "Arranque",
                    ScenarioKind::Servo => "Servo",
                    ScenarioKind::Regulatory => "Regulatorio",
                };
                self.push_event(user_name, None, format!("aplicó escenario '{}'", scen_str));
                self.update_user_last_control(user_name, "ApplyScenario");
                Ok(())
            }
        }
    }

    pub fn apply_batch_op(
        &mut self,
        user_name: Option<&str>,
        req: BatchOpRequest,
    ) -> Result<BatchPhaseDto, String> {
        self.ensure_can_edit(user_name)?;
        let op = match req.op {
            BatchOpDto::Charge => BatchOp::Charge,
            BatchOpDto::StartReaction => BatchOp::StartReaction,
            BatchOpDto::Drain => BatchOp::Drain,
        };
        let new_phase = self.reactor.apply_batch_op(op)?;
        let phase_name = match new_phase {
            BatchPhase::Idle => "Idle",
            BatchPhase::Charging => "Charging",
            BatchPhase::Reacting => "Reacting",
            BatchPhase::Draining => "Draining",
        };
        self.push_event(
            user_name,
            None,
            format!("operacion de Batch -> {}", phase_name),
        );
        self.update_user_last_control(user_name, "BatchOp");
        Ok(to_batch_phase_dto(new_phase))
    }

    #[must_use]
    pub fn control_state(&self) -> RoomControlState {
        let (kp, ti, td) = self.reactor.pid_params();
        let inputs = self.reactor.inputs();
        RoomControlState {
            pid_auto: self.reactor.is_pid_auto(),
            pid_sp_k: self.reactor.pid_setpoint_k(),
            valve_cmd_pct: self.reactor.valve_opening_percent(),
            kp,
            ti,
            td,
            flow_a: self.feed_flows.0,
            flow_b: self.feed_flows.1,
            f: inputs.f,
            ca0: inputs.ca0,
            cb0: inputs.cb0,
            t0: inputs.t0,
            tj0: inputs.tj0,
            batch_phase: self.reactor.current_batch_phase().map(to_batch_phase_dto),
            t_real: self.reactor.real_temperature_k(),
            t_measured: self.reactor.measured_temperature_k(),
            ca: self.reactor.ca_concentration(),
            cb: self.reactor.cb_concentration(),
            tj: self.reactor.jacket_temperature_k(),
            stiffness_warning: self.reactor.has_numerical_stiffness_warning(),
        }
    }

    pub fn telemetry_since(&self, since_seq: u64, client_epoch: u64) -> TelemetryResponse {
        let ctrl = self.control_state();

        match self.log.get_since(since_seq, client_epoch) {
            Ok(raw_samples) => {
                let len = raw_samples.len();
                let (mut axial_ca, mut axial_t) = if len > 0 {
                    self.reactor.axial_profiles()
                } else {
                    (None, None)
                };
                let samples = raw_samples
                    .into_iter()
                    .enumerate()
                    .map(|(idx, s)| -> TelemetrySample {
                        let is_last = idx + 1 == len;
                        TelemetrySample {
                            seq_id: s.seq_id,
                            epoch: s.epoch,
                            sim_time_s: s.data.t_sim,
                            ca: s.data.ca,
                            cb: s.data.cb,
                            t_real: s.data.temp_real,
                            t_measured: s.data.temp_medida,
                            tj: s.data.tj,
                            valve_cmd_pct: s.data.salida_pid,
                            pid_sp: s.data.consigna,
                            stiffness_warning: s.data.rigidez,
                            batch_phase: s.data.fase_lote.map(to_batch_phase_dto),
                            axial_ca: if is_last { axial_ca.take() } else { None },
                            axial_t: if is_last { axial_t.take() } else { None },
                        }
                    })
                    .collect();

                TelemetryResponse {
                    epoch: self.log.current_epoch(),
                    speed: self.speed,
                    rewound_to_sim_time_s: self.rewound_to_sim_time_s,
                    samples,
                    snapshot: None,
                    control_state: Some(ctrl),
                    active_users: self.users.clone(),
                    recent_events: self.events.iter().cloned().collect(),
                }
            }
            Err(_) => TelemetryResponse {
                epoch: self.log.current_epoch(),
                speed: self.speed,
                rewound_to_sim_time_s: self.rewound_to_sim_time_s,
                samples: Vec::new(),
                snapshot: Some(self.snapshot()),
                control_state: Some(ctrl),
                active_users: self.users.clone(),
                recent_events: self.events.iter().cloned().collect(),
            },
        }
    }

    pub fn export_csv(&self) -> String {
        let samples: Vec<TelemetrySample> = self
            .log
            .all_samples()
            .into_iter()
            .map(|s| -> TelemetrySample {
                TelemetrySample {
                    seq_id: s.seq_id,
                    epoch: s.epoch,
                    sim_time_s: s.data.t_sim,
                    ca: s.data.ca,
                    cb: s.data.cb,
                    t_real: s.data.temp_real,
                    t_measured: s.data.temp_medida,
                    tj: s.data.tj,
                    valve_cmd_pct: s.data.salida_pid,
                    pid_sp: s.data.consigna,
                    stiffness_warning: s.data.rigidez,
                    batch_phase: s.data.fase_lote.map(to_batch_phase_dto),
                    axial_ca: None,
                    axial_t: None,
                }
            })
            .collect();

        to_csv(&samples)
    }

    fn update_user_last_control(&mut self, user_name: Option<&str>, action: &str) {
        let Some(name) = user_name else { return };
        if let Some(user) = self.users.iter_mut().find(|u| u.user_name == name) {
            user.last_control = Some(action.to_string());
        }
        self.touch_user(name);
    }
}

fn steps_for_speed(speed: SimSpeed) -> usize {
    match speed {
        SimSpeed::Paused => 0,
        SimSpeed::X1 => 1,
        SimSpeed::X5 => 5,
        SimSpeed::X10 => 10,
        SimSpeed::X50 => 50,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::protocol::dto::Role;

    fn make_req(reactor_type: ReactorType, seed: u64) -> CreateRoomRequest {
        CreateRoomRequest {
            reactor_type,
            seed,
            guest_policy: GuestAccessPolicy::EditorOrViewer,
        }
    }

    fn make_join(user_name: &str, role: Role) -> JoinRoomRequest {
        JoinRoomRequest {
            user_name: user_name.to_string(),
            role,
            access_mode: AccessMode::Editor,
            creator_token: None,
        }
    }

    #[test]
    fn test_cstr_room_creation() {
        let req = make_req(ReactorType::Cstr, 42);
        let sala = Sala::new("sala-cstr".to_string(), req);
        assert_eq!(sala.room_id, "sala-cstr");
        assert_eq!(sala.reactor_type, ReactorType::Cstr);
        assert_eq!(sala.speed, SimSpeed::X1);
        assert!(sala.users.is_empty());
        assert_eq!(sala.log.len(), 0);
        assert_eq!(sala.reactor.current_batch_phase(), None);
        assert_eq!(sala.reactor.real_temperature_k(), 310.0);
    }

    #[test]
    fn test_batch_room_creation() {
        let req = make_req(ReactorType::Batch, 123);
        let sala = Sala::new("sala-batch".to_string(), req);
        assert_eq!(sala.reactor_type, ReactorType::Batch);
        assert_eq!(sala.reactor.current_batch_phase(), Some(BatchPhase::Idle));
    }

    #[test]
    fn test_pfr_room_creation() {
        let req = make_req(ReactorType::Pfr, 999);
        let sala = Sala::new("sala-pfr".to_string(), req);
        assert_eq!(sala.reactor_type, ReactorType::Pfr);
        assert_eq!(sala.reactor.current_batch_phase(), None);
    }

    #[test]
    fn test_user_join_and_snapshot_generation() {
        let req = make_req(ReactorType::Cstr, 777);
        let mut sala = Sala::new("sala-test".to_string(), req);

        // Snapshot inicial con valores por defecto del reactor y seq_id = 0
        let snap0 = sala.snapshot();
        assert_eq!(snap0.latest_seq_id, 0);
        assert_eq!(snap0.epoch, 1);
        assert_eq!(snap0.sim_time_s, 0.0);
        assert_eq!(snap0.latest_sample.seq_id, 0);
        assert_eq!(snap0.latest_sample.t_real, 310.0);
        assert!(snap0.latest_sample.axial_ca.is_none());
        assert!(snap0.active_users.is_empty());

        // Primer usuario se une
        let join_res = sala.join(make_join("alumno_1", Role::Student));
        assert_eq!(join_res.snapshot.active_users.len(), 1);
        assert_eq!(join_res.snapshot.active_users[0].user_name, "alumno_1");
        assert_eq!(join_res.snapshot.active_users[0].role, Role::Student);

        // Mismo usuario se vuelve a unir con rol actualizado (no duplica)
        let join_res2 = sala.join(make_join("alumno_1", Role::Teacher));
        assert_eq!(join_res2.snapshot.active_users.len(), 1);
        assert_eq!(join_res2.snapshot.active_users[0].role, Role::Teacher);

        // Segundo usuario se une
        let join_res3 = sala.join(make_join("alumno_2", Role::Student));
        assert_eq!(join_res3.snapshot.active_users.len(), 2);
    }

    #[test]
    fn test_tick_advances_simulation_clock_and_samples() {
        let req = make_req(ReactorType::Cstr, 1234);
        let mut sala = Sala::new("sala-tick".to_string(), req);

        // con SimSpeed::Paused no debe avanzar el tiempo ni generar muestras
        sala.speed = SimSpeed::Paused;
        let paused_samples = sala.tick();
        assert!(paused_samples.is_empty());
        assert_eq!(sala.reactor.simulation_time_seconds(), 0.0);
        assert_eq!(sala.log.len(), 0);

        // con SimSpeed::X1 avanza 1 paso (0.1 s) y genera 1 muestra
        sala.speed = SimSpeed::X1;
        let x1_samples = sala.tick();
        assert_eq!(x1_samples.len(), 1);
        assert_eq!(x1_samples[0].seq_id, 1);
        assert!((sala.reactor.simulation_time_seconds() - 0.1).abs() < 1e-9);
        assert_eq!(sala.log.len(), 1);

        // con SimSpeed::X5 avanza 5 pasos (0.5 s más -> total 0.6 s) y genera 5 muestras
        sala.speed = SimSpeed::X5;
        let x5_samples = sala.tick();
        assert_eq!(x5_samples.len(), 5);
        assert_eq!(x5_samples[0].seq_id, 2);
        assert_eq!(x5_samples[4].seq_id, 6);
        assert!((sala.reactor.simulation_time_seconds() - 0.6).abs() < 1e-9);
        assert_eq!(sala.log.len(), 6);

        // Snapshot posterior al tick refleja el último seq_id
        let snap = sala.snapshot();
        assert_eq!(snap.latest_seq_id, 6);
        assert!((snap.sim_time_s - 0.6).abs() < 1e-9);
    }

    #[test]
    fn test_pfr_tick_includes_axial_profiles() {
        let req = make_req(ReactorType::Pfr, 4321);
        let mut sala = Sala::new("sala-pfr-tick".to_string(), req);
        sala.speed = SimSpeed::X1;

        let samples = sala.tick();
        assert_eq!(samples.len(), 1);
        let sample = &samples[0];
        assert!(sample.axial_ca.is_some());
        assert!(sample.axial_t.is_some());
        assert_eq!(sample.axial_ca.as_ref().unwrap().len(), PFR_CELLS);
        assert_eq!(sample.axial_t.as_ref().unwrap().len(), PFR_CELLS);
    }

    #[test]
    fn test_apply_valid_commands_and_audit() {
        let req = make_req(ReactorType::Cstr, 555);
        let mut sala = Sala::new("sala-cmd".to_string(), req);
        sala.join(make_join("alumno", Role::Student));

        // comando valvula manual
        let cmd_valve = CommandPayload::SetValveManual {
            opening_pct: 75.0,
            client_seq: 1,
        };
        assert!(sala.apply_command(Some("alumno"), cmd_valve).is_ok());
        assert_eq!(sala.reactor.valve_opening_percent(), 75.0);
        assert_eq!(
            sala.users[0].last_control.as_deref(),
            Some("SetValveManual")
        );

        // comando modo PID y setpoint
        let cmd_pid = CommandPayload::SetPidMode {
            auto: true,
            setpoint_k: 330.0,
            client_seq: 2,
        };
        assert!(sala.apply_command(Some("alumno"), cmd_pid).is_ok());
        assert!(sala.reactor.is_pid_auto());
        assert_eq!(sala.reactor.pid_setpoint_k(), 330.0);
        assert_eq!(sala.users[0].last_control.as_deref(), Some("SetPidMode"));

        // comando seteo parametros PID
        let cmd_params = CommandPayload::SetPidParams {
            kp: 3.5,
            ti: 60.0,
            td: 5.0,
            client_seq: 3,
        };
        assert!(sala.apply_command(Some("alumno"), cmd_params).is_ok());
        assert_eq!(sala.reactor.pid_params(), (3.5, 60.0, 5.0));
        assert_eq!(sala.users[0].last_control.as_deref(), Some("SetPidParams"));

        let cmd_feed = CommandPayload::SetFeed {
            f: 0.02,
            ca0: 1500.0,
            cb0: 1200.0,
            t0: 305.0,
            client_seq: 4,
        };
        assert!(sala.apply_command(Some("alumno"), cmd_feed).is_ok());
        let inp = sala.reactor.inputs();
        assert_eq!(inp.f, 0.02);
        assert_eq!(inp.ca0, 1500.0);
        assert_eq!(inp.cb0, 1200.0);
        assert_eq!(inp.t0, 305.0);
        assert_eq!(sala.users[0].last_control.as_deref(), Some("SetFeed"));
    }

    #[test]
    fn test_reject_invalid_commands_without_mutating_state() {
        let req = make_req(ReactorType::Cstr, 888);
        let mut sala = Sala::new("sala".to_string(), req);

        // estado inicial
        let initial_opening = sala.reactor.valve_opening_percent();
        let initial_sp = sala.reactor.pid_setpoint_k();
        let initial_pid_params = sala.reactor.pid_params();
        let initial_inputs = *sala.reactor.inputs();

        // valvula fuera de rango (> 100 o < 0)
        let err1 = sala.apply_command(
            None,
            CommandPayload::SetValveManual {
                opening_pct: 120.0,
                client_seq: 1,
            },
        );
        assert!(err1.is_err());
        assert_eq!(sala.reactor.valve_opening_percent(), initial_opening);

        let err2 = sala.apply_command(
            None,
            CommandPayload::SetValveManual {
                opening_pct: -10.0,
                client_seq: 2,
            },
        );
        assert!(err2.is_err());
        assert_eq!(sala.reactor.valve_opening_percent(), initial_opening);

        // setpoint invalido (<= 0 o infinito)
        let err3 = sala.apply_command(
            None,
            CommandPayload::SetPidMode {
                auto: true,
                setpoint_k: -50.0,
                client_seq: 3,
            },
        );
        assert!(err3.is_err());
        assert_eq!(sala.reactor.pid_setpoint_k(), initial_sp);

        // parametros PID invalidos (kp <= 0, ti <= 0, td < 0)
        let err4 = sala.apply_command(
            None,
            CommandPayload::SetPidParams {
                kp: -1.0,
                ti: 50.0,
                td: 0.0,
                client_seq: 4,
            },
        );
        assert!(err4.is_err());
        assert_eq!(sala.reactor.pid_params(), initial_pid_params);

        let err5 = sala.apply_command(
            None,
            CommandPayload::SetPidParams {
                kp: 2.0,
                ti: 0.0,
                td: 0.0,
                client_seq: 5,
            },
        );
        assert!(err5.is_err());
        assert_eq!(sala.reactor.pid_params(), initial_pid_params);

        // alimentacion invalida (f < 0 o t0 <= 0)
        let err6 = sala.apply_command(
            None,
            CommandPayload::SetFeed {
                f: -0.05,
                ca0: 1000.0,
                cb0: 1000.0,
                t0: 300.0,
                client_seq: 6,
            },
        );
        assert!(err6.is_err());
        assert_eq!(sala.reactor.inputs().f, initial_inputs.f);

        let err7 = sala.apply_command(
            None,
            CommandPayload::SetFeed {
                f: 0.01,
                ca0: 1000.0,
                cb0: 1000.0,
                t0: -300.0,
                client_seq: 7,
            },
        );
        assert!(err7.is_err());
        assert_eq!(sala.reactor.inputs().t0, initial_inputs.t0);
    }

    #[test]
    fn test_batch_operations_machine_and_rejections() {
        let req = make_req(ReactorType::Batch, 321);
        let mut sala = Sala::new("sala-batch-ops".to_string(), req);
        sala.join(make_join("quimico", Role::Student));

        assert_eq!(sala.reactor.current_batch_phase(), Some(BatchPhase::Idle));

        // transicion invalida desde Idle -> intentar StartReaction debe fallar
        let err_start = sala.apply_batch_op(
            Some("quimico"),
            BatchOpRequest {
                op: BatchOpDto::StartReaction,
                client_seq: 1,
            },
        );
        assert!(err_start.is_err());
        assert_eq!(sala.reactor.current_batch_phase(), Some(BatchPhase::Idle));

        // transicion valida: Idle -> Charge -> Charging
        let res_charge = sala.apply_batch_op(
            Some("quimico"),
            BatchOpRequest {
                op: BatchOpDto::Charge,
                client_seq: 2,
            },
        );
        assert_eq!(res_charge.unwrap(), BatchPhaseDto::Charging);
        assert_eq!(
            sala.reactor.current_batch_phase(),
            Some(BatchPhase::Charging)
        );
        assert_eq!(sala.users[0].last_control.as_deref(), Some("BatchOp"));

        // Charging -> StartReaction -> Reacting
        let res_react = sala.apply_batch_op(
            Some("quimico"),
            BatchOpRequest {
                op: BatchOpDto::StartReaction,
                client_seq: 3,
            },
        );
        assert_eq!(res_react.unwrap(), BatchPhaseDto::Reacting);
        assert_eq!(
            sala.reactor.current_batch_phase(),
            Some(BatchPhase::Reacting)
        );

        // Reacting -> Drain -> Draining
        let res_drain = sala.apply_batch_op(
            Some("quimico"),
            BatchOpRequest {
                op: BatchOpDto::Drain,
                client_seq: 4,
            },
        );
        assert_eq!(res_drain.unwrap(), BatchPhaseDto::Draining);
        assert_eq!(
            sala.reactor.current_batch_phase(),
            Some(BatchPhase::Draining)
        );

        // Draining -> Charge recarga reactivos frescos (CA0, CB0, T0)
        let res_recharge = sala.apply_batch_op(
            Some("quimico"),
            BatchOpRequest {
                op: BatchOpDto::Charge,
                client_seq: 5,
            },
        );
        assert_eq!(res_recharge.unwrap(), BatchPhaseDto::Charging);
        assert_eq!(sala.reactor.ca_concentration(), sala.reactor.inputs().ca0);

        // CSTR no debe aceptar BatchOp
        let cstr_req = make_req(ReactorType::Cstr, 111);
        let mut sala_cstr = Sala::new("sala-cstr".to_string(), cstr_req);
        let err_cstr = sala_cstr.apply_batch_op(
            None,
            BatchOpRequest {
                op: BatchOpDto::Charge,
                client_seq: 1,
            },
        );
        assert!(err_cstr.is_err());
    }

    #[test]
    fn test_telemetry_since_recent_samples_and_snapshot_fallback() {
        let req = make_req(ReactorType::Cstr, 123);
        let mut sala = Sala::new("sala".to_string(), req);
        sala.speed = SimSpeed::X5;
        sala.tick();

        // consulta normal desde seq_id 0
        let res1 = sala.telemetry_since(0, 1);
        assert_eq!(res1.samples.len(), 5);
        assert!(res1.snapshot.is_none());
        assert_eq!(res1.epoch, 1);

        // consulta desde seq_id 5
        let res2 = sala.telemetry_since(5, 1);
        assert!(res2.samples.is_empty());
        assert!(res2.snapshot.is_none());

        // consulta con epoch invalida
        let res3 = sala.telemetry_since(5, 99);
        assert!(res3.samples.is_empty());
        assert!(res3.snapshot.is_some());
        assert_eq!(res3.snapshot.unwrap().epoch, 1);
    }

    #[test]
    fn test_rewind_increments_epoch_and_syncs_history() {
        let req = make_req(ReactorType::Cstr, 456);
        let mut sala = Sala::new("sala".to_string(), req);
        sala.speed = SimSpeed::X50;
        sala.tick();
        assert_eq!(sala.log.current_epoch(), 1);
        assert_eq!(sala.log.len(), 50);

        let restored_t = sala.rewind_to(2.0);
        assert!(restored_t <= 2.0);
        assert_eq!(sala.log.current_epoch(), 2);
        assert_eq!(sala.rewound_to_sim_time_s, Some(restored_t));
        assert!(sala.log.len() < 50);

        let res = sala.telemetry_since(20, 1);
        assert!(res.snapshot.is_some());
        assert_eq!(res.epoch, 2);
    }

    #[test]
    fn test_export_csv_output() {
        let req = make_req(ReactorType::Cstr, 789);
        let mut sala = Sala::new("sala".to_string(), req);
        sala.speed = SimSpeed::X1;
        sala.tick();

        let csv = sala.export_csv();
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("seq_id,epoch,sim_time_s"));
        assert!(lines[1].starts_with("1,1,0.1,"));
    }

    #[test]
    fn test_room_events_lifo_and_capacity_limit() {
        let req = make_req(ReactorType::Cstr, 123);
        let mut sala = Sala::new("sala-events".to_string(), req);

        sala.join(make_join("Docente1", Role::Teacher));
        assert_eq!(sala.events.len(), 1);
        assert_eq!(sala.events[0].user_name, "Docente1");
        assert_eq!(sala.events[0].role, Role::Teacher);
        assert!(sala.events[0].description.contains("ingresó a la sala"));

        sala.apply_command(
            Some("Docente1"),
            CommandPayload::SetValveManual {
                opening_pct: 60.0,
                client_seq: 1,
            },
        )
        .unwrap();
        assert_eq!(sala.events.len(), 2);
        assert_eq!(sala.events[0].event_id, 2);
        assert!(sala.events[0].description.contains("60.0%"));

        for i in 0..60 {
            sala.push_event(Some("Alumno"), Some(Role::Student), format!("accion {}", i));
        }
        assert_eq!(sala.events.len(), MAX_ROOM_EVENTS);
        assert_eq!(sala.events[0].description, "accion 59");
    }

    #[test]
    fn test_batch_phase_restored_on_rewind() {
        let req = make_req(ReactorType::Batch, 777);
        let mut sala = Sala::new("sala".to_string(), req);
        sala.join(make_join("Operador", Role::Student));

        assert_eq!(sala.reactor.current_batch_phase(), Some(BatchPhase::Idle));

        sala.apply_batch_op(
            Some("Operador"),
            BatchOpRequest {
                op: BatchOpDto::Charge,
                client_seq: 1,
            },
        )
        .unwrap();
        assert_eq!(
            sala.reactor.current_batch_phase(),
            Some(BatchPhase::Charging)
        );

        sala.apply_batch_op(
            Some("Operador"),
            BatchOpRequest {
                op: BatchOpDto::StartReaction,
                client_seq: 2,
            },
        )
        .unwrap();
        assert_eq!(
            sala.reactor.current_batch_phase(),
            Some(BatchPhase::Reacting)
        );

        for _ in 0..60 {
            sala.tick();
        }
        assert_eq!(sala.reactor.simulation_time_seconds(), 6.0);

        sala.apply_batch_op(
            Some("Operador"),
            BatchOpRequest {
                op: BatchOpDto::Drain,
                client_seq: 3,
            },
        )
        .unwrap();
        assert_eq!(
            sala.reactor.current_batch_phase(),
            Some(BatchPhase::Draining)
        );

        let restored_t = sala.rewind_to(5.0);
        assert_eq!(restored_t, 5.0);
        assert_eq!(
            sala.reactor.current_batch_phase(),
            Some(BatchPhase::Reacting)
        );

        assert!(
            sala.events[0]
                .description
                .contains("rebobinó la simulación")
        );
    }

    #[test]
    fn test_cstr_demo_servo_and_regulatory_rejection() {
        let mut reactor = RoomReactor::new(ReactorType::Cstr, 42);

        // Tramo 1 / 2: Control Servo SP = 340 K
        reactor.apply_scenario(ScenarioKind::Servo);
        for _ in 0..600 {
            reactor.step();
        }
        let t_servo = reactor.real_temperature_k();
        let xa_servo = (1.0 - reactor.ca_concentration() / reactor.inputs().ca0) * 100.0;
        let valve_servo = reactor.valve_opening_percent();
        assert!(
            (338.5..=341.5).contains(&t_servo),
            "CSTR Servo debe estabilizar cerca de 340 K, obtenido {t_servo:.2} K"
        );
        assert!(
            (55.0..=65.0).contains(&xa_servo),
            "CSTR Servo conversion esperada [55%, 65%], obtenida {xa_servo:.2}%"
        );
        assert!(
            (15.0..=75.0).contains(&valve_servo),
            "CSTR Servo valvula esperada [15%, 75%], obtenida {valve_servo:.2}%"
        );

        // Tramo 3: Control Regulatorio SP = 350 K
        reactor.apply_scenario(ScenarioKind::Regulatory);
        for _ in 0..300 {
            reactor.step();
        }
        let t_reg_pre = reactor.real_temperature_k();
        let xa_reg_pre = (1.0 - reactor.ca_concentration() / reactor.inputs().ca0) * 100.0;
        assert!(
            (348.5..=351.5).contains(&t_reg_pre),
            "CSTR Regulatorio pre-perturbacion debe estabilizar cerca de 350 K, obtenido {t_reg_pre:.2} K"
        );
        assert!(
            (66.0..=74.0).contains(&xa_reg_pre),
            "CSTR Regulatorio conversion esperada [66%, 74%], obtenida {xa_reg_pre:.2}%"
        );

        // Perturbaciones simultaneas en alimentacion y camisa (+2 K en T0 y +1 K en Tj0)
        reactor.apply_perturbation(&PerturbationKind::FeedTempStep { delta_t0_k: 2.0 });
        reactor.apply_perturbation(&PerturbationKind::JacketTempStep { delta_tj0_k: 1.0 });

        let mut max_t = t_reg_pre;
        let mut max_valve = reactor.valve_opening_percent();
        for _ in 0..900 {
            reactor.step();
            max_t = max_t.max(reactor.real_temperature_k());
            max_valve = max_valve.max(reactor.valve_opening_percent());
        }
        let t_reg_post = reactor.real_temperature_k();

        assert!(
            max_t > 351.0 && max_t <= 360.0,
            "Pico termico en Regulatorio fuera de rango: {max_t:.2} K"
        );
        assert!(
            max_valve > 70.0,
            "Valvula debe abrir >70% para rechazar perturbacion, max obtenido {max_valve:.2}%"
        );
        assert!(
            (348.5..=351.5).contains(&t_reg_post),
            "CSTR Regulatorio debe retornar a 350 ± 1.5 K tras perturbaciones, obtenido {t_reg_post:.2} K"
        );
    }

    #[test]
    fn test_batch_demo_initial_conversion_and_reaction() {
        let mut reactor = RoomReactor::new(ReactorType::Batch, 42);
        assert_eq!(reactor.current_batch_phase(), Some(BatchPhase::Idle));
        assert_eq!(reactor.ca_concentration(), 2000.0);
        assert_eq!(reactor.inputs().ca0, 2000.0);

        // Idle -> Charging
        let phase = reactor.apply_batch_op(BatchOp::Charge).unwrap();
        assert_eq!(phase, BatchPhase::Charging);
        for _ in 0..50 {
            reactor.step();
        }
        let xa_charging = (1.0 - reactor.ca_concentration() / reactor.inputs().ca0) * 100.0;
        assert!(
            xa_charging.abs() < 1e-6,
            "Durante Charging conversion debe ser 0.0%, obtenida {xa_charging:.2}%"
        );

        // PID Auto SP = 345 K y StartReaction
        reactor.set_pid_auto(true, 345.0);
        let phase = reactor.apply_batch_op(BatchOp::StartReaction).unwrap();
        assert_eq!(phase, BatchPhase::Reacting);
        for _ in 0..1500 {
            reactor.step();
        }
        let xa_reacting = (1.0 - reactor.ca_concentration() / reactor.inputs().ca0) * 100.0;
        assert!(
            xa_reacting > 80.0,
            "Batch tras 150 s debe superar 80% de conversion, obtenida {xa_reacting:.2}% (T={:.2} K)",
            reactor.real_temperature_k()
        );
    }

    #[test]
    fn test_pfr_demo_axial_hotspot_and_asymmetric_streams() {
        let mut reactor = RoomReactor::new(ReactorType::Pfr, 42);

        // Tramo 1: Servo SP = 340 K
        reactor.apply_scenario(ScenarioKind::Servo);
        for _ in 0..400 {
            reactor.step();
        }
        let t_out_servo = reactor.real_temperature_k();
        assert!(
            (335.0..=345.0).contains(&t_out_servo),
            "PFR Servo salida esperada en [335, 345] K, obtenida {t_out_servo:.2} K"
        );

        // Tramo 2: Reducir caudal total a 5.0 L/s (0.005 m3/s) y +10 K en T0 -> T0 = 318 K
        let t0_servo = reactor.inputs().t0;
        reactor.set_feed(0.005, 2000.0, 2000.0, t0_servo);
        reactor.apply_perturbation(&PerturbationKind::FeedTempStep { delta_t0_k: 10.0 });
        for _ in 0..1200 {
            reactor.step();
        }

        let (_, axial_t_opt) = reactor.axial_profiles();
        let axial_t = axial_t_opt.expect("PFR debe exponer perfil axial de temperatura");
        let t_max = axial_t.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let t0_now = reactor.inputs().t0;
        let xa_pfr = (1.0 - reactor.ca_concentration() / reactor.inputs().ca0) * 100.0;

        assert!(
            t_max - t0_now > 8.0 && t_max > 348.0,
            "PFR debe formar Hot-Spot axial (T_max - T0 > 8 K y T_max > 348 K): T_max={t_max:.2} K, T0={t0_now:.2} K"
        );
        assert!(
            xa_pfr > 80.0,
            "PFR conversion de salida con caudal reducido esperada >80%, obtenida {xa_pfr:.2}%"
        );

        // Tramo 3: Alimentacion asimetrica F = 0.01 m3/s, CA0 = 3000, CB0 = 1000, T0 = t0_now (318 K)
        reactor.set_feed(0.01, 3000.0, 1000.0, t0_now);
        for _ in 0..1500 {
            reactor.step();
        }
        let ca_out = reactor.ca_concentration();
        let cb_out = reactor.cb_concentration();
        assert!(
            ca_out > 1800.0 && cb_out < 250.0,
            "PFR asimetrico debe agotar B (<250) y dejar exceso A (>1800): CA_out={ca_out:.1}, CB_out={cb_out:.1}"
        );
    }

    #[test]
    fn test_telemetry_control_state_syncs_pid_and_feed_while_paused() {
        let mut sala = Sala::new(
            "RX-SYNC".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Cstr,
                seed: 42,
                guest_policy: GuestAccessPolicy::default(),
            },
        );
        sala.speed = SimSpeed::Paused;

        sala.apply_command(
            Some("Creador"),
            CommandPayload::SetFeed {
                f: 0.020,
                ca0: 3000.0,
                cb0: 1000.0,
                t0: 300.0,
                client_seq: 1,
            },
        )
        .unwrap();
        sala.apply_command(
            Some("Creador"),
            CommandPayload::SetPidParams {
                kp: 4.5,
                ti: 22.0,
                td: 1.8,
                client_seq: 2,
            },
        )
        .unwrap();
        sala.apply_command(
            Some("Creador"),
            CommandPayload::SetPidMode {
                auto: true,
                setpoint_k: 342.5,
                client_seq: 3,
            },
        )
        .unwrap();
        sala.apply_command(
            Some("Creador"),
            CommandPayload::SetValveManual {
                opening_pct: 73.0,
                client_seq: 4,
            },
        )
        .unwrap();

        let resp = sala.telemetry_since(0, 1);
        assert!(resp.samples.is_empty());
        assert!(resp.snapshot.is_none());
        let ctrl = resp
            .control_state
            .expect("control_state debe estar presente");
        assert!(!ctrl.pid_auto);
        assert!((ctrl.pid_sp_k - 342.5).abs() < 1e-9);
        assert!((ctrl.valve_cmd_pct - 73.0).abs() < 1e-9);
        assert_eq!((ctrl.kp, ctrl.ti, ctrl.td), (4.5, 22.0, 1.8));
        assert!((ctrl.flow_a - 0.015).abs() < 1e-9);
        assert!((ctrl.flow_b - 0.005).abs() < 1e-9);
        assert!((ctrl.f - 0.020).abs() < 1e-9);
        assert!((ctrl.ca0 - 3000.0).abs() < 1e-9);
        assert!((ctrl.cb0 - 1000.0).abs() < 1e-9);
    }

    #[test]
    fn test_rewind_to_zero_and_consecutive_rewinds_preserve_seq_continuity() {
        let req = CreateRoomRequest {
            reactor_type: ReactorType::Cstr,
            seed: 42,
            guest_policy: GuestAccessPolicy::default(),
        };
        let mut sala = Sala::new("sala-rewind-seq".to_string(), req);
        sala.speed = SimSpeed::X10;

        for _ in 0..3 {
            sala.tick();
        }
        assert_eq!(sala.log.last_assigned_seq_id(), 30);

        let t1 = sala.rewind_to(1.0);
        assert!((t1 - 1.0).abs() < 1e-9);
        assert_eq!(sala.log.current_epoch(), 2);
        sala.tick();
        assert_eq!(sala.log.last_assigned_seq_id(), 40);

        let t0 = sala.rewind_to(0.0);
        assert!((t0 - 0.0).abs() < 1e-9);
        assert_eq!(sala.log.current_epoch(), 3);
        let snap = sala.snapshot();
        assert_eq!(snap.latest_seq_id, 40);

        sala.tick();
        let resp = sala.telemetry_since(snap.latest_seq_id, snap.epoch);
        assert!(resp.snapshot.is_none());
        assert_eq!(resp.samples.len(), 10);
        assert_eq!(resp.samples[0].seq_id, 41);
        assert!((resp.samples[9].sim_time_s - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_rewind_to_future_is_noop_for_epoch_and_events() {
        let req = CreateRoomRequest {
            reactor_type: ReactorType::Cstr,
            seed: 42,
            guest_policy: GuestAccessPolicy::default(),
        };
        let mut sala = Sala::new("sala-future".to_string(), req);
        sala.speed = SimSpeed::X10;
        sala.tick();

        let epoch_before = sala.log.current_epoch();
        let events_before = sala.events.len();
        let restored = sala.rewind_to(5.0);

        assert!((restored - 1.0).abs() < 1e-9);
        assert_eq!(sala.log.current_epoch(), epoch_before);
        assert_eq!(sala.events.len(), events_before);
    }

    #[test]
    fn test_creator_always_editor_and_viewer_only_policy_enforced() {
        let mut sala = Sala::new(
            "RX-9001".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Batch,
                seed: 42,
                guest_policy: GuestAccessPolicy::ViewerOnly,
            },
        );
        let token = sala.creator_token.clone();

        // El creador entra siempre como Editor aunque pidiera Viewer
        let creator_join = sala.join(JoinRoomRequest {
            user_name: "Operador 1".to_string(),
            role: Role::Teacher,
            access_mode: AccessMode::Viewer,
            creator_token: Some(token),
        });
        assert_eq!(creator_join.assigned_access, AccessMode::Editor);
        assert_eq!(creator_join.assigned_user_name, "Operador 1");

        // Invitado en sala ViewerOnly pide Editor, pero recibe Viewer y su nombre se desambigua si coincide con el creador
        let guest_join = sala.join(JoinRoomRequest {
            user_name: "Operador 1".to_string(),
            role: Role::Student,
            access_mode: AccessMode::Editor,
            creator_token: None,
        });
        assert_eq!(guest_join.assigned_access, AccessMode::Viewer);
        assert_eq!(guest_join.assigned_user_name, "Operador 1 (2)");

        let events_before = sala.events.len();
        let initial_speed = sala.speed;

        // Todos los comandos deben rechazarse con FORBIDDEN para el visualizador
        let err_speed = sala.apply_command(
            Some("Operador 1 (2)"),
            CommandPayload::SetSimSpeed {
                speed: SimSpeed::X10,
            },
        );
        assert!(err_speed.unwrap_err().starts_with("FORBIDDEN:"));
        assert_eq!(sala.speed, initial_speed);

        let err_rewind = sala.apply_command(
            Some("Operador 1 (2)"),
            CommandPayload::Rewind {
                target_sim_time_s: 0.0,
            },
        );
        assert!(err_rewind.unwrap_err().starts_with("FORBIDDEN:"));

        let err_batch = sala.apply_batch_op(
            Some("Operador 1 (2)"),
            BatchOpRequest {
                op: BatchOpDto::Charge,
                client_seq: 1,
            },
        );
        assert!(err_batch.unwrap_err().starts_with("FORBIDDEN:"));
        assert_eq!(sala.events.len(), events_before);

        // El creador sí puede operar
        assert!(
            sala.apply_batch_op(
                Some("Operador 1"),
                BatchOpRequest {
                    op: BatchOpDto::Charge,
                    client_seq: 2,
                },
            )
            .is_ok()
        );
    }

    #[test]
    fn test_editor_or_viewer_policy_allows_both_guest_modes() {
        let mut sala = Sala::new(
            "RX-9002".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Cstr,
                seed: 7,
                guest_policy: GuestAccessPolicy::EditorOrViewer,
            },
        );

        let viewer_join = sala.join(JoinRoomRequest {
            user_name: "InvitadoVisor".to_string(),
            role: Role::Student,
            access_mode: AccessMode::Viewer,
            creator_token: None,
        });
        assert_eq!(viewer_join.assigned_access, AccessMode::Viewer);

        let editor_join = sala.join(JoinRoomRequest {
            user_name: "InvitadoEditor".to_string(),
            role: Role::Student,
            access_mode: AccessMode::Editor,
            creator_token: None,
        });
        assert_eq!(editor_join.assigned_access, AccessMode::Editor);

        let initial_sp = sala.reactor.pid_setpoint_k();
        let err_viewer = sala.apply_command(
            Some("InvitadoVisor"),
            CommandPayload::SetPidMode {
                auto: true,
                setpoint_k: 345.0,
                client_seq: 1,
            },
        );
        assert!(err_viewer.unwrap_err().starts_with("FORBIDDEN:"));
        assert_eq!(sala.reactor.pid_setpoint_k(), initial_sp);

        assert!(
            sala.apply_command(
                Some("InvitadoEditor"),
                CommandPayload::SetPidMode {
                    auto: true,
                    setpoint_k: 345.0,
                    client_seq: 2,
                },
            )
            .is_ok()
        );
        assert_eq!(sala.reactor.pid_setpoint_k(), 345.0);
    }

    #[test]
    fn test_leave_removes_user_immediately_and_is_idempotent() {
        let mut sala = Sala::new(
            "RX-9003".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Cstr,
                seed: 12,
                guest_policy: GuestAccessPolicy::EditorOrViewer,
            },
        );

        sala.join(JoinRoomRequest {
            user_name: "Ana".to_string(),
            role: Role::Student,
            access_mode: AccessMode::Editor,
            creator_token: None,
        });
        sala.join(JoinRoomRequest {
            user_name: "Beto".to_string(),
            role: Role::Teacher,
            access_mode: AccessMode::Editor,
            creator_token: None,
        });
        assert_eq!(sala.users.len(), 2);

        assert!(sala.leave("Ana"));
        assert_eq!(sala.users.len(), 1);
        assert_eq!(sala.users[0].user_name, "Beto");
        assert!(
            sala.events
                .front()
                .is_some_and(|e| e.user_name == "Ana" && e.description == "salió de la sala")
        );

        let event_count = sala.events.len();
        assert!(!sala.leave("Ana"));
        assert_eq!(sala.events.len(), event_count);
    }

    #[test]
    fn test_presence_clock_prunes_inactive_users_only() {
        let mut sala = Sala::new(
            "RX-9004".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Cstr,
                seed: 13,
                guest_policy: GuestAccessPolicy::EditorOrViewer,
            },
        );

        sala.join(JoinRoomRequest {
            user_name: "Activo".to_string(),
            role: Role::Student,
            access_mode: AccessMode::Editor,
            creator_token: None,
        });
        sala.join(JoinRoomRequest {
            user_name: "Inactivo".to_string(),
            role: Role::Student,
            access_mode: AccessMode::Viewer,
            creator_token: None,
        });

        for _ in 0..2 {
            sala.touch_user("Activo");
            let removed = sala.advance_presence_clock(2);
            assert!(removed.is_empty());
        }

        sala.touch_user("Activo");
        let removed = sala.advance_presence_clock(2);
        assert_eq!(removed, vec!["Inactivo".to_string()]);
        assert_eq!(sala.users.len(), 1);
        assert_eq!(sala.users[0].user_name, "Activo");
    }
}
