use std::ops::{Add, Mul};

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