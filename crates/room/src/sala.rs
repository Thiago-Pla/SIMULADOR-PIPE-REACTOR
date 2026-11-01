//! Modulo de gestion y estado de sala para el simulador.

use common::protocol::dto::{
    ActiveUserDto, BatchPhaseDto, CreateRoomRequest, JoinRoomRequest, JoinRoomResponse,
    ReactorType, RoomSnapshot, SimSpeed, TelemetrySample,
};
use simulator_core::instrumentation::{Pcg32, Sensor, Valve};
use simulator_core::model::{BatchModel, CstrModel, PfrModel, ReactorParams};
use simulator_core::pid::{ControlMode, PidConfig};
use simulator_core::sim::RoomSimulator;
use simulator_core::telemetry::{TelemetryData, TelemetryLog};
use simulator_core::types::{BatchPhase, Inputs, PFR_CELLS, PfrState, ReactorKind, State};

pub const DEFAULT_TELEMETRY_CAPACITY: usize = 10_000;

/// Reactor activo de la sala: tiene el reactor correspondiente a lo elegido.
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
    /// Construye el simulador correspondiente al tipo de reactor solicitado.
    pub fn new(reactor_type: ReactorType, random_seed: u64) -> Self {
        match reactor_type {
            ReactorType::Cstr => {
                let initial_state = State::new(1000.0, 1000.0, 310.0, 300.0);
                let reference_inputs = ReactorParams::default_reference_inputs();
                let cooling_valve = Valve::new(5.0, 0.0, 0.01, 50.0);
                let temperature_sensor =
                    Sensor::new(2.0, 5, 0.3, Pcg32::new(random_seed, 1), initial_state.t);
                let pid_config = PidConfig::new(2.0, 50.0, 0.0);
                let initial_setpoint_k = 310.0;
                let time_step_dt = 0.1;
                let error_tolerance = 1e-4;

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
                let initial_state = State::new(1000.0, 1000.0, 310.0, 300.0);
                let mut batch_inputs = ReactorParams::default_reference_inputs();
                // En un reactor por lotes (Batch), el caudal continuo de entrada es cero
                batch_inputs.f = 0.0;

                let cooling_valve = Valve::new(5.0, 0.0, 0.01, 50.0);
                let temperature_sensor =
                    Sensor::new(2.0, 5, 0.3, Pcg32::new(random_seed, 1), initial_state.t);
                let pid_config = PidConfig::new(2.0, 50.0, 0.0);
                let initial_setpoint_k = 310.0;
                let time_step_dt = 0.1;
                let error_tolerance = 1e-4;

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
                let initial_cell_state = State::new(1000.0, 1000.0, 310.0, 300.0);
                let pfr_initial_state = PfrState::uniform(initial_cell_state);
                let reference_inputs = ReactorParams::default_reference_inputs();
                let cooling_valve = Valve::new(5.0, 0.0, 0.01, 50.0);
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
                    ReactorKind::Pfr,
                    PfrModel::with_reference_params(),
                    pfr_initial_state,
                    reference_inputs,
                    cooling_valve,
                    temperature_sensor,
                    pid_config,
                    initial_setpoint_k,
                    // En el reactor tubular, el sensor mide la temperatura en la última celda de salida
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
}

fn to_batch_phase_dto(phase: BatchPhase) -> BatchPhaseDto {
    match phase {
        BatchPhase::Idle => BatchPhaseDto::Idle,
        BatchPhase::Charging => BatchPhaseDto::Charging,
        BatchPhase::Reacting => BatchPhaseDto::Reacting,
        BatchPhase::Draining => BatchPhaseDto::Draining,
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
    /// Inicializa una nueva sala de simulacion con el  reactor solicitado.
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

    /// Genera una foto completa del estado actual de la sala.
    pub fn snapshot(&self) -> RoomSnapshot {
        let (kp, ti, td) = self.reactor.pid_params();
        let inputs = self.reactor.inputs();
        let (axial_ca, axial_t) = self.reactor.axial_profiles();

        let latest_sample = if let Some(sample) = self.log.latest() {
            TelemetrySample {
                seq_id: sample.seq_id,
                epoch: sample.epoch,
                sim_time_s: sample.t_sim,
                ca: sample.ca,
                cb: sample.cb,
                t_real: sample.temp_real,
                t_measured: sample.temp_medida,
                tj: sample.tj,
                valve_cmd_pct: sample.salida_pid,
                pid_sp: sample.consigna,
                stiffness_warning: sample.rigidez,
                batch_phase: sample.fase_lote.map(to_batch_phase_dto),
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

    /// avanza el reloj de la simulacion dependiendo de la velocidad actual ("SimSpeed").
    pub fn advance_clock(&mut self) -> Vec<TelemetrySample> {
        let steps = steps_for_speed(self.speed);
        let mut samples = Vec::with_capacity(steps);

        for _ in 0..steps {
            self.reactor.step();

            let (axial_ca, axial_t) = self.reactor.axial_profiles();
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
                sim_time_s: log_sample.t_sim,
                ca: log_sample.ca,
                cb: log_sample.cb,
                t_real: log_sample.temp_real,
                t_measured: log_sample.temp_medida,
                tj: log_sample.tj,
                valve_cmd_pct: log_sample.salida_pid,
                pid_sp: log_sample.consigna,
                stiffness_warning: log_sample.rigidez,
                batch_phase: log_sample.fase_lote.map(to_batch_phase_dto),
                axial_ca,
                axial_t,
            });
        }

        samples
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

    #[test]
    fn test_cstr_room_creation() {
        let req = CreateRoomRequest {
            reactor_type: ReactorType::Cstr,
            seed: 42,
        };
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
        let req = CreateRoomRequest {
            reactor_type: ReactorType::Batch,
            seed: 123,
        };
        let sala = Sala::new("sala-batch".to_string(), req);
        assert_eq!(sala.reactor_type, ReactorType::Batch);
        assert_eq!(sala.reactor.current_batch_phase(), Some(BatchPhase::Idle));
    }

    #[test]
    fn test_pfr_room_creation() {
        let req = CreateRoomRequest {
            reactor_type: ReactorType::Pfr,
            seed: 999,
        };
        let sala = Sala::new("sala-pfr".to_string(), req);
        assert_eq!(sala.reactor_type, ReactorType::Pfr);
        assert_eq!(sala.reactor.current_batch_phase(), None);
    }

    #[test]
    fn test_user_join_and_snapshot_generation() {
        let req = CreateRoomRequest {
            reactor_type: ReactorType::Cstr,
            seed: 777,
        };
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
        let join_res = sala.join(JoinRoomRequest {
            user_name: "alumno_1".to_string(),
            role: Role::Student,
        });
        assert_eq!(join_res.snapshot.active_users.len(), 1);
        assert_eq!(join_res.snapshot.active_users[0].user_name, "alumno_1");
        assert_eq!(join_res.snapshot.active_users[0].role, Role::Student);

        // Mismo usuario se vuelve a unir con rol actualizado (no duplica)
        let join_res2 = sala.join(JoinRoomRequest {
            user_name: "alumno_1".to_string(),
            role: Role::Teacher,
        });
        assert_eq!(join_res2.snapshot.active_users.len(), 1);
        assert_eq!(join_res2.snapshot.active_users[0].role, Role::Teacher);

        // Segundo usuario se une
        let join_res3 = sala.join(JoinRoomRequest {
            user_name: "alumno_2".to_string(),
            role: Role::Student,
        });
        assert_eq!(join_res3.snapshot.active_users.len(), 2);
    }

    #[test]
    fn test_tick_advances_simulation_clock_and_samples() {
        let req = CreateRoomRequest {
            reactor_type: ReactorType::Cstr,
            seed: 1234,
        };
        let mut sala = Sala::new("sala-tick".to_string(), req);

        // 1. Con SimSpeed::Paused no debe avanzar el tiempo ni generar muestras
        sala.speed = SimSpeed::Paused;
        let paused_samples = sala.advance_clock();
        assert!(paused_samples.is_empty());
        assert_eq!(sala.reactor.simulation_time_seconds(), 0.0);
        assert_eq!(sala.log.len(), 0);

        // 2. Con SimSpeed::X1 avanza 1 paso (0.1 s) y genera 1 muestra
        sala.speed = SimSpeed::X1;
        let x1_samples = sala.advance_clock();
        assert_eq!(x1_samples.len(), 1);
        assert_eq!(x1_samples[0].seq_id, 1);
        assert!((sala.reactor.simulation_time_seconds() - 0.1).abs() < 1e-9);
        assert_eq!(sala.log.len(), 1);

        // 3. Con SimSpeed::X5 avanza 5 pasos (0.5 s más -> total 0.6 s) y genera 5 muestras
        sala.speed = SimSpeed::X5;
        let x5_samples = sala.advance_clock();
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
        let req = CreateRoomRequest {
            reactor_type: ReactorType::Pfr,
            seed: 4321,
        };
        let mut sala = Sala::new("sala-pfr-tick".to_string(), req);
        sala.speed = SimSpeed::X1;

        let samples = sala.advance_clock();
        assert_eq!(samples.len(), 1);
        let sample = &samples[0];
        assert!(sample.axial_ca.is_some());
        assert!(sample.axial_t.is_some());
        assert_eq!(sample.axial_ca.as_ref().unwrap().len(), PFR_CELLS);
        assert_eq!(sample.axial_t.as_ref().unwrap().len(), PFR_CELLS);
    }
}
