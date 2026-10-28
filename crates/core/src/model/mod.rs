use crate::traits::Dynamics;
use crate::types::{
    BatchOp, BatchPhase, Inputs, InvalidBatchTransition, PFR_CELLS, PfrState, State,
};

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

    /// Evalúa la constante cinética $k(T)$ según la ley de Arrhenius:
    /// $$k(T) = k_0 \cdot \exp\left(-\frac{E_a}{R \cdot T}\right)$$
    #[inline]
    #[must_use]
    pub fn reaction_rate_constant(&self, temp_k: f64) -> f64 {
        let t: f64 = temp_k.max(1.0);
        self.factor_preexponencial_k0 * (-self.energia_activacion_sobre_r / t).exp()
    }

    /// Velocidad intrínseca de reacción de segundo orden:
    /// $$r = k(T) \cdot C_A \cdot C_B \quad [\mathrm{mol}/(\mathrm{m}^3\cdot\mathrm{s})]$$
    #[inline]
    #[must_use]
    pub fn reaction_rate(&self, ca: f64, cb: f64, temp_k: f64) -> f64 {
        let ca_eff = ca.max(0.0);
        let cb_eff = cb.max(0.0);
        let k = self.reaction_rate_constant(temp_k);
        k * ca_eff * cb_eff
    }
}

/// Entrada de fluido de proceso a una celda individual.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellFeed {
    /// Caudal volumétrico entrante \[`m³/s`\].
    pub f: f64,
    /// Concentración entrante de A \[`mol/m³`\].
    pub ca0: f64,
    /// Concentración entrante de B \[`mol/m³`\].
    pub cb0: f64,
    /// Temperatura del fluido entrante \[`K`\].
    pub t0: f64,
}

impl CellFeed {
    #[inline]
    #[must_use]
    pub const fn new(f: f64, ca0: f64, cb0: f64, t0: f64) -> Self {
        Self { f, ca0, cb0, t0 }
    }
}

/// Parámetros dimensionales y de intercambio térmico de una celda individual.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellGeometry {
    /// Volumen del líquido en la celda \[`m³`\].
    pub v_cell: f64,
    /// Volumen del refrigerante asignado a la celda \[`m³`\].
    pub v_j_cell: f64,
    /// Coeficiente de transferencia térmica por área asignado a la celda \[`W/K`\].
    pub ua_cell: f64,
}

impl CellGeometry {
    #[inline]
    #[must_use]
    pub const fn new(v_cell: f64, v_j_cell: f64, ua_cell: f64) -> Self {
        Self {
            v_cell,
            v_j_cell,
            ua_cell,
        }
    }
}

/// Calcula las derivadas temporales $(\frac{dC_A}{dt}, \frac{dC_B}{dt}, \frac{dT}{dt}, \frac{dT_j}{dt})$
/// de una celda o tanque agitado con volumen $V_{\mathrm{cell}}$ y camisa $V_{j,\mathrm{cell}}$.
///
/// Esta función pura es el núcleo físico reutilizado por `CstrModel` ($F > 0$, una celda),
/// `BatchModel` ($F = 0$) y cada celda del `PfrModel` ($N$ celdas en cascada).
#[must_use]
pub fn single_cell_derivatives(
    params: &ReactorParams,
    x: &State,
    feed: CellFeed,
    geom: CellGeometry,
    fj: f64,
    tj_in: f64,
) -> State {
    let r = params.reaction_rate(x.ca, x.cb, x.t);

    // Balances de materia para A y B:
    // Convección (si f > 0) menos consumo químico por reacción
    let conv_factor = if geom.v_cell > 0.0 {
        feed.f / geom.v_cell
    } else {
        0.0
    };
    let dca_dt = conv_factor * (feed.ca0 - x.ca) - r;
    let dcb_dt = conv_factor * (feed.cb0 - x.cb) - r;

    // Balance de energía del reactor:
    // Q_gen = (-Delta H_r) * r / (rho * Cp)
    let heat_generation =
        (-params.entalpia_reaccion / (params.densidad_proceso * params.cp_proceso)) * r;

    // Pérdida o ganancia de calor hacia la camisa:
    let heat_loss_to_jacket = if geom.v_cell > 0.0 {
        (geom.ua_cell / (params.densidad_proceso * params.cp_proceso * geom.v_cell)) * (x.t - x.tj)
    } else {
        0.0
    };

    // Convección térmica del fluido de entrada:
    let inflow_cooling = conv_factor * (feed.t0 - x.t);
    let dt_dt = inflow_cooling + heat_generation - heat_loss_to_jacket;

    // Balance de energía en la camisa refrigerante:
    let jacket_exchange = if geom.v_j_cell > 0.0 {
        (geom.ua_cell / (params.densidad_refrigerante * params.cp_refrigerante * geom.v_j_cell))
            * (x.t - x.tj)
    } else {
        0.0
    };
    let jacket_flow = if geom.v_j_cell > 0.0 {
        (fj / geom.v_j_cell) * (tj_in - x.tj)
    } else {
        0.0
    };
    let dtj_dt = jacket_flow + jacket_exchange;

    State {
        ca: dca_dt,
        cb: dcb_dt,
        t: dt_dt,
        tj: dtj_dt,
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
    #[inline]
    #[must_use]
    pub fn reaction_rate_constant(&self, temp_k: f64) -> f64 {
        self.params.reaction_rate_constant(temp_k)
    }

    /// Velocidad intrínseca de reacción $r = k(T) \cdot C_A \cdot C_B$ \[`mol/(m³·s)`\].
    #[inline]
    #[must_use]
    pub fn reaction_rate(&self, ca: f64, cb: f64, temp_k: f64) -> f64 {
        self.params.reaction_rate(ca, cb, temp_k)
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
        let feed = CellFeed::new(u.f, u.ca0, u.cb0, u.t0);
        let geom = CellGeometry::new(
            self.params.volumen_reactor,
            self.params.volumen_refrigerante,
            self.params.coef_transferencia_ua,
        );
        single_cell_derivatives(&self.params, x, feed, geom, u.fj, u.tj0)
    }
}

/// Modelo físico y cinético del reactor Batch (discontinuo por lotes).
///
/// Un reactor Batch es un recipiente cerrado donde ocurre la reacción sin flujo
/// de entrada ni salida ($F = 0$). Sus ecuaciones dinámicas son:
/// - $\frac{dC_A}{dt} = -r$
/// - $\frac{dC_B}{dt} = -r$
/// - $\frac{dT}{dt} = \frac{-\Delta H_r}{\rho C_p} r - \frac{UA}{V \rho C_p} (T - T_j)$
/// - $\frac{dT_j}{dt} = \frac{F_j}{V_j}(T_{j0} - T_j) + \frac{UA}{\rho_j C_{pj} V_j}(T - T_j)$
#[derive(Debug, Clone, PartialEq)]
pub struct BatchModel {
    pub params: ReactorParams,
    pub phase: BatchPhase,
}

impl BatchModel {
    /// Crea un nuevo modelo Batch con los parámetros especificados en fase `Idle`.
    #[must_use]
    pub const fn new(params: ReactorParams) -> Self {
        Self {
            params,
            phase: BatchPhase::Idle,
        }
    }

    /// Crea un nuevo modelo Batch con los parámetros de referencia en fase `Idle`.
    #[must_use]
    pub const fn with_reference_params() -> Self {
        Self {
            params: ReactorParams::reference(),
            phase: BatchPhase::Idle,
        }
    }

    /// Aplica una operación del lote a la máquina de estados.
    pub fn apply_op(&mut self, op: BatchOp) -> Result<BatchPhase, InvalidBatchTransition> {
        let next = self.phase.apply_op(op)?;
        self.phase = next;
        Ok(next)
    }

    /// Finaliza la descarga del tanque pasando a `Idle`.
    pub fn finish_drain(&mut self) -> Result<BatchPhase, InvalidBatchTransition> {
        let next = self.phase.finish_drain()?;
        self.phase = next;
        Ok(next)
    }

    /// Evalúa la constante cinética $k(T)$ según la ley de Arrhenius
    #[inline]
    #[must_use]
    pub fn reaction_rate_constant(&self, temp_k: f64) -> f64 {
        self.params.reaction_rate_constant(temp_k)
    }

    /// Velocidad intrínseca de reacción $r = k(T) \cdot C_A \cdot C_B$ \[`mol/(m³·s)`\].
    #[inline]
    #[must_use]
    pub fn reaction_rate(&self, ca: f64, cb: f64, temp_k: f64) -> f64 {
        self.params.reaction_rate(ca, cb, temp_k)
    }
}

impl Dynamics for BatchModel {
    /// Evalúa las derivadas temporales del reactor Batch forzando caudal $F = 0$.
    fn deriv(&self, x: &State, u: &Inputs) -> State {
        // En Batch no hay corriente de entrada/salida (f = 0.0)
        let feed = CellFeed::new(0.0, 0.0, 0.0, 0.0);
        let geom = CellGeometry::new(
            self.params.volumen_reactor,
            self.params.volumen_refrigerante,
            self.params.coef_transferencia_ua,
        );
        single_cell_derivatives(&self.params, x, feed, geom, u.fj, u.tj0)
    }
}

/// Modelo del reactor tubular de flujo pistón (PFR) discretizado en $N = 20$ celdas axiales.
///
/// Se modela usando el *método de las líneas* (tanques en serie):
/// - El volumen total $V$ se divide en $N = 20$ celdas de volumen $\Delta V = V/N$.
/// - El área de intercambio térmico y chaqueta se dividen por $N$ ($\Delta UA = UA/N$, $\Delta V_j = V_j/N$).
/// - El vector de estado contiene 80 variables dinámicas ($20 \times 4$).
#[derive(Debug, Clone, PartialEq)]
pub struct PfrModel {
    pub params: ReactorParams,
}

impl PfrModel {
    /// Crea un nuevo modelo PFR con los parámetros especificados.
    #[must_use]
    pub const fn new(params: ReactorParams) -> Self {
        Self { params }
    }

    /// Crea un nuevo modelo PFR con los parámetros de referencia.
    #[must_use]
    pub const fn with_reference_params() -> Self {
        Self {
            params: ReactorParams::reference(),
        }
    }

    /// Retorna la geometría de una celda individual ($\Delta V = V/N$, $\Delta V_j = V_j/N$, $\Delta UA = UA/N$).
    #[inline]
    #[must_use]
    pub fn cell_geometry(&self) -> CellGeometry {
        let n = PFR_CELLS as f64;
        CellGeometry::new(
            self.params.volumen_reactor / n,
            self.params.volumen_refrigerante / n,
            self.params.coef_transferencia_ua / n,
        )
    }

    /// Evalúa la constante cinética $k(T)$ según la ley de Arrhenius
    #[inline]
    #[must_use]
    pub fn reaction_rate_constant(&self, temp_k: f64) -> f64 {
        self.params.reaction_rate_constant(temp_k)
    }

    /// Velocidad intrínseca de reacción $r = k(T) \cdot C_A \cdot C_B$ \[`mol/(m³·s)`\].
    #[inline]
    #[must_use]
    pub fn reaction_rate(&self, ca: f64, cb: f64, temp_k: f64) -> f64 {
        self.params.reaction_rate(ca, cb, temp_k)
    }
}

impl Dynamics<PfrState> for PfrModel {
    /// Evalúa el campo de derivadas del reactor tubular de flujo pistón discretizado en 20 celdas.
    ///
    /// Para la celda 0, la alimentación es la corriente externa `(u.ca0, u.cb0, u.t0)`.
    /// Para cada celda $i > 0$, la alimentación es la salida de la celda $i-1$.
    /// Todas las celdas comparten el caudal volumétrico `u.f` y la refrigeración `(u.fj, u.tj0)`.
    fn deriv(&self, x: &PfrState, u: &Inputs) -> PfrState {
        let geom = self.cell_geometry();
        let mut d_cells = [State::new(0.0, 0.0, 0.0, 0.0); PFR_CELLS];

        for (i, d_cell) in d_cells.iter_mut().enumerate() {
            let (ca_in, cb_in, t_in) = if i == 0 {
                (u.ca0, u.cb0, u.t0)
            } else {
                (x.cells[i - 1].ca, x.cells[i - 1].cb, x.cells[i - 1].t)
            };

            let feed = CellFeed::new(u.f, ca_in, cb_in, t_in);
            *d_cell = single_cell_derivatives(&self.params, &x.cells[i], feed, geom, u.fj, u.tj0);
        }

        PfrState { cells: d_cells }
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
