use crate::traits::Dynamics;
use crate::types::{
    BatchOp, BatchPhase, Inputs, InvalidBatchTransition, PFR_CELLS, PfrState, State, T_MIN_K,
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

    /// Preset para el caso clásico de multiplicidad térmica e histéresis de van Heerden.
    #[must_use]
    pub const fn van_heerden_multiplicity() -> Self {
        Self::reference()
    }

    /// Preset real de saponificación de acetato de etilo con hidróxido de sodio:
    /// $\mathrm{AcOEt\,(A) + NaOH\,(B) \rightarrow AcONa + EtOH}$.
    ///
    /// Parámetros cinéticos y térmicos en SI:
    /// - $k_0 = 1{,}68 \times 10^4\ \mathrm{m^3/(mol\cdot s)}$
    /// - $E_a/R = 5\,773\ \mathrm{K}$
    /// - $\Delta H_r = -54\,000\ \mathrm{J/mol}$
    #[must_use]
    pub const fn saponification() -> Self {
        Self {
            volumen_reactor: 1.0,
            volumen_refrigerante: 0.2,
            densidad_proceso: 1000.0,
            cp_proceso: 4184.0,
            densidad_refrigerante: 1000.0,
            cp_refrigerante: 4184.0,
            coef_transferencia_ua: 20_000.0,
            entalpia_reaccion: -54_000.0,
            factor_preexponencial_k0: 1.68e4,
            energia_activacion_sobre_r: 5_773.0,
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

    /// Alimentación bicomponente equivalente a [`Self::default_reference_inputs`].
    #[must_use]
    pub const fn van_heerden_feed() -> TwoStreamFeed {
        TwoStreamFeed::reference()
    }

    /// Alimentación bicomponente estándar para el caso de saponificación ($\mathrm{AcOEt + NaOH}$).
    #[must_use]
    pub const fn saponification_feed() -> TwoStreamFeed {
        TwoStreamFeed::saponification()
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

/// Alimentación por dos tuberías independientes (Reactivo A y Reactivo B).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwoStreamFeed {
    /// Caudal volumétrico de la corriente A \[`m³/s`\].
    pub fa: f64,
    /// Caudal volumétrico de la corriente B \[`m³/s`\].
    pub fb: f64,
    /// Concentración de A en el tanque de alimentación A \[`mol/m³`\].
    pub ca_tank: f64,
    /// Concentración de B en el tanque de alimentación B \[`mol/m³`\].
    pub cb_tank: f64,
    /// Temperatura de la corriente A \[`K`\].
    pub ta0: f64,
    /// Temperatura de la corriente B \[`K`\].
    pub tb0: f64,
}

#[inline]
fn clean_non_negative(val: f64) -> f64 {
    if val.is_finite() { val.max(0.0) } else { 0.0 }
}

#[inline]
fn clean_temp_k(val: f64, fallback: f64) -> f64 {
    if val.is_finite() {
        val.max(T_MIN_K)
    } else {
        fallback
    }
}

impl TwoStreamFeed {
    #[must_use]
    pub const fn new(fa: f64, fb: f64, ca_tank: f64, cb_tank: f64, ta0: f64, tb0: f64) -> Self {
        Self {
            fa,
            fb,
            ca_tank,
            cb_tank,
            ta0,
            tb0,
        }
    }

    /// Corrientes de referencia que producen `F = 0.01 m³/s`, `CA0 = CB0 = 2000 mol/m³` y `T0 = 300 K`.
    #[must_use]
    pub const fn reference() -> Self {
        Self::new(0.005, 0.005, 4000.0, 4000.0, 300.0, 300.0)
    }

    /// Corrientes equimolares típicas de laboratorio para saponificación (`0.5 M` tras mezcla).
    #[must_use]
    pub const fn saponification() -> Self {
        Self::new(0.005, 0.005, 1000.0, 1000.0, 300.0, 300.0)
    }

    /// Calcula el caudal total y las concentraciones/temperatura efectivas diluidas al mezclarse en la entrada.
    #[must_use]
    pub fn mix_into_inputs(&self, fj: f64, tj0: f64) -> Inputs {
        let fa = clean_non_negative(self.fa);
        let fb = clean_non_negative(self.fb);
        let ca_tank = clean_non_negative(self.ca_tank);
        let cb_tank = clean_non_negative(self.cb_tank);
        let ta0 = clean_temp_k(self.ta0, 300.0);
        let tb0 = clean_temp_k(self.tb0, 300.0);
        let fj_clean = clean_non_negative(fj);
        let tj0_clean = clean_temp_k(tj0, 290.0);

        let f_total = fa + fb;
        if f_total <= 1e-12 {
            return Inputs::new(0.0, ca_tank, cb_tank, ta0, fj_clean, tj0_clean);
        }

        let ca0 = (fa * ca_tank) / f_total;
        let cb0 = (fb * cb_tank) / f_total;
        let t0 = (fa * ta0 + fb * tb0) / f_total;
        Inputs::new(f_total, ca0, cb0, t0, fj_clean, tj0_clean)
    }
}

impl Default for TwoStreamFeed {
    fn default() -> Self {
        Self::reference()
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

    /// Concentraciones estacionarias $(C_A, C_B)$ a temperatura fija $T$,
    /// usando forma racionalizada estable para evitar cancelación numérica y divisiones por cero.
    #[must_use]
    pub fn steady_concentrations_at_temp(&self, u: &Inputs, temp_k: f64) -> (f64, f64) {
        let ca0 = clean_non_negative(u.ca0);
        let cb0 = clean_non_negative(u.cb0);
        if !u.f.is_finite() || u.f <= 1e-12 {
            // Sin flujo continuo, el reactivo limitante se agota asintóticamente.
            return ((ca0 - cb0).max(0.0), (cb0 - ca0).max(0.0));
        }

        let tau: f64 = self.params.volumen_reactor / u.f;
        let k: f64 = self.reaction_rate_constant(temp_k);
        let kt = k * tau;
        if kt <= 0.0 || ca0 <= 0.0 || cb0 <= 0.0 {
            return (ca0, cb0);
        }

        let ca_ss = if (ca0 - cb0).abs() < 1e-12 {
            analytical_steady_state_ca(&self.params, u.f, ca0, temp_k)
        } else {
            let b_term: f64 = 1.0 + kt * (cb0 - ca0);
            let discriminant = (b_term * b_term + 4.0 * kt * ca0).sqrt();
            if b_term >= 0.0 {
                (2.0 * ca0) / (b_term + discriminant)
            } else {
                (-b_term + discriminant) / (2.0 * kt)
            }
        }
        .clamp(0.0, ca0);

        let cb_ss = (cb0 - (ca0 - ca_ss)).clamp(0.0, cb0);
        (ca_ss, cb_ss)
    }

    /// Calcula la generación de calor $Q_g(T)$ y la remoción de calor $Q_r(T)$ \[`K/s`\]
    /// para el diagrama de van Heerden en régimen estacionario de materia y chaqueta.
    #[must_use]
    pub fn van_heerden_heat(&self, u: &Inputs, temp_k: f64) -> (f64, f64) {
        let f = clean_non_negative(u.f);
        let fj = clean_non_negative(u.fj);
        let t0 = clean_temp_k(u.t0, temp_k);
        let tj0 = clean_temp_k(u.tj0, temp_k);
        let k: f64 = self.reaction_rate_constant(temp_k);

        let (ca_ss, cb_ss) = self.steady_concentrations_at_temp(u, temp_k);
        let r = if f <= 1e-12 { 0.0 } else { k * ca_ss * cb_ss };

        // Temperatura estacionaria de la chaqueta para la temperatura del reactor T.
        let c_coolant = fj * self.params.densidad_refrigerante * self.params.cp_refrigerante;
        let tj_ss = if c_coolant + self.params.coef_transferencia_ua > 0.0 {
            (c_coolant * tj0 + self.params.coef_transferencia_ua * temp_k)
                / (c_coolant + self.params.coef_transferencia_ua)
        } else {
            temp_k
        };

        let q_gen = (-self.params.entalpia_reaccion
            / (self.params.densidad_proceso * self.params.cp_proceso))
            * r;
        let q_rem = (f / self.params.volumen_reactor) * (temp_k - t0)
            + (self.params.coef_transferencia_ua
                / (self.params.densidad_proceso
                    * self.params.cp_proceso
                    * self.params.volumen_reactor))
                * (temp_k - tj_ss);

        (q_gen, q_rem)
    }

    /// Calcula $Q_g(T)$ y $Q_r(T)$ expresados en kilovatios \[`kW`\] para visualización e ingeniería.
    #[must_use]
    pub fn van_heerden_heat_kw(&self, u: &Inputs, temp_k: f64) -> (f64, f64) {
        let (q_gen_ks, q_rem_ks) = self.van_heerden_heat(u, temp_k);
        let thermal_cap_kw_per_ks =
            (self.params.densidad_proceso * self.params.cp_proceso * self.params.volumen_reactor)
                / 1000.0;
        (
            q_gen_ks * thermal_cap_kw_per_ks,
            q_rem_ks * thermal_cap_kw_per_ks,
        )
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

    /// Calcula el estado inicial diluido a partir de dos volúmenes cargados $V_A$ y $V_B$ \[`m³`\].
    #[must_use]
    pub fn mixed_initial_state(
        va: f64,
        vb: f64,
        ca_tank: f64,
        cb_tank: f64,
        ta0: f64,
        tb0: f64,
        tj_init: f64,
    ) -> State {
        let mixed =
            TwoStreamFeed::new(va, vb, ca_tank, cb_tank, ta0, tb0).mix_into_inputs(0.0, tj_init);
        if mixed.f <= 1e-12 {
            return State::new(0.0, 0.0, mixed.t0, mixed.tj0);
        }
        State::new(mixed.ca0, mixed.cb0, mixed.t0, mixed.tj0)
    }

    /// Ejecuta la carga bicomponente en el lote (transicionando a `Charging` si corresponde)
    /// y devuelve el estado inicial mezclado resultante.
    #[allow(clippy::too_many_arguments)]
    pub fn charge_two_streams(
        &mut self,
        va: f64,
        vb: f64,
        ca_tank: f64,
        cb_tank: f64,
        ta0: f64,
        tb0: f64,
        tj_init: f64,
    ) -> Result<State, InvalidBatchTransition> {
        if self.phase != BatchPhase::Charging {
            self.apply_op(BatchOp::Charge)?;
        }
        Ok(Self::mixed_initial_state(
            va, vb, ca_tank, cb_tank, ta0, tb0, tj_init,
        ))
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
        let fj_cell = u.fj / (PFR_CELLS as f64);
        let mut d_cells = [State::new(0.0, 0.0, 0.0, 0.0); PFR_CELLS];

        for (i, d_cell) in d_cells.iter_mut().enumerate() {
            let (ca_in, cb_in, t_in) = if i == 0 {
                (u.ca0, u.cb0, u.t0)
            } else {
                (x.cells[i - 1].ca, x.cells[i - 1].cb, x.cells[i - 1].t)
            };

            let feed = CellFeed::new(u.f, ca_in, cb_in, t_in);
            *d_cell =
                single_cell_derivatives(&self.params, &x.cells[i], feed, geom, fj_cell, u.tj0);
        }

        PfrState { cells: d_cells }
    }
}

/// Calcula el estado estacionario analítico para la concentración $C_A$ a una temperatura fija $T$.
#[must_use]
pub fn analytical_steady_state_ca(params: &ReactorParams, f: f64, ca0: f64, temp_k: f64) -> f64 {
    let ca0_clean = clean_non_negative(ca0);
    if !f.is_finite() || f <= 1e-12 || ca0_clean <= 0.0 {
        return 0.0;
    }
    let t = clean_temp_k(temp_k, 300.0);
    let k = params.factor_preexponencial_k0 * (-params.energia_activacion_sobre_r / t).exp();
    let tau = params.volumen_reactor / f;
    let denom = 1.0 + (1.0 + 4.0 * k * tau * ca0_clean).sqrt();
    (2.0 * ca0_clean) / denom
}

/// Encuentra numéricamente todos los estados estacionarios $(C_A, C_B, T, T_j)$
/// para un conjunto dado de entradas $u$ barriendo la función de balance térmico
/// de van Heerden $f(T) = Q_g(T) - Q_r(T) = 0$.
#[must_use]
pub fn find_steady_states(model: &CstrModel, u: &Inputs) -> Vec<State> {
    if !u.f.is_finite() || u.f <= 1e-12 {
        return Vec::new();
    }

    let t0 = clean_temp_k(u.t0, 300.0);
    let tj0 = clean_temp_k(u.tj0, 290.0);
    let ca0 = clean_non_negative(u.ca0);
    let cb0 = clean_non_negative(u.cb0);
    let rho_cp = model.params.densidad_proceso * model.params.cp_proceso;
    let dt_adiab = if rho_cp > 0.0 {
        ((-model.params.entalpia_reaccion).max(0.0) * ca0.min(cb0)) / rho_cp
    } else {
        0.0
    };

    // Cota termodinámica para cubrir también perturbaciones fuertes (T0 alto o Fj = 0).
    let t_min = 250.0_f64.min(t0 - 15.0).min(tj0 - 15.0).max(150.0);
    let t_max = 500.0_f64.max(t0.max(tj0) + dt_adiab + 40.0).min(1200.0);
    let steps = ((t_max - t_min) / 0.15).ceil().max(1000.0) as usize;
    let dt = (t_max - t_min) / (steps as f64);

    let mut states = Vec::new();
    let mut prev_t = t_min;
    let (g0, r0) = model.van_heerden_heat(u, t_min);
    let mut prev_f = g0 - r0;

    for i in 1..=steps {
        let t_curr = t_min + (i as f64) * dt;
        let (g, r) = model.van_heerden_heat(u, t_curr);
        let f_curr = g - r;

        let crossed = (prev_f < 0.0 && f_curr >= 0.0) || (prev_f > 0.0 && f_curr <= 0.0);
        if crossed {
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
            let (ca_root, cb_root) = model.steady_concentrations_at_temp(u, t_root);

            let fj = clean_non_negative(u.fj);
            let tj0 = clean_temp_k(u.tj0, t_root);
            let c_coolant = fj * model.params.densidad_refrigerante * model.params.cp_refrigerante;
            let tj_root = if c_coolant + model.params.coef_transferencia_ua > 0.0 {
                (c_coolant * tj0 + model.params.coef_transferencia_ua * t_root)
                    / (c_coolant + model.params.coef_transferencia_ua)
            } else {
                t_root
            };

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_stream_feed_mixes_and_dilutes_streams_accurately() {
        let ref_feed = TwoStreamFeed::reference();
        let ref_inputs = ref_feed.mix_into_inputs(0.005, 290.0);
        assert_eq!(ref_inputs, ReactorParams::default_reference_inputs());

        // Mezcla asimétrica: 3 partes A (4000 M, 320 K) + 1 parte B (2000 M, 280 K)
        let asym = TwoStreamFeed::new(0.009, 0.003, 4000.0, 2000.0, 320.0, 280.0);
        let u = asym.mix_into_inputs(0.004, 295.0);
        assert!((u.f - 0.012).abs() < 1e-12);
        assert!((u.ca0 - 3000.0).abs() < 1e-12);
        assert!((u.cb0 - 500.0).abs() < 1e-12);
        assert!((u.t0 - 310.0).abs() < 1e-12);

        // Caudal total nulo: sin NaN ni división por cero
        let zero = TwoStreamFeed::new(0.0, 0.0, 4000.0, 2000.0, 300.0, 310.0);
        let u_zero = zero.mix_into_inputs(0.005, 290.0);
        assert_eq!(u_zero.f, 0.0);
        assert!(u_zero.ca0.is_finite() && u_zero.cb0.is_finite() && u_zero.t0.is_finite());
    }

    #[test]
    fn batch_model_charges_initial_state_from_two_volumes() {
        let mut batch = BatchModel::new(ReactorParams::saponification());
        let state = batch
            .charge_two_streams(0.6, 0.4, 2000.0, 1500.0, 310.0, 290.0, 295.0)
            .expect("carga inicial válida desde Idle");
        assert_eq!(batch.phase, BatchPhase::Charging);
        assert!((state.ca - 1200.0).abs() < 1e-12);
        assert!((state.cb - 600.0).abs() < 1e-12);
        assert!((state.t - 302.0).abs() < 1e-12);
        assert_eq!(state.tj, 295.0);

        // Durante Reacting no se puede recargar
        batch.apply_op(BatchOp::StartReaction).unwrap();
        assert!(
            batch
                .charge_two_streams(0.5, 0.5, 2000.0, 2000.0, 300.0, 300.0, 295.0)
                .is_err()
        );
    }

    #[test]
    fn saponification_and_van_heerden_presets_are_valid_and_consistent() {
        let sap = ReactorParams::saponification();
        assert!(sap.validate().is_ok());
        assert_eq!(sap.factor_preexponencial_k0, 1.68e4);
        assert_eq!(sap.energia_activacion_sobre_r, 5_773.0);
        assert_eq!(sap.entalpia_reaccion, -54_000.0);

        let sap_u = ReactorParams::saponification_feed().mix_into_inputs(0.005, 293.15);
        assert!((sap_u.ca0 - 500.0).abs() < 1e-12);
        assert!((sap_u.cb0 - 500.0).abs() < 1e-12);

        let vh = ReactorParams::van_heerden_multiplicity();
        assert!(vh.validate().is_ok());
        let ss = find_steady_states(
            &CstrModel::new(vh),
            &ReactorParams::van_heerden_feed().mix_into_inputs(0.005, 290.0),
        );
        assert_eq!(ss.len(), 3);
    }

    #[test]
    fn van_heerden_handles_zero_flows_and_matches_kw_scaling() {
        let model = CstrModel::with_reference_params();
        let u_std = ReactorParams::default_reference_inputs();

        let (qg_ks, qr_ks) = model.van_heerden_heat(&u_std, 330.0);
        let (qg_kw, qr_kw) = model.van_heerden_heat_kw(&u_std, 330.0);
        let cap_kw_per_ks = (model.params.densidad_proceso
            * model.params.cp_proceso
            * model.params.volumen_reactor)
            / 1000.0;
        assert!((qg_kw - qg_ks * cap_kw_per_ks).abs() < 1e-9);
        assert!((qr_kw - qr_ks * cap_kw_per_ks).abs() < 1e-9);

        // Con caudal nulo (p. ej. modo Batch) y sin refrigerante, no debe producir NaN
        let u_zero = Inputs::new(0.0, 2000.0, 1500.0, 300.0, 0.0, 290.0);
        let (qg_z, qr_z) = model.van_heerden_heat_kw(&u_zero, 330.0);
        assert_eq!(qg_z, 0.0);
        assert_eq!(qr_z, 0.0);
        assert!(find_steady_states(&model, &u_zero).is_empty());

        // Caso asimétrico ca0 != cb0 a baja temperatura (k*tau pequeño) sin cancelación numérica
        let u_asym = Inputs::new(0.01, 2500.0, 1200.0, 300.0, 0.005, 290.0);
        let (ca_asym, cb_asym) = model.steady_concentrations_at_temp(&u_asym, 290.0);
        assert!(ca_asym.is_finite() && ca_asym <= u_asym.ca0 && ca_asym >= 0.0);
        assert!((ca_asym - cb_asym - (u_asym.ca0 - u_asym.cb0)).abs() < 1e-9);

        // Perturbación fuerte: refrigerante nulo (Fj = 0) y T0 elevada -> equilibrio > 420 K
        let u_hot = Inputs::new(0.01, 2000.0, 2000.0, 365.0, 0.0, 290.0);
        let ss_hot = find_steady_states(&model, &u_hot);
        assert_eq!(ss_hot.len(), 1);
        assert!(ss_hot[0].t > 445.0 && ss_hot[0].t < 470.0);
    }
}
