use crate::instrumentation::{Pcg32, Sensor, Valve};
use crate::model::{BatchModel, CstrModel, PfrModel, ReactorParams};
use crate::pid::{ControlMode, PidConfig, PidError};
use crate::scenarios::{Escenario, Perturbacion, TipoEscenario};
use crate::sim::RoomSimulator;
use crate::types::{
    BatchOp, BatchPhase, Inputs, InvalidBatchTransition, PFR_CELLS, PfrState, ReactorKind, State,
};

const DEFAULT_DT_S: f64 = 0.1;
const DEFAULT_TOL: f64 = 1e-4;

#[derive(Debug, Clone, PartialEq)]
pub struct Lectura {
    pub t_sim: f64,
    pub ca: f64,
    pub cb: f64,
    pub t_real: f64,
    pub t_medida: f64,
    pub tj: f64,
    pub valvula: f64,
    pub consigna: f64,
    pub rigidez: bool,
    pub fase_lote: Option<BatchPhase>,
    pub perfil_axial: Option<([f64; PFR_CELLS], [f64; PFR_CELLS])>,
}

pub enum SalaSim {
    Cstr(RoomSimulator<State, CstrModel>),
    Batch {
        sim: RoomSimulator<State, BatchModel>,
        fase: BatchPhase,
    },
    Pfr(Box<RoomSimulator<PfrState, PfrModel>>),
}

impl SalaSim {
    #[must_use]
    pub fn nueva(kind: ReactorKind, semilla: u64) -> Self {
        let initial_state = State::new(1000.0, 1000.0, 310.0, 300.0);
        let inputs = ReactorParams::default_reference_inputs();
        let valve = Valve::new(5.0, 0.0, 0.01, 50.0);
        let sensor = Sensor::new(2.0, 5, 0.3, Pcg32::new(semilla, 1), initial_state.t);
        let pid_config = PidConfig::new(2.0, 50.0, 0.0);
        let pid_sp = 310.0;

        match kind {
            ReactorKind::Cstr => {
                let sim = RoomSimulator::new(
                    ReactorKind::Cstr,
                    CstrModel::with_reference_params(),
                    initial_state,
                    inputs,
                    valve,
                    sensor,
                    pid_config,
                    pid_sp,
                    |s: &State| s.t,
                    DEFAULT_DT_S,
                    DEFAULT_TOL,
                );
                Self::Cstr(sim)
            }
            ReactorKind::Batch => {
                let mut batch_inputs = inputs;
                batch_inputs.f = 0.0;
                let sim = RoomSimulator::new(
                    ReactorKind::Batch,
                    BatchModel::with_reference_params(),
                    initial_state,
                    batch_inputs,
                    valve,
                    sensor,
                    pid_config,
                    pid_sp,
                    |s: &State| s.t,
                    DEFAULT_DT_S,
                    DEFAULT_TOL,
                );
                Self::Batch {
                    sim,
                    fase: BatchPhase::Idle,
                }
            }
            ReactorKind::Pfr => {
                let pfr_initial = PfrState::uniform(initial_state);
                let sim = RoomSimulator::new(
                    ReactorKind::Pfr,
                    PfrModel::with_reference_params(),
                    pfr_initial,
                    inputs,
                    valve,
                    sensor,
                    pid_config,
                    pid_sp,
                    |s: &PfrState| s.cells[PFR_CELLS - 1].t,
                    DEFAULT_DT_S,
                    DEFAULT_TOL,
                );
                Self::Pfr(Box::new(sim))
            }
        }
    }

    pub fn step(&mut self) {
        match self {
            Self::Cstr(sim) => {
                sim.step();
            }
            Self::Batch { sim, fase } => match fase {
                BatchPhase::Reacting => {
                    sim.step();
                }
                BatchPhase::Charging => {
                    let u = *sim.inputs();
                    let tj_actual = sim.state().tj;
                    sim.set_state(State::new(u.ca0, u.cb0, u.t0, tj_actual));
                }
                BatchPhase::Draining | BatchPhase::Idle => {}
            },
            Self::Pfr(sim) => {
                sim.step();
            }
        }
    }

    #[must_use]
    pub fn lectura(&self) -> Lectura {
        match self {
            Self::Cstr(sim) => {
                let st = sim.state();
                Lectura {
                    t_sim: sim.sim_time_s(),
                    ca: st.ca,
                    cb: st.cb,
                    t_real: sim.t_real(),
                    t_medida: sim.t_measured(),
                    tj: st.tj,
                    valvula: sim.valve_cmd_pct(),
                    consigna: sim.pid_setpoint(),
                    rigidez: sim.stiffness_warning(),
                    fase_lote: None,
                    perfil_axial: None,
                }
            }
            Self::Batch { sim, fase } => {
                let st = sim.state();
                Lectura {
                    t_sim: sim.sim_time_s(),
                    ca: st.ca,
                    cb: st.cb,
                    t_real: sim.t_real(),
                    t_medida: sim.t_measured(),
                    tj: st.tj,
                    valvula: sim.valve_cmd_pct(),
                    consigna: sim.pid_setpoint(),
                    rigidez: sim.stiffness_warning(),
                    fase_lote: Some(*fase),
                    perfil_axial: None,
                }
            }
            Self::Pfr(sim) => {
                let cells = &sim.state().cells;
                let last = &cells[PFR_CELLS - 1];
                let mut axial_ca = [0.0; PFR_CELLS];
                let mut axial_t = [0.0; PFR_CELLS];
                for (i, cell) in cells.iter().enumerate() {
                    axial_ca[i] = cell.ca;
                    axial_t[i] = cell.t;
                }
                Lectura {
                    t_sim: sim.sim_time_s(),
                    ca: last.ca,
                    cb: last.cb,
                    t_real: sim.t_real(),
                    t_medida: sim.t_measured(),
                    tj: last.tj,
                    valvula: sim.valve_cmd_pct(),
                    consigna: sim.pid_setpoint(),
                    rigidez: sim.stiffness_warning(),
                    fase_lote: None,
                    perfil_axial: Some((axial_ca, axial_t)),
                }
            }
        }
    }

    pub fn aplicar_escenario(&mut self, tipo: TipoEscenario) {
        let esc = match tipo {
            TipoEscenario::Arranque => Escenario::arranque(),
            TipoEscenario::Servo => Escenario::servo(),
            TipoEscenario::Regulatorio => Escenario::regulatorio(),
        };

        match self {
            Self::Cstr(sim) => {
                sim.reset_to_scenario(
                    esc.estado_inicial,
                    esc.entradas_base,
                    esc.modo_automatico_inicial,
                    esc.consigna_inicial,
                    esc.kp,
                    esc.ti,
                    esc.td,
                );
            }
            Self::Batch { sim, fase } => {
                let mut entradas = esc.entradas_base;
                entradas.f = 0.0;
                let st_ini = if tipo == TipoEscenario::Arranque {
                    State::new(
                        entradas.ca0,
                        entradas.cb0,
                        esc.estado_inicial.t,
                        esc.estado_inicial.tj,
                    )
                } else {
                    esc.estado_inicial
                };
                sim.reset_to_scenario(
                    st_ini,
                    entradas,
                    esc.modo_automatico_inicial,
                    esc.consigna_inicial,
                    esc.kp,
                    esc.ti,
                    esc.td,
                );
                *fase = BatchPhase::Reacting;
            }
            Self::Pfr(sim) => {
                sim.reset_to_scenario(
                    PfrState::uniform(esc.estado_inicial),
                    esc.entradas_base,
                    esc.modo_automatico_inicial,
                    esc.consigna_inicial,
                    esc.kp,
                    esc.ti,
                    esc.td,
                );
            }
        }
    }

    pub fn aplicar_perturbacion(&mut self, pert: &Perturbacion) {
        match self {
            Self::Cstr(sim) => pert.aplicar(sim.inputs_mut()),
            Self::Batch { sim, .. } => {
                pert.aplicar(sim.inputs_mut());
                sim.inputs_mut().f = 0.0;
            }
            Self::Pfr(sim) => pert.aplicar(sim.inputs_mut()),
        }
    }

    pub fn operar_lote(&mut self, op: BatchOp) -> Result<BatchPhase, InvalidBatchTransition> {
        match self {
            Self::Batch { sim, fase } => {
                let nueva_fase = fase.apply_op(op)?;
                if nueva_fase == BatchPhase::Charging {
                    let u = *sim.inputs();
                    let tj = sim.state().tj;
                    sim.set_state(State::new(u.ca0, u.cb0, u.t0, tj));
                }
                *fase = nueva_fase;
                Ok(nueva_fase)
            }
            _ => Err(InvalidBatchTransition {
                current: BatchPhase::Idle,
                op,
            }),
        }
    }

    pub fn rewind_to(&mut self, target_s: f64) -> (u64, f64) {
        match self {
            Self::Cstr(sim) => sim.rewind_to(target_s),
            Self::Batch { sim, .. } => sim.rewind_to(target_s),
            Self::Pfr(sim) => sim.rewind_to(target_s),
        }
    }

    #[must_use]
    pub fn kind(&self) -> ReactorKind {
        match self {
            Self::Cstr(_) => ReactorKind::Cstr,
            Self::Batch { .. } => ReactorKind::Batch,
            Self::Pfr(_) => ReactorKind::Pfr,
        }
    }

    #[must_use]
    pub fn epoch(&self) -> u64 {
        match self {
            Self::Cstr(sim) => sim.epoch(),
            Self::Batch { sim, .. } => sim.epoch(),
            Self::Pfr(sim) => sim.epoch(),
        }
    }

    #[must_use]
    pub fn inputs(&self) -> &Inputs {
        match self {
            Self::Cstr(sim) => sim.inputs(),
            Self::Batch { sim, .. } => sim.inputs(),
            Self::Pfr(sim) => sim.inputs(),
        }
    }

    #[must_use]
    pub fn pid_params(&self) -> (f64, f64, f64) {
        let cfg = match self {
            Self::Cstr(sim) => sim.pid().config(),
            Self::Batch { sim, .. } => sim.pid().config(),
            Self::Pfr(sim) => sim.pid().config(),
        };
        (cfg.kp, cfg.ti, cfg.td)
    }

    #[must_use]
    pub fn is_pid_auto(&self) -> bool {
        let mode = match self {
            Self::Cstr(sim) => sim.pid().mode(),
            Self::Batch { sim, .. } => sim.pid().mode(),
            Self::Pfr(sim) => sim.pid().mode(),
        };
        mode == ControlMode::Auto
    }

    #[must_use]
    pub fn pid_setpoint_k(&self) -> f64 {
        match self {
            Self::Cstr(sim) => sim.pid_setpoint(),
            Self::Batch { sim, .. } => sim.pid_setpoint(),
            Self::Pfr(sim) => sim.pid_setpoint(),
        }
    }

    pub fn set_pid_params(&mut self, kp: f64, ti: f64, td: f64) -> Result<(), PidError> {
        match self {
            Self::Cstr(sim) => sim.set_pid_params(kp, ti, td),
            Self::Batch { sim, .. } => sim.set_pid_params(kp, ti, td),
            Self::Pfr(sim) => sim.set_pid_params(kp, ti, td),
        }
    }

    pub fn set_pid_auto(&mut self, auto: bool, setpoint_k: f64) {
        match self {
            Self::Cstr(sim) => sim.set_pid_auto(auto, setpoint_k),
            Self::Batch { sim, .. } => sim.set_pid_auto(auto, setpoint_k),
            Self::Pfr(sim) => sim.set_pid_auto(auto, setpoint_k),
        }
    }

    pub fn set_valve_manual(&mut self, opening_pct: f64) {
        match self {
            Self::Cstr(sim) => sim.set_valve_manual(opening_pct),
            Self::Batch { sim, .. } => sim.set_valve_manual(opening_pct),
            Self::Pfr(sim) => sim.set_valve_manual(opening_pct),
        }
    }

    pub fn set_feed(&mut self, f: f64, ca0: f64, cb0: f64, t0: f64) {
        match self {
            Self::Cstr(sim) => sim.set_feed(f, ca0, cb0, t0),
            Self::Batch { sim, .. } => sim.set_feed(0.0, ca0, cb0, t0),
            Self::Pfr(sim) => sim.set_feed(f, ca0, cb0, t0),
        }
    }

    pub fn set_jacket_inlet_temp(&mut self, tj0: f64) {
        match self {
            Self::Cstr(sim) => sim.set_jacket_inlet_temp(tj0),
            Self::Batch { sim, .. } => sim.set_jacket_inlet_temp(tj0),
            Self::Pfr(sim) => sim.set_jacket_inlet_temp(tj0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewind_batch_is_bit_exact_deterministic() {
        let mut sala = SalaSim::nueva(ReactorKind::Batch, 2026);
        assert_eq!(sala.operar_lote(BatchOp::Charge), Ok(BatchPhase::Charging));
        assert_eq!(
            sala.operar_lote(BatchOp::StartReaction),
            Ok(BatchPhase::Reacting)
        );

        let mut original = Vec::new();
        for _ in 0..250 {
            sala.step();
            let l = sala.lectura();
            original.push((l.t_medida.to_bits(), l.t_real.to_bits(), l.ca.to_bits()));
        }

        let (epoch, restored) = sala.rewind_to(10.0);
        assert_eq!(epoch, 1);
        assert_eq!(restored, 10.0);

        let mut replay = Vec::new();
        for _ in 0..150 {
            sala.step();
            let l = sala.lectura();
            replay.push((l.t_medida.to_bits(), l.t_real.to_bits(), l.ca.to_bits()));
        }

        assert_eq!(replay, original[100..250]);
    }

    #[test]
    fn rewind_pfr_is_bit_exact_deterministic() {
        let mut sala = SalaSim::nueva(ReactorKind::Pfr, 9001);
        let mut original = Vec::new();
        for _ in 0..200 {
            sala.step();
            let l = sala.lectura();
            let (axial_ca, axial_t) = l.perfil_axial.expect("PFR debe retornar perfil axial");
            original.push((
                l.t_medida.to_bits(),
                l.t_real.to_bits(),
                axial_ca[10].to_bits(),
                axial_t[10].to_bits(),
            ));
        }

        let (epoch, restored) = sala.rewind_to(5.0);
        assert_eq!(epoch, 1);
        assert_eq!(restored, 5.0);

        let mut replay = Vec::new();
        for _ in 0..150 {
            sala.step();
            let l = sala.lectura();
            let (axial_ca, axial_t) = l.perfil_axial.expect("PFR debe retornar perfil axial");
            replay.push((
                l.t_medida.to_bits(),
                l.t_real.to_bits(),
                axial_ca[10].to_bits(),
                axial_t[10].to_bits(),
            ));
        }

        assert_eq!(replay, original[50..200]);
    }

    #[test]
    fn sala_sim_aplica_escenarios_y_perturbaciones() {
        let mut sala = SalaSim::nueva(ReactorKind::Cstr, 7);
        sala.aplicar_escenario(TipoEscenario::Regulatorio);
        assert!(sala.is_pid_auto());
        assert_eq!(sala.pid_setpoint_k(), 350.0);

        let t0_antes = sala.inputs().t0;
        sala.aplicar_perturbacion(&Perturbacion::TemperaturaAlimentacion { delta_k: 10.0 });
        assert_eq!(sala.inputs().t0, t0_antes + 10.0);
    }
}
