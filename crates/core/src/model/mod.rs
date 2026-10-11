use crate::traits::Dynamics;
use crate::types::{Inputs, State};

#[derive(Debug, Clone, PartialEq)]
pub struct ReactorParams {
    /// Volumen del líquido dentro del reactor \[`m³`\].
    pub volumen_reactor: f64,
    /// Volumen del refrigerante en la chaqueta \[`m³`\].
    pub volumen_refrigerante: f64,
    /// Densidad del fluido del proceso \[`kg/m³`\].
    pub densidad_proceso: f64,
    /// Capacidad calorífica específica del fluido del proceso \[`J/(kg·K)`\].
    pub cp_proceso: f64,
    /// Densidad del fluido refrigerante \[`kg/m³`\].
    pub densidad_refrigerante: f64,
    /// Capacidad calorífica específica del fluido refrigerante \[`J/(kg·K)`\].
    pub cp_refrigerante: f64,
    /// Coeficiente global de transferencia de calor por el área de intercambio $UA$ \[`W/K`\].
    pub coef_transferencia_ua: f64,
    /// Entalpía de reacción $\Delta H$ \[`J/mol`\]. Reacción exotérmica: valor negativo.
    pub entalpia_reaccion: f64,
    /// Factor pre-exponencial de la constante cinética de Arrhenius $k_0$ \[`m³/(mol·s)`\].
    pub factor_preexponencial_k0: f64,
    /// Parámetro de energía de activación $\frac{E_a}{R}$ \[`K`\].
    pub energia_activacion_sobre_r: f64,
}

impl ReactorParams {
    #[must_use]
    pub const fn reference() -> Self {
        Self {
            volumen_reactor: 1.0,
            volumen_refrigerante: 0.2,
            densidad_proceso: 1000.0,
            cp_proceso: 4184.0,
            densidad_refrigerante: 1000.0,
            cp_refrigerante: 4184.0,
            coef_transferencia_ua: 20000.0,
            entalpia_reaccion: -200_000.0,
            factor_preexponencial_k0: 1.0e8,
            energia_activacion_sobre_r: 10_000.0,
        }
    }

    /// Entradas operativas
    #[must_use]
    pub const fn default_reference_inputs() -> Inputs {
        Inputs {
            f: 0.01,
            ca0: 2000.0,
            cb0: 2000.0,
            t0: 300.0,
            fj: 0.005,
            tj0: 290.0,
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if self.volumen_reactor <= 0.0 {
            return Err("El volumen del reactor V debe ser estrictamente positivo.");
        }
        if self.volumen_refrigerante <= 0.0 {
            return Err("El volumen de la chaqueta Vj debe ser estrictamente positivo.");
        }
        if self.densidad_proceso <= 0.0 || self.densidad_refrigerante <= 0.0 {
            return Err("Las densidades del fluido y refrigerante deben ser mayores a cero.");
        }
        if self.cp_proceso <= 0.0 || self.cp_refrigerante <= 0.0 {
            return Err("Las capacidades caloríficas deben ser mayores a cero.");
        }
        if self.coef_transferencia_ua <= 0.0 {
            return Err("El coeficiente UA debe ser mayor a cero.");
        }
        if self.factor_preexponencial_k0 <= 0.0 {
            return Err("El factor pre-exponencial k0 debe ser estrictamente positivo.");
        }
        if self.energia_activacion_sobre_r <= 0.0 {
            return Err("El parámetro Ea/R debe ser estrictamente positivo.");
        }
        Ok(())
    }
}

/// Modelo físico y cinético del reactor CSTR continuo.
#[derive(Debug, Clone, PartialEq)]
pub struct CstrModel {
    pub params: ReactorParams,
}

impl CstrModel {
    /// Crea un nuevo modelo CSTR con los parámetros especificados.
    #[must_use]
    pub const fn new(params: ReactorParams) -> Self {
        Self { params }
    }

    /// Crea un nuevo modelo CSTR con los parámetros de referencia.
    #[must_use]
    pub const fn with_reference_params() -> Self {
        Self {
            params: ReactorParams::reference(),
        }
    }

    /// Evalúa la constante cinética $k(T)$ según la ley de Arrhenius
    #[must_use]
    pub fn reaction_rate_constant(&self, temp_k: f64) -> f64 {
        let t: f64 = temp_k.max(1.0);
        self.params.factor_preexponencial_k0 * (-self.params.energia_activacion_sobre_r / t).exp()
    }

    /// Velocidad intrínseca de reacción $r = k(T) \cdot C_A \cdot C_B$ \[`mol/(m³·s)`\].
    #[must_use]
    pub fn reaction_rate(&self, ca: f64, cb: f64, temp_k: f64) -> f64 {
        let ca_eff: f64 = ca.max(0.0);
        let cb_eff: f64 = cb.max(0.0);
        let k: f64 = self.reaction_rate_constant(temp_k);
        k * ca_eff * cb_eff
    }

    /// Calcula la generación de calor $Q_g(T)$ y la remoción de calor $Q_r(T)$ para el diagrama de van Heerden.
    #[must_use]
    pub fn van_heerden_heat(&self, u: &Inputs, temp_k: f64) -> (f64, f64) {
        let tau: f64 = self.params.volumen_reactor / u.f;
        let k: f64 = self.reaction_rate_constant(temp_k);

        // Si CA0 == CB0, concentración analítica a temperatura dada:
        let ca_ss = if (u.ca0 - u.cb0).abs() < 1e-12 {
            analytical_steady_state_ca(&self.params, u.f, u.ca0, temp_k)
        } else {
            let b_term: f64 = 1.0 + k * tau * (u.cb0 - u.ca0);
            let discriminant = b_term * b_term + 4.0 * k * tau * u.ca0;
            (-b_term + discriminant.sqrt()) / (2.0 * k * tau)
        };
        let cb_ss = u.cb0 - (u.ca0 - ca_ss);
        let r = k * ca_ss.max(0.0) * cb_ss.max(0.0);

        // Temperatura estacionaria de la chaqueta para la temperatura del reactor T:
        let c_coolant = u.fj * self.params.densidad_refrigerante * self.params.cp_refrigerante;
        let tj_ss = (c_coolant * u.tj0 + self.params.coef_transferencia_ua * temp_k)
            / (c_coolant + self.params.coef_transferencia_ua);

        let q_gen = (-self.params.entalpia_reaccion
            / (self.params.densidad_proceso * self.params.cp_proceso))
            * r;
        let q_rem = (u.f / self.params.volumen_reactor) * (temp_k - u.t0)
            + (self.params.coef_transferencia_ua
                / (self.params.densidad_proceso
                    * self.params.cp_proceso
                    * self.params.volumen_reactor))
                * (temp_k - tj_ss);

        (q_gen, q_rem)
    }
}

impl Dynamics for CstrModel {
    /// Implementación de las derivadas temporales del reactor CSTR:
    ///
    /// - $\frac{dC_A}{dt} = \frac{F}{V}(C_{A0} - C_A) - r$
    /// - $\frac{dC_B}{dt} = \frac{F}{V}(C_{B0} - C_B) - r$
    /// - $\frac{dT}{dt} = \frac{F}{V}(T_0 - T) + \frac{-\Delta H}{\rho c_p} r - \frac{UA}{\rho c_p V}(T - T_j)$
    /// - $\frac{dT_j}{dt} = \frac{F_j}{V_j}(T_{j0} - T_j) + \frac{UA}{\rho_j c_{pj} V_j}(T - T_j)$
    fn deriv(&self, x: &State, u: &Inputs) -> State {
        let r = self.reaction_rate(x.ca, x.cb, x.t);

        let dca_dt = (u.f / self.params.volumen_reactor) * (u.ca0 - x.ca) - r;
        let dcb_dt = (u.f / self.params.volumen_reactor) * (u.cb0 - x.cb) - r;

        let heat_generation = (-self.params.entalpia_reaccion
            / (self.params.densidad_proceso * self.params.cp_proceso))
            * r;
        let heat_loss_to_jacket = (self.params.coef_transferencia_ua
            / (self.params.densidad_proceso
                * self.params.cp_proceso
                * self.params.volumen_reactor))
            * (x.t - x.tj);
        let inflow_cooling = (u.f / self.params.volumen_reactor) * (u.t0 - x.t);

        let dt_dt = inflow_cooling + heat_generation - heat_loss_to_jacket;

        let jacket_exchange = (self.params.coef_transferencia_ua
            / (self.params.densidad_refrigerante
                * self.params.cp_refrigerante
                * self.params.volumen_refrigerante))
            * (x.t - x.tj);
        let jacket_flow = (u.fj / self.params.volumen_refrigerante) * (u.tj0 - x.tj);

        let dtj_dt = jacket_flow + jacket_exchange;

        State {
            ca: dca_dt,
            cb: dcb_dt,
            t: dt_dt,
            tj: dtj_dt,
        }
    }
}

/// Calcula el estado estacionario analítico para la concentración $C_A$ a una temperatura fija $T$.
#[must_use]
pub fn analytical_steady_state_ca(params: &ReactorParams, f: f64, ca0: f64, temp_k: f64) -> f64 {
    let t = temp_k.max(1.0);
    let k = params.factor_preexponencial_k0 * (-params.energia_activacion_sobre_r / t).exp();
    let tau = params.volumen_reactor / f;
    let denom = 1.0 + (1.0 + 4.0 * k * tau * ca0).sqrt();
    (2.0 * ca0) / denom
}

/// Encuentra numéricamente todos los estados estacionarios $(C_A, C_B, T, T_j)$
/// para un conjunto dado de entradas $u$ barriendo la función de balance térmico
/// de van Heerden $f(T) = Q_g(T) - Q_r(T) = 0$.
#[must_use]
pub fn find_steady_states(model: &CstrModel, u: &Inputs) -> Vec<State> {
    let mut states = Vec::new();
    let t_min = 290.0;
    let t_max = 420.0;
    let steps = 1300;
    let dt = (t_max - t_min) / (steps as f64);

    let mut prev_t = t_min;
    let (g0, r0) = model.van_heerden_heat(u, t_min);
    let mut prev_f = g0 - r0;

    for i in 1..=steps {
        let t_curr = t_min + (i as f64) * dt;
        let (g, r) = model.van_heerden_heat(u, t_curr);
        let f_curr = g - r;

        if prev_f * f_curr <= 0.0 {
            let mut a = prev_t;
            let mut b = t_curr;
            for _ in 0..50 {
                let mid = 0.5 * (a + b);
                let (gm, rm) = model.van_heerden_heat(u, mid);
                let fm = gm - rm;
                let (ga, ra) = model.van_heerden_heat(u, a);
                let fa = ga - ra;
                if fa * fm <= 0.0 {
                    b = mid;
                } else {
                    a = mid;
                }
            }
            let t_root = 0.5 * (a + b);

            let ca_root = if (u.ca0 - u.cb0).abs() < 1e-12 {
                analytical_steady_state_ca(&model.params, u.f, u.ca0, t_root)
            } else {
                let tau = model.params.volumen_reactor / u.f;
                let k = model.reaction_rate_constant(t_root);
                let b_term = 1.0 + k * tau * (u.cb0 - u.ca0);
                let disc = b_term * b_term + 4.0 * k * tau * u.ca0;
                (-b_term + disc.sqrt()) / (2.0 * k * tau)
            };
            let cb_root = u.cb0 - (u.ca0 - ca_root);

            let c_coolant =
                u.fj * model.params.densidad_refrigerante * model.params.cp_refrigerante;
            let tj_root = (c_coolant * u.tj0 + model.params.coef_transferencia_ua * t_root)
                / (c_coolant + model.params.coef_transferencia_ua);

            states.push(State {
                ca: ca_root,
                cb: cb_root,
                t: t_root,
                tj: tj_root,
            });
        }
        prev_f = f_curr;
        prev_t = t_curr;
    }

    states
}

/// Evalúa los residuos dimensionales de conservación de materia y energía.
#[must_use]
pub fn conservation_residuals(model: &CstrModel, x: &State, u: &Inputs) -> (f64, f64, f64, f64) {
    let deriv = model.deriv(x, u);

    let mass_residual_a = model.params.volumen_reactor * deriv.ca;
    let mass_residual_b = model.params.volumen_reactor * deriv.cb;
    let energy_residual_reactor = model.params.densidad_proceso
        * model.params.cp_proceso
        * model.params.volumen_reactor
        * deriv.t;
    let energy_residual_jacket = model.params.densidad_refrigerante
        * model.params.cp_refrigerante
        * model.params.volumen_refrigerante
        * deriv.tj;

    (
        mass_residual_a,
        mass_residual_b,
        energy_residual_reactor,
        energy_residual_jacket,
    )
}
