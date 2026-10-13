use crate::traits::{Actuator, Dynamics, Sensor};
use crate::types::{Inputs, State};

/// Realiza un paso de integración numérica usando Runge-Kutta 4 (RK4).
///
/// Evalúa el campo vectorial en 4 etapas intermedias:
/// - k1 = f(x_n, u)
/// - k2 = f(x_n + 0.5 * dt * k1, u)
/// - k3 = f(x_n + 0.5 * dt * k2, u)
/// - k4 = f(x_n + dt * k3, u)
///
/// Retorna: x_{n+1} = x_n + (dt / 6) * (k1 + 2*k2 + 2*k3 + k4)
pub fn rk4_step<D: Dynamics>(system: &D, x: &State, u: &Inputs, dt: f64) -> State {
    let k1 = system.deriv(x, u);
    let x_k2 = *x + k1 * (0.5 * dt);

    let k2 = system.deriv(&x_k2, u);
    let x_k3 = *x + k2 * (0.5 * dt);

    let k3 = system.deriv(&x_k3, u);
    let x_k4 = *x + k3 * dt;

    let k4 = system.deriv(&x_k4, u);

    // Suma ponderada Runge-Kutta
    let weighted_deriv = (k1 + k2 * 2.0 + k3 * 2.0 + k4) * (1.0 / 6.0);
    *x + weighted_deriv * dt
}

pub struct Plant<D: Dynamics, A: Actuator, S: Sensor> {
    pub model: D, 
    pub valve: A,
    pub sensor_temp: S,
    pub state: State,
    pub inputs: Inputs,
}

impl<D: Dynamics, A: Actuator, S: Sensor> Plant<D, A, S> {
    pub fn new(
        model: D,
        valve: A,
        sensor_temp: S,
        initial_state: State,
        base_inputs: Inputs,
    ) -> Self {
        Self {
            model,
            valve,
            sensor_temp,
            state: initial_state,
            inputs: base_inputs,
        }
    }

    pub fn step(&mut self, cmd: f64, dt: f64) -> f64 {
        let fj = self.valve.step(cmd, dt);
        self.inputs.fj = fj;

        self.state = rk4_step(&self.model, &self.state, &self.inputs, dt);

        self.sensor_temp.measure(self.state.t, dt)
    }
}