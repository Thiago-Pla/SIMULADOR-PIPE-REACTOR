use crate::traits::{Dynamics, StateVector};
use std::ops::{Add, Mul};

pub const T_MIN_K: f64 = 1.0;
pub const PFR_CELLS: usize = 20;

/// Estado dinámico del CSTR (4 variables de estado)
/// Unidades en Sistema Internacional (SI):
/// - ca, cb: Concentración molar [mol / m^3]
/// - t:  Temperatura interna del reactor [K]
/// - tj: Temperatura del fluido en la camisa de refrigeración [K]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    pub ca: f64,
    pub cb: f64,
    pub t: f64,
    pub tj: f64,
}

impl State {
    #[inline]
    #[must_use]
    pub const fn new(ca: f64, cb: f64, t: f64, tj: f64) -> Self {
        Self { ca, cb, t, tj }
    }
}

impl Add for State {
    type Output = Self;

    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self {
            ca: self.ca + rhs.ca,
            cb: self.cb + rhs.cb,
            t: self.t + rhs.t,
            tj: self.tj + rhs.tj,
        }
    }
}

impl Mul<f64> for State {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: f64) -> Self {
        Self {
            ca: self.ca * rhs,
            cb: self.cb * rhs,
            t: self.t * rhs,
            tj: self.tj * rhs,
        }
    }
}

/// Entradas manipuladas y perturbaciones al reactor
/// Unidades:
/// - f:   Caudal de alimentación [m^3 / s]
/// - ca0: Concentración de entrada de A [mol / m^3]
/// - cb0: Concentración de entrada de B [mol / m^3]
/// - t0:  Temperatura de alimentación [K]
/// - fj:  Caudal de la camisa refrigerante [m^3 / s] (fijado por la válvula)
/// - tj0: Temperatura de entrada del refrigerante [K]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inputs {
    pub f: f64,
    pub ca0: f64,
    pub cb0: f64,
    pub t0: f64,
    pub fj: f64,
    pub tj0: f64,
}

impl Inputs {
    #[inline]
    #[must_use]
    pub const fn new(f: f64, ca0: f64, cb0: f64, t0: f64, fj: f64, tj0: f64) -> Self {
        Self {
            f,
            ca0,
            cb0,
            t0,
            fj,
            tj0,
        }
    }
}

impl StateVector for State {
    #[inline]
    fn add(&self, other: &Self) -> Self {
        Self {
            ca: self.ca + other.ca,
            cb: self.cb + other.cb,
            t: self.t + other.t,
            tj: self.tj + other.tj,
        }
    }

    #[inline]
    fn scale(&self, factor: f64) -> Self {
        Self {
            ca: self.ca * factor,
            cb: self.cb * factor,
            t: self.t * factor,
            tj: self.tj * factor,
        }
    }

    fn norm_inf_diff(&self, other: &Self) -> f64 {
        (self.ca - other.ca)
            .abs()
            .max((self.cb - other.cb).abs())
            .max((self.t - other.t).abs())
            .max((self.tj - other.tj).abs())
    }

    fn clamp_physical(&mut self) {
        self.ca = self.ca.max(0.0);
        self.cb = self.cb.max(0.0);
        self.t = self.t.max(T_MIN_K);
        self.tj = self.tj.max(T_MIN_K);
    }

    fn scaled_error_norm(
        &self,
        other: &Self,
        ref_state: &Self,
        atol_c: f64,
        atol_t: f64,
        rtol: f64,
    ) -> f64 {
        let sc_ca = atol_c + rtol * ref_state.ca.abs().max(self.ca.abs());
        let sc_cb = atol_c + rtol * ref_state.cb.abs().max(self.cb.abs());
        let sc_t = atol_t + rtol * ref_state.t.abs().max(self.t.abs());
        let sc_tj = atol_t + rtol * ref_state.tj.abs().max(self.tj.abs());

        let e_ca = (self.ca - other.ca) / sc_ca;
        let e_cb = (self.cb - other.cb) / sc_cb;
        let e_t = (self.t - other.t) / sc_t;
        let e_tj = (self.tj - other.tj) / sc_tj;

        let sum_sq = e_ca * e_ca + e_cb * e_cb + e_t * e_t + e_tj * e_tj;
        (sum_sq / 4.0).sqrt()
    }

    fn implicit_step<D: Dynamics<Self>>(&self, system: &D, u: &Inputs, h: f64) -> Self {
        crate::sim::adaptive::implicit_euler_state_step(system, self, u, h)
    }
}

/// Estado completo del PFR: 20 celdas axiales, cada una con sus 4 variables
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PfrState {
    pub cells: [State; PFR_CELLS],
}

impl PfrState {
    #[must_use]
    pub const fn uniform(cell: State) -> Self {
        Self {
            cells: [cell; PFR_CELLS],
        }
    }
}

impl StateVector for PfrState {
    fn add(&self, other: &Self) -> Self {
        let mut out = *self;
        for (o, b) in out.cells.iter_mut().zip(other.cells.iter()) {
            *o = StateVector::add(&*o, b);
        }
        out
    }
    fn scale(&self, factor: f64) -> Self {
        let mut out = *self;
        for o in out.cells.iter_mut() {
            *o = StateVector::scale(&*o, factor);
        }
        out
    }
    fn norm_inf_diff(&self, other: &Self) -> f64 {
        self.cells
            .iter()
            .zip(other.cells.iter())
            .map(|(a, b)| a.norm_inf_diff(b))
            .fold(0.0, f64::max)
    }
    fn clamp_physical(&mut self) {
        for c in self.cells.iter_mut() {
            c.clamp_physical();
        }
    }

    fn scaled_error_norm(
        &self,
        other: &Self,
        ref_state: &Self,
        atol_c: f64,
        atol_t: f64,
        rtol: f64,
    ) -> f64 {
        let mut sum_sq = 0.0;
        let n_total = (PFR_CELLS * 4) as f64;
        for i in 0..PFR_CELLS {
            let sc_ca = atol_c + rtol * ref_state.cells[i].ca.abs().max(self.cells[i].ca.abs());
            let sc_cb = atol_c + rtol * ref_state.cells[i].cb.abs().max(self.cells[i].cb.abs());
            let sc_t = atol_t + rtol * ref_state.cells[i].t.abs().max(self.cells[i].t.abs());
            let sc_tj = atol_t + rtol * ref_state.cells[i].tj.abs().max(self.cells[i].tj.abs());

            let e_ca = (self.cells[i].ca - other.cells[i].ca) / sc_ca;
            let e_cb = (self.cells[i].cb - other.cells[i].cb) / sc_cb;
            let e_t = (self.cells[i].t - other.cells[i].t) / sc_t;
            let e_tj = (self.cells[i].tj - other.cells[i].tj) / sc_tj;

            sum_sq += e_ca * e_ca + e_cb * e_cb + e_t * e_t + e_tj * e_tj;
        }
        (sum_sq / n_total).sqrt()
    }

    fn implicit_step<D: Dynamics<Self>>(&self, system: &D, u: &Inputs, h: f64) -> Self {
        crate::sim::adaptive::implicit_euler_pfr_step(system, self, u, h)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchPhase {
    Idle,
    Charging,
    Reacting,
    Draining,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchOp {
    Charge,
    StartReaction,
    Drain,
}

/// Error retornado ante una transición inválida de la máquina de estados del lote (Batch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidBatchTransition {
    pub current: BatchPhase,
    pub op: BatchOp,
}

impl std::fmt::Display for InvalidBatchTransition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Operación {:?} inválida en la fase actual {:?}",
            self.op, self.current
        )
    }
}

impl std::error::Error for InvalidBatchTransition {}

impl BatchPhase {
    /// Aplica una operación del lote según la máquina de estados estricta:
    /// - Idle --Charge--> Charging
    /// - Charging --StartReaction--> Reacting
    /// - Reacting --Drain--> Draining
    /// - Draining --Charge--> Charging
    ///
    /// Cualquier otra combinación retorna `Err(InvalidBatchTransition)` sin panics.
    pub fn apply_op(self, op: BatchOp) -> Result<Self, InvalidBatchTransition> {
        match (self, op) {
            (Self::Idle, BatchOp::Charge) => Ok(Self::Charging),
            (Self::Charging, BatchOp::StartReaction) => Ok(Self::Reacting),
            (Self::Reacting, BatchOp::Drain) => Ok(Self::Draining),
            (Self::Draining, BatchOp::Charge) => Ok(Self::Charging),
            _ => Err(InvalidBatchTransition { current: self, op }),
        }
    }

    /// Retorna a `Idle` al finalizar la descarga completa del tanque.
    pub const fn finish_drain(self) -> Result<Self, InvalidBatchTransition> {
        match self {
            Self::Draining => Ok(Self::Idle),
            _ => Err(InvalidBatchTransition {
                current: self,
                op: BatchOp::Drain,
            }),
        }
    }
}
/// Resultado de un paso de integración con control de error.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepResult<S: StateVector> {
    pub state: S,
    pub error_est: f64,
    pub substeps_taken: u32,
    /// true si hubo que subdividir o igual no se alcanzó la tolerancia.
    pub stiffness_warning: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_vector_operations() {
        let a = State::new(1.0, 2.0, 3.0, 4.0);
        let b = State::new(0.5, 0.5, 0.5, 0.5);
        assert_eq!(StateVector::add(&a, &b), State::new(1.5, 2.5, 3.5, 4.5));
        assert_eq!(StateVector::scale(&a, 2.0), State::new(2.0, 4.0, 6.0, 8.0));
        assert_eq!(a.norm_inf_diff(&b), 3.5);
    }

    #[test]
    fn clamp_physical_removes_negatives_and_zero_kelvin() {
        let mut s = State::new(-5.0, -1.0, -10.0, 0.0);
        s.clamp_physical();
        assert_eq!(s, State::new(0.0, 0.0, T_MIN_K, T_MIN_K));

        let mut p = PfrState::uniform(State::new(-1.0, 1.0, 0.0, 300.0));
        p.clamp_physical();
        assert!(p.cells.iter().all(|c| c.ca == 0.0 && c.t == T_MIN_K));
    }

    #[test]
    fn pfr_state_vector_norm_is_worst_cell() {
        let a = PfrState::uniform(State::new(1.0, 1.0, 300.0, 300.0));
        let mut b = a;
        b.cells[PFR_CELLS - 1].t += 7.0;
        assert_eq!(a.norm_inf_diff(&b), 7.0);
    }

    #[test]
    fn scaled_error_norm_separates_scales() {
        let y_ref = State::new(100.0, 50.0, 350.0, 300.0);
        let mut y_hat = y_ref;
        let y = y_ref;

        // Introducimos un error de 0.02 mol/m3 en ca y 0.05 K en t
        y_hat.ca += 0.02;
        y_hat.t += 0.05;

        let atol_c = 1e-2;
        let atol_t = 1e-2;
        let rtol = 1e-5;

        let err = y_hat.scaled_error_norm(&y, &y_ref, atol_c, atol_t, rtol);
        assert!(err.is_finite());
        assert!(err > 0.0);
    }
}
