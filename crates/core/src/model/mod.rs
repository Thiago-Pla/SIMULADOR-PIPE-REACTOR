use crate::traits::Dynamics;
use crate::types::{
    BatchOp, BatchPhase, Inputs, InvalidBatchTransition, PFR_CELLS, PfrState, State, T_MIN_K,
};

const ZERO_FLOW_THRESHOLD_M3_PER_S: f64 = 1e-12;
const MIN_TEMPERATURE_BOUND_K: f64 = 150.0;
const MAX_TEMPERATURE_BOUND_K: f64 = 1200.0;
const BASE_MIN_SWEEP_TEMP_K: f64 = 250.0;
const BASE_MAX_SWEEP_TEMP_K: f64 = 500.0;
const SWEEP_MARGIN_LOWER_K: f64 = 15.0;
const SWEEP_MARGIN_UPPER_K: f64 = 40.0;
const TEMPERATURE_SCAN_STEP_K: f64 = 0.15;
const MIN_TEMPERATURE_SCAN_STEPS: usize = 1000;
const MAX_BISECTION_ITERATIONS: usize = 50;
const DEFAULT_FEED_TEMPERATURE_K: f64 = 300.0;
const DEFAULT_JACKET_TEMPERATURE_K: f64 = 290.0;
const THERMAL_POWER_CONVERSION_KW_PER_W: f64 = 1000.0;

#[derive(Debug, Clone, PartialEq)]
pub struct ReactorParams {
    pub volumen_reactor: f64,
    pub volumen_refrigerante: f64,
    pub densidad_proceso: f64,
    pub capacidad_calorifica_proceso: f64,
    pub densidad_refrigerante: f64,
    pub capacidad_calorifica_refrigerante: f64,
    pub coef_transferencia_ua: f64,
    pub entalpia_reaccion: f64,
    pub factor_preexponencial_k0: f64,
    pub energia_activacion_sobre_r: f64,
}

impl ReactorParams {
    #[must_use]
    pub const fn reference() -> Self {
        Self {
            volumen_reactor: 1.0,
            volumen_refrigerante: 0.2,
            densidad_proceso: 1000.0,
            capacidad_calorifica_proceso: 4184.0,
            densidad_refrigerante: 1000.0,
            capacidad_calorifica_refrigerante: 4184.0,
            coef_transferencia_ua: 20000.0,
            entalpia_reaccion: -200_000.0,
            factor_preexponencial_k0: 1.0e8,
            energia_activacion_sobre_r: 10_000.0,
        }
    }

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
        if self.capacidad_calorifica_proceso <= 0.0 || self.capacidad_calorifica_refrigerante <= 0.0
        {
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

    #[inline]
    #[must_use]
    // evalúa la constante cinética de Arrhenius K(t)
    pub fn reaction_rate_constant(&self, temperature_k: f64) -> f64 {
        let clamped_temperature_k = temperature_k.max(1.0);
        self.factor_preexponencial_k0
            * (-self.energia_activacion_sobre_r / clamped_temperature_k).exp()
    }

    #[inline]
    #[must_use]
    pub fn reaction_rate(
        &self,
        concentration_a: f64,
        concentration_b: f64,
        temperature_k: f64,
    ) -> f64 {
        let effective_concentration_a = concentration_a.max(0.0);
        let effective_concentration_b = concentration_b.max(0.0);
        let rate_constant = self.reaction_rate_constant(temperature_k);
        rate_constant * effective_concentration_a * effective_concentration_b
    }
}

// Alimentación por dos tuberías independientes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwoStreamFeed {
    pub caudal_volumetrico_corriente_a: f64,
    pub caudal_volumetrico_corriente_b: f64,
    pub concentracion_suministro_a: f64,
    pub concentracion_suministro_b: f64,
    pub temperatura_a: f64,
    pub temperatura_b: f64,
}

#[inline]
fn clean_non_negative(val: f64) -> f64 {
    if val.is_finite() { val.max(0.0) } else { 0.0 }
}

#[inline]
fn clean_temperature_k(val: f64, fallback: f64) -> f64 {
    // verific que val no sea entrada Nan o division por 0, si lo es devuelve temperatura por referencia
    if val.is_finite() {
        val.max(T_MIN_K)
    } else {
        fallback
    }
}

impl TwoStreamFeed {
    #[must_use]
    pub const fn new(
        caudal_volumetrico_corriente_a: f64,
        caudal_volumetrico_corriente_b: f64,
        concentracion_suministro_a: f64,
        concentracion_suministro_b: f64,
        temperatura_a: f64,
        temperatura_b: f64,
    ) -> Self {
        Self {
            caudal_volumetrico_corriente_a,
            caudal_volumetrico_corriente_b,
            concentracion_suministro_a,
            concentracion_suministro_b,
            temperatura_a,
            temperatura_b,
        }
    }

    #[must_use]
    pub const fn reference() -> Self {
        Self::new(0.005, 0.005, 4000.0, 4000.0, 300.0, 300.0)
    }

    #[must_use]
    pub fn mix_into_inputs(&self, coolant_flow_m3_per_s: f64, coolant_inlet_temp_k: f64) -> Inputs {
        let flow_a = clean_non_negative(self.caudal_volumetrico_corriente_a);
        let flow_b = clean_non_negative(self.caudal_volumetrico_corriente_b);
        let tank_ca = clean_non_negative(self.concentracion_suministro_a);
        let tank_cb = clean_non_negative(self.concentracion_suministro_b);
        let inlet_ta = clean_temperature_k(self.temperatura_a, DEFAULT_FEED_TEMPERATURE_K);
        let inlet_tb = clean_temperature_k(self.temperatura_b, DEFAULT_FEED_TEMPERATURE_K);
        let clean_coolant_flow = clean_non_negative(coolant_flow_m3_per_s);
        let clean_coolant_temp =
            clean_temperature_k(coolant_inlet_temp_k, DEFAULT_JACKET_TEMPERATURE_K);

        let total_feed_flow = flow_a + flow_b;
        if total_feed_flow <= ZERO_FLOW_THRESHOLD_M3_PER_S {
            return Inputs::new(
                0.0,
                tank_ca,
                tank_cb,
                inlet_ta,
                clean_coolant_flow,
                clean_coolant_temp,
            );
        }

        let mixed_ca0 = (flow_a * tank_ca) / total_feed_flow;
        let mixed_cb0 = (flow_b * tank_cb) / total_feed_flow;
        let mixed_t0 = (flow_a * inlet_ta + flow_b * inlet_tb) / total_feed_flow;
        Inputs::new(
            total_feed_flow,
            mixed_ca0,
            mixed_cb0,
            mixed_t0,
            clean_coolant_flow,
            clean_coolant_temp,
        )
    }
}

impl Default for TwoStreamFeed {
    fn default() -> Self {
        Self::reference()
    }
}

// Entrada de fluido de proceso a una celda individual.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellFeed {
    pub f: f64,
    pub ca0: f64,
    pub cb0: f64,
    pub t0: f64,
}

impl CellFeed {
    #[inline]
    #[must_use]
    pub const fn new(f: f64, ca0: f64, cb0: f64, t0: f64) -> Self {
        Self { f, ca0, cb0, t0 }
    }
}

// Parámetros dimensionales y de intercambio térmico de una celda individual.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellGeometry {
    pub volume_cell: f64,
    pub volume_cooling_cell: f64,
    pub heat_tranfer_coefficient: f64,
}

impl CellGeometry {
    #[inline]
    #[must_use]
    pub const fn new(
        volume_cell: f64,
        volume_cooling_cell: f64,
        heat_tranfer_coefficient: f64,
    ) -> Self {
        Self {
            volume_cell,
            volume_cooling_cell,
            heat_tranfer_coefficient,
        }
    }
}

/// Calcula la temperatura estacionaria de la chaqueta para una temperatura de reactor dada.
#[inline]
#[must_use]
pub fn steady_jacket_temperature(
    params: &ReactorParams,
    coolant_flow_m3_per_s: f64,
    coolant_inlet_temp_k: f64,
    reactor_temp_k: f64,
) -> f64 {
    let coolant_heat_capacity_rate_w_per_k = coolant_flow_m3_per_s
        * params.densidad_refrigerante
        * params.capacidad_calorifica_refrigerante;
    let total_conductance_w_per_k =
        coolant_heat_capacity_rate_w_per_k + params.coef_transferencia_ua;
    if total_conductance_w_per_k > 0.0 {
        (coolant_heat_capacity_rate_w_per_k * coolant_inlet_temp_k
            + params.coef_transferencia_ua * reactor_temp_k)
            / total_conductance_w_per_k
    } else {
        reactor_temp_k
    }
}

/// Derivadas temporales de una celda de mezcla perfecta acoplada a camisa de refrigeración.
#[must_use]
pub fn single_cell_derivatives(
    params: &ReactorParams,
    state: &State,
    feed: CellFeed,
    geometry: CellGeometry,
    coolant_flow_m3_per_s: f64,
    coolant_inlet_temp_k: f64,
) -> State {
    let concentration_a = state.ca;
    let concentration_b = state.cb;
    let reactor_temperature_k = state.t;
    let jacket_temperature_k = state.tj;

    let reaction_rate =
        params.reaction_rate(concentration_a, concentration_b, reactor_temperature_k);

    let space_velocity_per_s = if geometry.volume_cell > 0.0 {
        feed.f / geometry.volume_cell
    } else {
        0.0
    };

    let d_ca_dt = space_velocity_per_s * (feed.ca0 - concentration_a) - reaction_rate;
    let d_cb_dt = space_velocity_per_s * (feed.cb0 - concentration_b) - reaction_rate;

    // Reaction enthalpy is negative for exothermic reactions; negating it makes heat generation positive.
    let heat_generation_rate_k_per_s = (-params.entalpia_reaccion
        / (params.densidad_proceso * params.capacidad_calorifica_proceso))
        * reaction_rate;

    let jacket_heat_loss_rate_k_per_s = if geometry.volume_cell > 0.0 {
        (geometry.heat_tranfer_coefficient
            / (params.densidad_proceso
                * params.capacidad_calorifica_proceso
                * geometry.volume_cell))
            * (reactor_temperature_k - jacket_temperature_k)
    } else {
        0.0
    };

    let inflow_thermal_convection_k_per_s =
        space_velocity_per_s * (feed.t0 - reactor_temperature_k);
    let d_temperature_dt = inflow_thermal_convection_k_per_s + heat_generation_rate_k_per_s
        - jacket_heat_loss_rate_k_per_s;

    let jacket_heat_gain_rate_k_per_s = if geometry.volume_cooling_cell > 0.0 {
        (geometry.heat_tranfer_coefficient
            / (params.densidad_refrigerante
                * params.capacidad_calorifica_refrigerante
                * geometry.volume_cooling_cell))
            * (reactor_temperature_k - jacket_temperature_k)
    } else {
        0.0
    };
    let jacket_flow_convection_k_per_s = if geometry.volume_cooling_cell > 0.0 {
        (coolant_flow_m3_per_s / geometry.volume_cooling_cell)
            * (coolant_inlet_temp_k - jacket_temperature_k)
    } else {
        0.0
    };
    let d_jacket_temp_dt = jacket_flow_convection_k_per_s + jacket_heat_gain_rate_k_per_s;

    State {
        ca: d_ca_dt,
        cb: d_cb_dt,
        t: d_temperature_dt,
        tj: d_jacket_temp_dt,
    }
}

/// Modelo físico y cinético del reactor CSTR continuo.
#[derive(Debug, Clone, PartialEq)]
pub struct CstrModel {
    pub params: ReactorParams,
}

impl CstrModel {
    #[must_use]
    pub const fn new(params: ReactorParams) -> Self {
        Self { params }
    }

    #[must_use]
    pub const fn with_reference_params() -> Self {
        Self {
            params: ReactorParams::reference(),
        }
    }

    #[inline]
    #[must_use]
    pub fn reaction_rate_constant(&self, temperature_k: f64) -> f64 {
        self.params.reaction_rate_constant(temperature_k)
    }

    #[inline]
    #[must_use]
    pub fn reaction_rate(
        &self,
        concentration_a: f64,
        concentration_b: f64,
        temperature_k: f64,
    ) -> f64 {
        self.params
            .reaction_rate(concentration_a, concentration_b, temperature_k)
    }

    #[must_use]
    pub fn steady_concentrations_at_temp(&self, inputs: &Inputs, temperature_k: f64) -> (f64, f64) {
        let feed_ca0 = clean_non_negative(inputs.ca0);
        let feed_cb0 = clean_non_negative(inputs.cb0);
        if !inputs.f.is_finite() || inputs.f <= ZERO_FLOW_THRESHOLD_M3_PER_S {
            // At zero flow, limiting reactant is asymptotically depleted.
            return (
                (feed_ca0 - feed_cb0).max(0.0),
                (feed_cb0 - feed_ca0).max(0.0),
            );
        }

        let tau_residence_s: f64 = self.params.volumen_reactor / inputs.f;
        let rate_constant: f64 = self.reaction_rate_constant(temperature_k);
        let damkohler_term = rate_constant * tau_residence_s;
        if damkohler_term <= 0.0 || feed_ca0 <= 0.0 || feed_cb0 <= 0.0 {
            return (feed_ca0, feed_cb0);
        }

        let steady_state_ca = if (feed_ca0 - feed_cb0).abs() < 1e-12 {
            analytical_steady_state_ca(&self.params, inputs.f, feed_ca0, temperature_k)
        } else {
            let linear_term: f64 = 1.0 + damkohler_term * (feed_cb0 - feed_ca0);
            let discriminant = (linear_term * linear_term + 4.0 * damkohler_term * feed_ca0).sqrt();
            // Rationalized quadratic form avoids catastrophic floating-point cancellation.
            if linear_term >= 0.0 {
                (2.0 * feed_ca0) / (linear_term + discriminant)
            } else {
                (-linear_term + discriminant) / (2.0 * damkohler_term)
            }
        }
        .clamp(0.0, feed_ca0);

        let steady_state_cb = (feed_cb0 - (feed_ca0 - steady_state_ca)).clamp(0.0, feed_cb0);
        (steady_state_ca, steady_state_cb)
    }

    #[must_use]
    pub fn van_heerden_heat(&self, inputs: &Inputs, temperature_k: f64) -> (f64, f64) {
        let feed_flow = clean_non_negative(inputs.f);
        let coolant_flow = clean_non_negative(inputs.fj);
        let feed_temperature_k = clean_temperature_k(inputs.t0, temperature_k);
        let coolant_inlet_temp_k = clean_temperature_k(inputs.tj0, temperature_k);
        let rate_constant = self.reaction_rate_constant(temperature_k);

        let (steady_ca, steady_cb) = self.steady_concentrations_at_temp(inputs, temperature_k);
        let steady_reaction_rate = if feed_flow <= ZERO_FLOW_THRESHOLD_M3_PER_S {
            0.0
        } else {
            rate_constant * steady_ca * steady_cb
        };

        let steady_jacket_temp_k = steady_jacket_temperature(
            &self.params,
            coolant_flow,
            coolant_inlet_temp_k,
            temperature_k,
        );

        let heat_generation_rate_k_per_s = (-self.params.entalpia_reaccion
            / (self.params.densidad_proceso * self.params.capacidad_calorifica_proceso))
            * steady_reaction_rate;
        let heat_removal_rate_k_per_s = (feed_flow / self.params.volumen_reactor)
            * (temperature_k - feed_temperature_k)
            + (self.params.coef_transferencia_ua
                / (self.params.densidad_proceso
                    * self.params.capacidad_calorifica_proceso
                    * self.params.volumen_reactor))
                * (temperature_k - steady_jacket_temp_k);

        (heat_generation_rate_k_per_s, heat_removal_rate_k_per_s)
    }

    #[must_use]
    pub fn van_heerden_heat_kw(&self, inputs: &Inputs, temperature_k: f64) -> (f64, f64) {
        let (heat_generation_k_per_s, heat_removal_k_per_s) =
            self.van_heerden_heat(inputs, temperature_k);
        let thermal_capacity_kw_per_k_per_s = (self.params.densidad_proceso
            * self.params.capacidad_calorifica_proceso
            * self.params.volumen_reactor)
            / THERMAL_POWER_CONVERSION_KW_PER_W;
        (
            heat_generation_k_per_s * thermal_capacity_kw_per_k_per_s,
            heat_removal_k_per_s * thermal_capacity_kw_per_k_per_s,
        )
    }
}

impl Dynamics for CstrModel {
    fn deriv(&self, state: &State, inputs: &Inputs) -> State {
        let feed = CellFeed::new(inputs.f, inputs.ca0, inputs.cb0, inputs.t0);
        let geometry = CellGeometry::new(
            self.params.volumen_reactor,
            self.params.volumen_refrigerante,
            self.params.coef_transferencia_ua,
        );
        single_cell_derivatives(&self.params, state, feed, geometry, inputs.fj, inputs.tj0)
    }
}

/// Modelo físico y cinético del reactor Batch (discontinuo por lotes).
#[derive(Debug, Clone, PartialEq)]
pub struct BatchModel {
    pub params: ReactorParams,
    pub phase: BatchPhase,
}

impl BatchModel {
    #[must_use]
    pub const fn new(params: ReactorParams) -> Self {
        Self {
            params,
            phase: BatchPhase::Idle,
        }
    }

    #[must_use]
    pub const fn with_reference_params() -> Self {
        Self {
            params: ReactorParams::reference(),
            phase: BatchPhase::Idle,
        }
    }

    pub fn apply_op(&mut self, op: BatchOp) -> Result<BatchPhase, InvalidBatchTransition> {
        let next_phase = self.phase.apply_op(op)?;
        self.phase = next_phase;
        Ok(next_phase)
    }

    pub fn finish_drain(&mut self) -> Result<BatchPhase, InvalidBatchTransition> {
        let next_phase = self.phase.finish_drain()?;
        self.phase = next_phase;
        Ok(next_phase)
    }

    #[must_use]
    pub fn mixed_initial_state(
        volume_a_m3: f64,
        volume_b_m3: f64,
        tank_concentration_a_mol_per_m3: f64,
        tank_concentration_b_mol_per_m3: f64,
        inlet_temp_a_k: f64,
        inlet_temp_b_k: f64,
        initial_jacket_temp_k: f64,
    ) -> State {
        let mixed_feed = TwoStreamFeed::new(
            volume_a_m3,
            volume_b_m3,
            tank_concentration_a_mol_per_m3,
            tank_concentration_b_mol_per_m3,
            inlet_temp_a_k,
            inlet_temp_b_k,
        )
        .mix_into_inputs(0.0, initial_jacket_temp_k);

        if mixed_feed.f <= ZERO_FLOW_THRESHOLD_M3_PER_S {
            return State::new(0.0, 0.0, mixed_feed.t0, mixed_feed.tj0);
        }
        State::new(
            mixed_feed.ca0,
            mixed_feed.cb0,
            mixed_feed.t0,
            mixed_feed.tj0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn charge_two_streams(
        &mut self,
        volume_a_m3: f64,
        volume_b_m3: f64,
        tank_concentration_a_mol_per_m3: f64,
        tank_concentration_b_mol_per_m3: f64,
        inlet_temp_a_k: f64,
        inlet_temp_b_k: f64,
        initial_jacket_temp_k: f64,
    ) -> Result<State, InvalidBatchTransition> {
        if self.phase != BatchPhase::Charging {
            self.apply_op(BatchOp::Charge)?;
        }
        Ok(Self::mixed_initial_state(
            volume_a_m3,
            volume_b_m3,
            tank_concentration_a_mol_per_m3,
            tank_concentration_b_mol_per_m3,
            inlet_temp_a_k,
            inlet_temp_b_k,
            initial_jacket_temp_k,
        ))
    }

    #[inline]
    #[must_use]
    pub fn reaction_rate_constant(&self, temperature_k: f64) -> f64 {
        self.params.reaction_rate_constant(temperature_k)
    }
}

impl Dynamics for BatchModel {
    fn deriv(&self, state: &State, inputs: &Inputs) -> State {
        let feed = CellFeed::new(0.0, 0.0, 0.0, 0.0);
        let geometry = CellGeometry::new(
            self.params.volumen_reactor,
            self.params.volumen_refrigerante,
            self.params.coef_transferencia_ua,
        );
        single_cell_derivatives(&self.params, state, feed, geometry, inputs.fj, inputs.tj0)
    }
}

/// Modelo del reactor tubular de flujo pistón (PFR) discretizado en $N = 20$ celdas axiales.
#[derive(Debug, Clone, PartialEq)]
pub struct PfrModel {
    pub params: ReactorParams,
}

impl PfrModel {
    #[must_use]
    pub const fn new(params: ReactorParams) -> Self {
        Self { params }
    }

    #[must_use]
    pub const fn with_reference_params() -> Self {
        Self {
            params: ReactorParams::reference(),
        }
    }

    #[inline]
    #[must_use]
    pub fn cell_geometry(&self) -> CellGeometry {
        let cell_count = PFR_CELLS as f64;
        CellGeometry::new(
            self.params.volumen_reactor / cell_count,
            self.params.volumen_refrigerante / cell_count,
            self.params.coef_transferencia_ua / cell_count,
        )
    }
}

impl Dynamics<PfrState> for PfrModel {
    fn deriv(&self, state: &PfrState, inputs: &Inputs) -> PfrState {
        let cell_geometry = self.cell_geometry();
        let cell_coolant_flow_m3_per_s = inputs.fj / (PFR_CELLS as f64);
        let mut cell_derivatives = [State::new(0.0, 0.0, 0.0, 0.0); PFR_CELLS];

        for (cell_index, cell_derivative) in cell_derivatives.iter_mut().enumerate() {
            let (feed_ca, feed_cb, feed_temp_k) = if cell_index == 0 {
                (inputs.ca0, inputs.cb0, inputs.t0)
            } else {
                let previous_cell = &state.cells[cell_index - 1];
                (previous_cell.ca, previous_cell.cb, previous_cell.t)
            };

            let feed = CellFeed::new(inputs.f, feed_ca, feed_cb, feed_temp_k);
            *cell_derivative = single_cell_derivatives(
                &self.params,
                &state.cells[cell_index],
                feed,
                cell_geometry,
                cell_coolant_flow_m3_per_s,
                inputs.tj0,
            );
        }

        PfrState {
            cells: cell_derivatives,
        }
    }
}

/// Concentración analítica de estado estacionario para el reactivo limitante a temperatura fija.
#[must_use]
pub fn analytical_steady_state_ca(
    params: &ReactorParams,
    feed_flow_m3_per_s: f64,
    feed_concentration_a: f64,
    temperature_k: f64,
) -> f64 {
    let clean_feed_ca0 = clean_non_negative(feed_concentration_a);
    if !feed_flow_m3_per_s.is_finite()
        || feed_flow_m3_per_s <= ZERO_FLOW_THRESHOLD_M3_PER_S
        || clean_feed_ca0 <= 0.0
    {
        return 0.0;
    }
    let clean_temperature_k = clean_temperature_k(temperature_k, DEFAULT_FEED_TEMPERATURE_K);
    let rate_constant = params.reaction_rate_constant(clean_temperature_k);
    let residence_time_tau_s = params.volumen_reactor / feed_flow_m3_per_s;
    let rationalized_denominator =
        1.0 + (1.0 + 4.0 * rate_constant * residence_time_tau_s * clean_feed_ca0).sqrt();
    (2.0 * clean_feed_ca0) / rationalized_denominator
}

fn bisection_van_heerden_root(
    model: &CstrModel,
    inputs: &Inputs,
    mut bracket_lower_temp_k: f64,
    mut bracket_upper_temp_k: f64,
) -> f64 {
    for _ in 0..MAX_BISECTION_ITERATIONS {
        let midpoint_temp_k = 0.5 * (bracket_lower_temp_k + bracket_upper_temp_k);
        let (mid_heat_gen, mid_heat_rem) = model.van_heerden_heat(inputs, midpoint_temp_k);
        let mid_net_heat = mid_heat_gen - mid_heat_rem;

        let (lower_heat_gen, lower_heat_rem) = model.van_heerden_heat(inputs, bracket_lower_temp_k);
        let lower_net_heat = lower_heat_gen - lower_heat_rem;

        if lower_net_heat * mid_net_heat <= 0.0 {
            bracket_upper_temp_k = midpoint_temp_k;
        } else {
            bracket_lower_temp_k = midpoint_temp_k;
        }
    }
    0.5 * (bracket_lower_temp_k + bracket_upper_temp_k)
}

/// Encuentra todos los estados estacionarios $(C_A, C_B, T, T_j)$ mediante el balance térmico de Van Heerden.
#[must_use]
pub fn find_steady_states(model: &CstrModel, inputs: &Inputs) -> Vec<State> {
    if !inputs.f.is_finite() || inputs.f <= ZERO_FLOW_THRESHOLD_M3_PER_S {
        return Vec::new();
    }

    let feed_temperature_k = clean_temperature_k(inputs.t0, DEFAULT_FEED_TEMPERATURE_K);
    let jacket_inlet_temp_k = clean_temperature_k(inputs.tj0, DEFAULT_JACKET_TEMPERATURE_K);
    let feed_concentration_a = clean_non_negative(inputs.ca0);
    let feed_concentration_b = clean_non_negative(inputs.cb0);
    let volumetric_heat_capacity_j_per_m3_k =
        model.params.densidad_proceso * model.params.capacidad_calorifica_proceso;
    let adiabatic_temperature_rise_k = if volumetric_heat_capacity_j_per_m3_k > 0.0 {
        ((-model.params.entalpia_reaccion).max(0.0)
            * feed_concentration_a.min(feed_concentration_b))
            / volumetric_heat_capacity_j_per_m3_k
    } else {
        0.0
    };

    let min_sweep_temp_k = BASE_MIN_SWEEP_TEMP_K
        .min(feed_temperature_k - SWEEP_MARGIN_LOWER_K)
        .min(jacket_inlet_temp_k - SWEEP_MARGIN_LOWER_K)
        .max(MIN_TEMPERATURE_BOUND_K);
    let max_sweep_temp_k = BASE_MAX_SWEEP_TEMP_K
        .max(
            feed_temperature_k.max(jacket_inlet_temp_k)
                + adiabatic_temperature_rise_k
                + SWEEP_MARGIN_UPPER_K,
        )
        .min(MAX_TEMPERATURE_BOUND_K);
    let scan_steps = ((max_sweep_temp_k - min_sweep_temp_k) / TEMPERATURE_SCAN_STEP_K)
        .ceil()
        .max(MIN_TEMPERATURE_SCAN_STEPS as f64) as usize;
    let sweep_dt = (max_sweep_temp_k - min_sweep_temp_k) / (scan_steps as f64);

    let mut steady_states = Vec::new();
    let mut prev_temp_k = min_sweep_temp_k;
    let (initial_heat_gen, initial_heat_rem) = model.van_heerden_heat(inputs, min_sweep_temp_k);
    let mut prev_net_heat = initial_heat_gen - initial_heat_rem;

    for i in 1..=scan_steps {
        let current_temp_k = min_sweep_temp_k + (i as f64) * sweep_dt;
        let (current_heat_gen, current_heat_rem) = model.van_heerden_heat(inputs, current_temp_k);
        let current_net_heat = current_heat_gen - current_heat_rem;

        let sign_crossed = (prev_net_heat < 0.0 && current_net_heat >= 0.0)
            || (prev_net_heat > 0.0 && current_net_heat <= 0.0);

        if sign_crossed {
            let root_temp_k =
                bisection_van_heerden_root(model, inputs, prev_temp_k, current_temp_k);
            let (root_ca, root_cb) = model.steady_concentrations_at_temp(inputs, root_temp_k);
            let root_coolant_flow = clean_non_negative(inputs.fj);
            let root_jacket_inlet_temp = clean_temperature_k(inputs.tj0, root_temp_k);
            let root_jacket_temp = steady_jacket_temperature(
                &model.params,
                root_coolant_flow,
                root_jacket_inlet_temp,
                root_temp_k,
            );

            steady_states.push(State {
                ca: root_ca,
                cb: root_cb,
                t: root_temp_k,
                tj: root_jacket_temp,
            });
        }
        prev_net_heat = current_net_heat;
        prev_temp_k = current_temp_k;
    }

    steady_states
}

/// Evalúa los residuos dimensionales de conservación de materia y energía.
#[must_use]
pub fn conservation_residuals(
    model: &CstrModel,
    state: &State,
    inputs: &Inputs,
) -> (f64, f64, f64, f64) {
    let derivatives = model.deriv(state, inputs);

    let mass_residual_a = model.params.volumen_reactor * derivatives.ca;
    let mass_residual_b = model.params.volumen_reactor * derivatives.cb;
    let energy_residual_reactor = model.params.densidad_proceso
        * model.params.capacidad_calorifica_proceso
        * model.params.volumen_reactor
        * derivatives.t;
    let energy_residual_jacket = model.params.densidad_refrigerante
        * model.params.capacidad_calorifica_refrigerante
        * model.params.volumen_refrigerante
        * derivatives.tj;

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
        let mut batch = BatchModel::new(ReactorParams::reference());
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
    fn van_heerden_handles_zero_flows_and_matches_kw_scaling() {
        let model = CstrModel::with_reference_params();
        let u_std = ReactorParams::default_reference_inputs();

        let (qg_ks, qr_ks) = model.van_heerden_heat(&u_std, 330.0);
        let (qg_kw, qr_kw) = model.van_heerden_heat_kw(&u_std, 330.0);
        let cap_kw_per_ks = (model.params.densidad_proceso
            * model.params.capacidad_calorifica_proceso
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
