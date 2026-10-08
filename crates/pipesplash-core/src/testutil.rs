//! Modelos de juguete para tests (solo `cfg(test)`).

use crate::contracts::{Dynamics, Inputs, State};

/// `dx/dt = -x` sobre `ca`; el resto del estado queda fijo. Solución exacta: `x0·e^{-t}`.
pub struct Decay;

impl Dynamics for Decay {
    fn deriv(&self, x: &State, _u: &Inputs) -> State {
        State {
            ca: -x.ca,
            cb: 0.0,
            t: 0.0,
            tj: 0.0,
        }
    }
}

/// Oscilador lineal de 2 estados: `ca' = cb`, `cb' = -ca`. Solución: `cos t`, `-sin t`.
pub struct Oscillator;

impl Dynamics for Oscillator {
    fn deriv(&self, x: &State, _u: &Inputs) -> State {
        State {
            ca: x.cb,
            cb: -x.ca,
            t: 0.0,
            tj: 0.0,
        }
    }
}

pub fn zero_inputs() -> Inputs {
    Inputs {
        f: 0.0,
        ca0: 0.0,
        cb0: 0.0,
        t0: 0.0,
        fj: 0.0,
        tj0: 0.0,
    }
}
