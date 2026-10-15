use std::collections::VecDeque;

/// Proceso dinámico en bucle cerrado para pruebas y sintonización.
pub trait LoopProcess {
    /// Avanza un paso con señal de control `u` y paso `dt`. Retorna la medición PV.
    fn step(&mut self, u: f64, dt: f64) -> f64;

    /// Reinicia a condición inicial.
    fn reset(&mut self);
}

/// Implementación de LoopProcess basada en funciones/clausuras
pub struct ClosureProcess<F, R> {
    step_fn: F,
    reset_fn: R,
}

impl<F, R> ClosureProcess<F, R>
where
    F: FnMut(f64, f64) -> f64,
    R: FnMut(),
{
    pub fn new(step_fn: F, reset_fn: R) -> Self {
        Self { step_fn, reset_fn }
    }
}

impl<F, R> LoopProcess for ClosureProcess<F, R>
where
    F: FnMut(f64, f64) -> f64,
    R: FnMut(),
{
    fn step(&mut self, u: f64, dt: f64) -> f64 {
        (self.step_fn)(u, dt)
    }

    fn reset(&mut self) {
        (self.reset_fn)();
    }
}

/// Planta FOPDT (First Order Plus Dead Time).
///
/// ```text
/// G(s) = (K / (tau * s + 1)) * exp(-theta * s)
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct FirstOrderPlusDeadTime {
    pub gain: f64,
    pub tau: f64,
    pub theta: f64,
    pub y0: f64,
    current_time: f64,
    current_y: f64,
    history: VecDeque<(f64, f64)>,
}

impl FirstOrderPlusDeadTime {
    pub fn new(gain: f64, tau: f64, theta: f64, y0: f64) -> Self {
        let mut p = Self {
            gain,
            tau: if tau > 1e-6 { tau } else { 1.0 },
            theta: theta.max(0.0),
            y0,
            current_time: 0.0,
            current_y: y0,
            history: VecDeque::new(),
        };
        p.reset();
        p
    }

    /// Obtiene u(t - theta) interpolando en el historial.
    fn get_delayed_u(&self, target_time: f64) -> f64 {
        if self.history.is_empty() || target_time <= 0.0 {
            return self.y0 / self.gain;
        }

        if target_time <= self.history.front().map_or(0.0, |&(t, _)| t) {
            return self.history.front().map_or(0.0, |&(_, u)| u);
        }

        if target_time >= self.history.back().map_or(0.0, |&(t, _)| t) {
            return self.history.back().map_or(0.0, |&(_, u)| u);
        }

        for i in 0..self.history.len() - 1 {
            let (t1, u1) = self.history[i];
            let (t2, u2) = self.history[i + 1];
            if target_time >= t1 && target_time <= t2 {
                if (t2 - t1).abs() < 1e-12 {
                    return u1;
                }
                let alpha = (target_time - t1) / (t2 - t1);
                return u1 + alpha * (u2 - u1);
            }
        }

        self.y0 / self.gain
    }
}

impl LoopProcess for FirstOrderPlusDeadTime {
    fn step(&mut self, u: f64, dt: f64) -> f64 {
        self.history.push_back((self.current_time, u));

        let cutoff = self.current_time - self.theta - 2.0 * dt;
        while let Some(&(t, _)) = self.history.front() {
            if t < cutoff && self.history.len() > 2 {
                self.history.pop_front();
            } else {
                break;
            }
        }

        let delayed_u = self.get_delayed_u(self.current_time - self.theta);

        // Solución exacta: y(t+dt) = y(t)*exp(-dt/tau) + K*u*(1 - exp(-dt/tau))
        let exp_factor = (-dt / self.tau).exp();
        self.current_y = self.current_y * exp_factor + (self.gain * delayed_u) * (1.0 - exp_factor);
        self.current_time += dt;

        self.current_y
    }

    fn reset(&mut self) {
        self.current_time = 0.0;
        self.current_y = self.y0;
        self.history.clear();
        let u0 = self.y0 / self.gain;
        self.history.push_back((-self.theta, u0));
        self.history.push_back((0.0, u0));
    }
}

/// Planta de segundo orden continuo.
///
/// ```text
/// d²y/dt² + 2*zeta*wn*dy/dt + wn²*y = K*wn²*u
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SecondOrderSystem {
    pub gain: f64,
    pub omega_n: f64,
    pub zeta: f64,
    pub y0: f64,
    x1: f64,
    x2: f64,
}

impl SecondOrderSystem {
    pub fn new(gain: f64, omega_n: f64, zeta: f64, y0: f64) -> Self {
        Self {
            gain,
            omega_n: omega_n.max(1e-4),
            zeta: zeta.max(0.0),
            y0,
            x1: y0,
            x2: 0.0,
        }
    }
}

impl LoopProcess for SecondOrderSystem {
    fn step(&mut self, u: f64, dt: f64) -> f64 {
        // Integración RK4
        let wn2 = self.omega_n * self.omega_n;
        let two_zeta_wn = 2.0 * self.zeta * self.omega_n;
        let target = self.gain * wn2 * u;

        let f1 = |_x1: f64, x2: f64| x2;
        let f2 = |x1: f64, x2: f64| target - two_zeta_wn * x2 - wn2 * x1;

        let k1_x1 = f1(self.x1, self.x2);
        let k1_x2 = f2(self.x1, self.x2);

        let k2_x1 = f1(self.x1 + 0.5 * dt * k1_x1, self.x2 + 0.5 * dt * k1_x2);
        let k2_x2 = f2(self.x1 + 0.5 * dt * k1_x1, self.x2 + 0.5 * dt * k1_x2);

        let k3_x1 = f1(self.x1 + 0.5 * dt * k2_x1, self.x2 + 0.5 * dt * k2_x2);
        let k3_x2 = f2(self.x1 + 0.5 * dt * k2_x1, self.x2 + 0.5 * dt * k2_x2);

        let k4_x1 = f1(self.x1 + dt * k3_x1, self.x2 + dt * k3_x2);
        let k4_x2 = f2(self.x1 + dt * k3_x1, self.x2 + dt * k3_x2);

        self.x1 += (dt / 6.0) * (k1_x1 + 2.0 * k2_x1 + 2.0 * k3_x1 + k4_x1);
        self.x2 += (dt / 6.0) * (k1_x2 + 2.0 * k2_x2 + 2.0 * k3_x2 + k4_x2);

        self.x1
    }

    fn reset(&mut self) {
        self.x1 = self.y0;
        self.x2 = 0.0;
    }
}
