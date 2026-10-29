//! Modulo de gestion y estado de sala para el simulador.

use common::protocol::dto::{ActiveUserDto, CreateRoomRequest, ReactorType, SimSpeed};
use simulator_core::instrumentation::{Pcg32, Sensor, Valve};
use simulator_core::model::{BatchModel, CstrModel, PfrModel, ReactorParams};
use simulator_core::pid::PidConfig;
use simulator_core::sim::RoomSimulator;
use simulator_core::telemetry::TelemetryLog;
use simulator_core::types::{BatchPhase, PFR_CELLS, PfrState, ReactorKind, State};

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
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
