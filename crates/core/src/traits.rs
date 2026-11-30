use crate::types::{Inputs, State};

/// Representa el sistema dinámico continuo dx/dt = f(x, u)
pub trait Dynamics<S: StateVector = State> {
    fn deriv(&self, x: &S, u: &Inputs) -> S;
}

/// Actuador (válvula con dinámica de primer orden y límites de apertura)
pub trait Actuator {
    /// cmd en rango [0.0, 100.0] % o [0.0, 1.0] normalizado; retorna caudal efectivo fj
    fn step(&mut self, cmd: f64, dt: f64) -> f64;
}

/// Instrumento de medición (termocupla/transmisor con lag, retardo y ruido)
pub trait Sensor {
    fn measure(&mut self, truth: f64, dt: f64) -> f64;
}

pub trait NoiseSource {
    fn sample(&mut self) -> f64;
}

pub trait Controller {
    fn update(&mut self, pv: f64, sp: f64, dt: f64) -> f64;
}

pub trait StateVector: Clone + Copy + 'static {
    fn add(&self, other: &Self) -> Self;

    fn scale(&self, factor: f64) -> Self;

    fn norm_inf_diff(&self, other: &Self) -> f64;

    fn clamp_physical(&mut self);

    fn scaled_error_norm(
        &self,
        other: &Self,
        ref_state: &Self,
        atol_c: f64,
        atol_t: f64,
        rtol: f64,
    ) -> f64 {
        let _ = (other, ref_state, atol_c, atol_t, rtol);
        self.norm_inf_diff(other)
    }

    fn implicit_step<D: Dynamics<Self>>(&self, system: &D, u: &Inputs, h: f64) -> Self {
        let k1 = system.deriv(self, u);
        let mut next = self.add(&k1.scale(h));
        next.clamp_physical();
        next
    }
}
