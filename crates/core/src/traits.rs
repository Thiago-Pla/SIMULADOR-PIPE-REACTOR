use crate::types::{Inputs, State};

/// Representa el sistema dinámico continuo dx/dt = f(x, u)
pub trait Dynamics {
    fn deriv(&self, x: &State, u: &Inputs) -> State;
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

/// Generador de ruido pseudoaleatorio reproducible (xorshift/PCG + Box-Muller)
pub trait NoiseSource {
    fn sample(&mut self) -> f64;
}

/// Controlador de proceso (ej. PID discreto con anti-windup)
pub trait Controller {
    fn update(&mut self, pv: f64, sp: f64, dt: f64) -> f64;
}
