use core::model::*;
use core::*;

/// Modelo isotérmico simplificado que fuerza temperatura fija T para contrastar
/// con la solución analítica cuadrática exacta.
struct IsothermalCstrModel {
    model: CstrModel,
    fixed_t: f64,
}

impl Dynamics for IsothermalCstrModel {
    fn deriv(&self, x: &State, u: &Inputs) -> State {
        let mut deriv = self.model.deriv(
            &State {
                ca: x.ca,
                cb: x.cb,
                t: self.fixed_t,
                tj: self.fixed_t,
            },
            u,
        );
        deriv.t = 0.0;
        deriv.tj = 0.0;
        deriv
    }
}

/// Modelo Batch forzado a condición isotérmica fijando dT/dt = 0 y dTj/dt = 0
/// para validar contra soluciones analíticas exactas de cinética química.
struct IsothermalBatchModel {
    model: BatchModel,
    fixed_t: f64,
}

impl Dynamics for IsothermalBatchModel {
    fn deriv(&self, x: &State, u: &Inputs) -> State {
        let mut deriv = self.model.deriv(
            &State {
                ca: x.ca,
                cb: x.cb,
                t: self.fixed_t,
                tj: self.fixed_t,
            },
            u,
        );
        deriv.t = 0.0;
        deriv.tj = 0.0;
        deriv
    }
}

#[test]
fn test_reference_params_validation() {
    let params = ReactorParams::reference();
    assert!(params.validate().is_ok());

    let mut invalid_params = params.clone();
    invalid_params.volumen_reactor = -1.0;
    assert!(invalid_params.validate().is_err());
}

#[test]
fn test_symmetry_ca_cb() {
    let model = CstrModel::with_reference_params();
    let u = ReactorParams::default_reference_inputs();
    let state = State::new(1500.0, 1500.0, 310.0, 300.0);
    let deriv = model.deriv(&state, &u);
    assert!((deriv.ca - deriv.cb).abs() < 1e-14);
}

/// Tarea A: Test de estado estacionario analítico a T fija (cuadrática con CA0 = CB0).
/// El simulador converge a ese valor con error relativo < 10^-6, y deriv ≈ 0 en ese punto.
#[test]
fn test_analytical_steady_state_convergence() {
    let model = CstrModel::with_reference_params();
    let u = ReactorParams::default_reference_inputs();
    let fixed_t = 320.0; // K

    let ca_expected = analytical_steady_state_ca(&model.params, u.f, u.ca0, fixed_t);
    assert!(ca_expected > 0.0 && ca_expected < u.ca0);

    let iso_model = IsothermalCstrModel {
        model: model.clone(),
        fixed_t,
    };

    // Estado inicial perturbado
    let mut x = State::new(u.ca0, u.cb0, fixed_t, fixed_t);
    let dt = 0.1; // 0.1 s según especificación
    let total_time_s = 1500.0; // 15 tiempos de residencia (tau = 100 s)
    let total_steps = (total_time_s / dt) as usize;

    for _ in 0..total_steps {
        x = rk4_step(&iso_model, &x, &u, dt);
    }

    // 1. Verificar error relativo < 10^-6
    let rel_error = (x.ca - ca_expected).abs() / ca_expected;
    assert!(
        rel_error < 1.0e-6,
        "Error relativo {} supera 10^-6 (ca_sim = {}, ca_expected = {})",
        rel_error,
        x.ca,
        ca_expected
    );

    // 2. Verificar que la derivada en ese punto es prácticamente cero (|deriv| < 10^-6)
    let deriv = iso_model.deriv(&x, &u);
    assert!(
        deriv.ca.abs() < 1.0e-6,
        "La derivada dCa/dt en el estado estacionario ({}) no es ≈ 0",
        deriv.ca
    );
}

/// Tarea A: Test de balances de materia y energía en régimen estacionario.
#[test]
fn test_conservation_laws_at_steady_state() {
    let model = CstrModel::with_reference_params();
    let u = ReactorParams::default_reference_inputs();

    let steady_states = find_steady_states(&model, &u);
    assert!(
        !steady_states.is_empty(),
        "Debe haber al menos un estado estacionario"
    );

    for ss in &steady_states {
        let (res_a, res_b, res_reac, res_jkt) = conservation_residuals(&model, ss, &u);

        // Residuos molares en régimen permanente
        assert!(
            res_a.abs() < 1.0e-6,
            "Residuo de masa A ({}) debe ser < 10^-6",
            res_a
        );
        assert!(
            res_b.abs() < 1.0e-6,
            "Residuo de masa B ({}) debe ser < 10^-6",
            res_b
        );

        // Residuos térmicos en régimen permanente (potencia en W)
        assert!(
            res_reac.abs() < 1.0e-3,
            "Residuo térmico en reactor ({}) debe ser < 10^-3 W",
            res_reac
        );
        assert!(
            res_jkt.abs() < 1.0e-3,
            "Residuo térmico en chaqueta ({}) debe ser < 10^-3 W",
            res_jkt
        );
    }
}

/// Tarea A: Encontrar los puntos estacionarios múltiples para que B sepa qué barrer.
/// Valida que existan 3 estados estacionarios para Fj = 0.005 m³/s (5 L/s).
#[test]
fn test_multiplicity_and_hysteresis_points() {
    let model = CstrModel::with_reference_params();
    let u = ReactorParams::default_reference_inputs();

    let states = find_steady_states(&model, &u);
    assert_eq!(
        states.len(),
        3,
        "Deben existir 3 estados estacionarios (ignición, inestable, extinción)"
    );

    let t_cold = states[0].t;
    let t_unstable = states[1].t;
    let t_hot = states[2].t;

    assert!(
        t_cold < t_unstable && t_unstable < t_hot,
        "Las temperaturas deben cumplir T_frio < T_inestable < T_caliente"
    );

    // Verificamos rangos físicos esperados
    // Estado frío (extinto): ~305.9 K
    assert!(
        (t_cold - 305.9).abs() < 1.5,
        "T frío inesperado: {}",
        t_cold
    );
    // Estado intermedio inestable: ~322.7 K
    assert!(
        (t_unstable - 322.7).abs() < 1.5,
        "T inestable inesperado: {}",
        t_unstable
    );
    // Estado caliente (ignitado): ~356.3 K
    assert!(
        (t_hot - 356.3).abs() < 1.5,
        "T caliente inesperado: {}",
        t_hot
    );

    // Las concentraciones de salida deben reflejar alta conversión en caliente y baja en frío
    assert!(
        states[0].ca > 1500.0,
        "En estado frío debe haber baja conversión"
    );
    assert!(
        states[2].ca < 600.0,
        "En estado caliente debe haber alta conversión"
    );
}

#[test]
fn test_batch_stoichiometric_invariant() {
    let model = BatchModel::with_reference_params();
    let u = Inputs::new(0.0, 0.0, 0.0, 0.0, 0.005, 290.0);

    // Condición inicial: CA0 != CB0 para verificar que la diferencia se conserva
    let ca0 = 2000.0;
    let cb0 = 1200.0;
    let initial_diff = ca0 - cb0; // 800.0 mol/m^3

    let mut state = State::new(ca0, cb0, 310.0, 300.0);
    let dt: f64 = 0.05;
    let total_time: f64 = 50.0; // 1000 pasos
    let steps = (total_time / dt).round() as usize;

    for _ in 0..steps {
        // En cada instante, dCA/dt == dCB/dt == -r
        let deriv = model.deriv(&state, &u);
        assert!(
            (deriv.ca - deriv.cb).abs() < 1e-14,
            "Las derivadas dCA/dt y dCB/dt deben ser exactamente iguales"
        );

        state = sim::rk4_step(&model, &state, &u, dt);

        let current_diff = state.ca - state.cb;
        assert!(
            (current_diff - initial_diff).abs() < 1e-11,
            "El invariante CA - CB se desvió: diff={current_diff}, esperado={initial_diff}"
        );
    }

    // Aseguramos que la reacción efectivamente ocurrió (CA disminuyó significativamente)
    assert!(
        state.ca < ca0 - 50.0,
        "La reacción debe haber avanzado: CA final={}",
        state.ca
    );
}

#[test]
fn test_batch_isothermal_equal_initial_concentrations() {
    let fixed_t = 310.0;
    let base_model = BatchModel::with_reference_params();
    let k = base_model.reaction_rate_constant(fixed_t);
    let model = IsothermalBatchModel {
        model: base_model,
        fixed_t,
    };

    let u = Inputs::new(0.0, 0.0, 0.0, 0.0, 0.0, 290.0);
    let ca0 = 2000.0;
    let mut state = State::new(ca0, ca0, fixed_t, fixed_t);

    let dt: f64 = 0.05;
    let total_time: f64 = 60.0;
    let steps = (total_time / dt).round() as usize;

    let mut t = 0.0;
    for _ in 0..steps {
        state = sim::rk4_step(&model, &state, &u, dt);
        t += dt;

        // Solución analítica exacta de segundo orden: 1/CA - 1/CA0 = k*t => CA = 1 / (1/CA0 + k*t)
        let exact_ca = 1.0 / ((1.0 / ca0) + k * t);

        let rel_error = (state.ca - exact_ca).abs() / exact_ca;
        assert!(
            rel_error < 1e-6,
            "Error relativo superó 1e-6 en t={t} s: sim={}, analitico={}, err_rel={}",
            state.ca,
            exact_ca,
            rel_error
        );
        // Además CA debe ser igual a CB
        assert!(
            (state.ca - state.cb).abs() < 1e-12,
            "CA y CB deben ser iguales en todo instante"
        );
    }

    // Comprobamos conversión apreciable al final de la corrida
    assert!(
        state.ca < 1850.0,
        "La concentración debió disminuir según la cinética"
    );
}

#[test]
fn test_batch_isothermal_unequal_initial_concentrations() {
    let fixed_t = 310.0;
    let base_model = BatchModel::with_reference_params();
    let k = base_model.reaction_rate_constant(fixed_t);
    let model = IsothermalBatchModel {
        model: base_model,
        fixed_t,
    };

    let u = Inputs::new(0.0, 0.0, 0.0, 0.0, 0.0, 290.0);
    let ca0 = 2000.0;
    let cb0 = 1200.0;
    let delta0 = cb0 - ca0; // -800.0 mol/m^3

    let mut state = State::new(ca0, cb0, fixed_t, fixed_t);

    let dt: f64 = 0.05;
    let total_time: f64 = 60.0;
    let steps = (total_time / dt).round() as usize;

    let mut t = 0.0;
    for _ in 0..steps {
        state = sim::rk4_step(&model, &state, &u, dt);
        t += dt;

        // Solución analítica exacta de segundo orden para CA0 != CB0:
        // ln((CB * CA0) / (CA * CB0)) = (CB0 - CA0) * k * t
        let lhs = ((state.cb * ca0) / (state.ca * cb0)).ln();
        let rhs = delta0 * k * t;

        let abs_error = (lhs - rhs).abs();
        assert!(
            abs_error < 1e-6,
            "Error en relación analítica ln((CB*CA0)/(CA*CB0)) en t={t} s: lhs={lhs}, rhs={rhs}, err={abs_error}"
        );

        // Además, el invariante CA - CB = CA0 - CB0 debe mantenerse exacto
        assert!(
            ((state.ca - state.cb) - (ca0 - cb0)).abs() < 1e-11,
            "El invariante CA - CB debe conservarse"
        );
    }

    // Comprobamos que hubo conversión apreciable
    assert!(
        state.ca < ca0 - 50.0,
        "La concentración de A debe haber disminuido"
    );
    assert!(
        state.cb < cb0 - 50.0,
        "La concentración de B debe haber disminuido"
    );
}

#[test]
fn test_batch_matches_cstr_with_zero_flow() {
    let params = ReactorParams::reference();
    let batch = BatchModel::new(params.clone());
    let cstr = CstrModel::new(params);

    // Entradas con caudal f = 0.0 para el CSTR
    let u_cstr_zero_f = Inputs::new(0.0, 2000.0, 1500.0, 305.0, 0.005, 290.0);
    // Para el Batch, f se fuerza internamente a 0.0
    let u_batch = Inputs::new(999.0, 2000.0, 1500.0, 305.0, 0.005, 290.0);

    // Probamos en múltiples puntos de estado (frío, tibio, caliente)
    let test_states = [
        State::new(2000.0, 1500.0, 295.0, 290.0),
        State::new(1000.0, 500.0, 330.0, 310.0),
        State::new(200.0, 100.0, 370.0, 340.0),
    ];

    for s in &test_states {
        let deriv_batch = batch.deriv(s, &u_batch);
        let deriv_cstr = cstr.deriv(s, &u_cstr_zero_f);

        assert!(
            (deriv_batch.ca - deriv_cstr.ca).abs() < 1e-15,
            "dCA/dt difiere entre Batch y CSTR con F=0"
        );
        assert!(
            (deriv_batch.cb - deriv_cstr.cb).abs() < 1e-15,
            "dCB/dt difiere entre Batch y CSTR con F=0"
        );
        assert!(
            (deriv_batch.t - deriv_cstr.t).abs() < 1e-15,
            "dT/dt difiere entre Batch y CSTR con F=0"
        );
        assert!(
            (deriv_batch.tj - deriv_cstr.tj).abs() < 1e-15,
            "dTj/dt difiere entre Batch y CSTR con F=0"
        );
    }

    // Integramos ambos durante varios pasos y verificamos que sus trayectorias coinciden exactamente
    let mut state_batch = test_states[0];
    let mut state_cstr = test_states[0];
    let dt = 0.1;

    for _ in 0..100 {
        state_batch = sim::rk4_step(&batch, &state_batch, &u_batch, dt);
        state_cstr = sim::rk4_step(&cstr, &state_cstr, &u_cstr_zero_f, dt);

        assert!(
            (state_batch.ca - state_cstr.ca).abs() < 1e-12,
            "CA divergió entre Batch y CSTR F=0"
        );
        assert!(
            (state_batch.cb - state_cstr.cb).abs() < 1e-12,
            "CB divergió entre Batch y CSTR F=0"
        );
        assert!(
            (state_batch.t - state_cstr.t).abs() < 1e-12,
            "T divergió entre Batch y CSTR F=0"
        );
        assert!(
            (state_batch.tj - state_cstr.tj).abs() < 1e-12,
            "Tj divergió entre Batch y CSTR F=0"
        );
    }
}

#[test]
fn test_batch_phase_valid_transitions_and_rejections() {
    let mut model = BatchModel::with_reference_params();
    assert_eq!(model.phase, BatchPhase::Idle);

    // 1. Intentos inválidos desde Idle:
    let err_start = model.apply_op(BatchOp::StartReaction).unwrap_err();
    assert_eq!(err_start.current, BatchPhase::Idle);
    assert_eq!(err_start.op, BatchOp::StartReaction);

    let err_drain = model.apply_op(BatchOp::Drain).unwrap_err();
    assert_eq!(err_drain.current, BatchPhase::Idle);
    assert_eq!(err_drain.op, BatchOp::Drain);

    // El estado sigue siendo Idle
    assert_eq!(model.phase, BatchPhase::Idle);

    // 2. Transición válida: Idle -> Charge -> Charging
    assert_eq!(
        model.apply_op(BatchOp::Charge).unwrap(),
        BatchPhase::Charging
    );
    assert_eq!(model.phase, BatchPhase::Charging);

    // Intentos inválidos desde Charging:
    assert!(model.apply_op(BatchOp::Charge).is_err());
    assert!(model.apply_op(BatchOp::Drain).is_err());

    // 3. Transición válida: Charging -> StartReaction -> Reacting
    assert_eq!(
        model.apply_op(BatchOp::StartReaction).unwrap(),
        BatchPhase::Reacting
    );
    assert_eq!(model.phase, BatchPhase::Reacting);

    // Intentos inválidos desde Reacting:
    assert!(model.apply_op(BatchOp::Charge).is_err());
    assert!(model.apply_op(BatchOp::StartReaction).is_err());

    // 4. Transición válida: Reacting -> Drain -> Draining
    assert_eq!(
        model.apply_op(BatchOp::Drain).unwrap(),
        BatchPhase::Draining
    );
    assert_eq!(model.phase, BatchPhase::Draining);

    // Intentos inválidos desde Draining:
    assert!(model.apply_op(BatchOp::StartReaction).is_err());
    assert!(model.apply_op(BatchOp::Drain).is_err());

    // 5. Finalizar descarga: Draining -> finish_drain -> Idle
    assert_eq!(model.finish_drain().unwrap(), BatchPhase::Idle);
    assert_eq!(model.phase, BatchPhase::Idle);

    // 6. Ciclo con recarga inmediata: Idle -> Charge -> StartReaction -> Drain -> Charge
    assert_eq!(
        model.apply_op(BatchOp::Charge).unwrap(),
        BatchPhase::Charging
    );
    assert_eq!(
        model.apply_op(BatchOp::StartReaction).unwrap(),
        BatchPhase::Reacting
    );
    assert_eq!(
        model.apply_op(BatchOp::Drain).unwrap(),
        BatchPhase::Draining
    );
    assert_eq!(
        model.apply_op(BatchOp::Charge).unwrap(),
        BatchPhase::Charging
    );
}

/// Wrapper local que fuerza dT/dt = 0 y dTj/dt = 0 en cada celda del PFR,
/// para validar la concentración contra la recurrencia analítica isotérmica
/// sin modificar la API de producción de `PfrModel`.
struct IsothermalPfrModel {
    model: core::model::PfrModel,
}

impl core::traits::Dynamics<core::types::PfrState> for IsothermalPfrModel {
    fn deriv(&self, x: &core::types::PfrState, u: &core::types::Inputs) -> core::types::PfrState {
        let mut d = self.model.deriv(x, u);
        for cell in d.cells.iter_mut() {
            cell.t = 0.0;
            cell.tj = 0.0;
        }
        d
    }
}

/// Recurrencia analítica exacta para un CSTR de segundo orden A+B→P con CA0=CB0=C0.
///
/// Balance en estado estacionario en la celda i (volumen V_cell, caudal F):
///   0 = F·(C[i-1] - C[i]) - k·C[i]²·V_cell
/// Con α = k·V_cell/F = k·τ/N, la raíz positiva es:
///   C[i] = (−1 + √(1 + 4α·C[i−1])) / (2α)
fn pfr_recurrence(c0: f64, alpha: f64, n: usize) -> Vec<f64> {
    let mut c = vec![c0; n + 1];
    for i in 1..=n {
        c[i] = (-1.0 + (1.0 + 4.0 * alpha * c[i - 1]).sqrt()) / (2.0 * alpha);
    }
    c
}

#[test]
fn test_pfr_celda_a_celda_vs_recurrencia_analitica() {
    use core::sim;
    use core::types::{PFR_CELLS, PfrState};

    // ── Parámetros ────────────────────────────────────────────────────────────
    // Usamos entalpia_reaccion = 0 para que el sistema sea genuinamente
    // isotérmico sin necesitar el wrapper (el wrapper es una segunda red de
    // seguridad; con ΔH=0 las derivadas de T ya son ~0 de por sí).
    let mut params = core::model::ReactorParams::reference();
    params.entalpia_reaccion = 0.0;

    let u = core::model::ReactorParams::default_reference_inputs();
    // CA0 = CB0 = 2000 mol/m³, F = 0.01 m³/s, V = 1.0 m³ → τ = 100 s
    let c0 = u.ca0; // = 2000.0 mol/m³
    let t_fixed = u.t0; // 300 K — temperatura de operación fija

    let pfr_raw = core::model::PfrModel { params };
    let model = IsothermalPfrModel { model: pfr_raw };

    // ── Estado inicial: todas las celdas con la concentración de alimentación ─
    let x0 = PfrState {
        cells: [State::new(c0, c0, t_fixed, t_fixed); PFR_CELLS],
    };

    // ── Integración hasta estado estacionario ─────────────────────────────────
    // τ_total = V/F = 100 s; simulamos 20·τ = 2000 s con dt = 0.1 s
    let dt = 0.1_f64;
    let steps = 20_000_usize; // 20·τ = 2000 s
    let mut x = x0;
    for _ in 0..steps {
        x = sim::rk4_step(&model, &x, &u, dt);
    }

    // ── Cálculo de k en T_fixed usando los params de referencia ───────────────
    // k(T) = k0 · exp(−Ea/R / T)
    let k = params_k(&model.model.params, t_fixed);

    // α = k · (V/N) / F = k · τ / N
    let v_cell = model.model.params.volumen_reactor / PFR_CELLS as f64;
    let alpha = k * v_cell / u.f;

    // ── Recurrencia analítica ─────────────────────────────────────────────────
    let c_analitica = pfr_recurrence(c0, alpha, PFR_CELLS);

    // ── Comparar celda a celda ────────────────────────────────────────────────
    for i in 0..PFR_CELLS {
        let c_sim = x.cells[i].ca;
        let c_ref = c_analitica[i + 1]; // índice 0 es C0 (alimentación)
        let err_rel = (c_sim - c_ref).abs() / c_ref;
        assert!(
            err_rel < 1e-6,
            "Celda {i}: c_sim={c_sim:.6}, c_ref={c_ref:.6}, error_rel={err_rel:.2e} ≥ 1e-6"
        );
    }
}

/// Devuelve la constante cinética k(T) = k0 · exp(−Ea/R / T).
fn params_k(p: &core::model::ReactorParams, t: f64) -> f64 {
    p.factor_preexponencial_k0 * (-p.energia_activacion_sobre_r / t).exp()
}

#[test]
fn test_pfr_vs_flujo_piston_cota_discretizacion() {
    use core::sim;
    use core::types::{PFR_CELLS, PfrState};

    let mut params = core::model::ReactorParams::reference();
    params.entalpia_reaccion = 0.0;

    let u = core::model::ReactorParams::default_reference_inputs();
    let c0 = u.ca0; // 2000.0 mol/m³
    let t_fixed = u.t0; // 300 K

    let pfr_raw = core::model::PfrModel { params };
    let model = IsothermalPfrModel { model: pfr_raw };

    let x0 = PfrState {
        cells: [State::new(c0, c0, t_fixed, t_fixed); PFR_CELLS],
    };

    let dt = 0.1_f64;
    let steps = 20_000_usize; // 2000 s ≈ 20·tau
    let mut x = x0;
    for _ in 0..steps {
        x = sim::rk4_step(&model, &x, &u, dt);
    }

    let c_salida = x.cells[PFR_CELLS - 1].ca;

    let k = params_k(&model.model.params, t_fixed);
    let tau = model.model.params.volumen_reactor / u.f;
    let da = k * c0 * tau;

    // Solución analítica continua de flujo pistón puro (segundo orden equimolar):
    // C_piston = C0 / (1 + Da)
    let c_piston = c0 / (1.0 + da);

    // Cota teórica de error relativo de discretización en cascada de N tanques:
    // E_N = [Da * ln(1 + Da)] / [N * (1 + Da)]
    let n = PFR_CELLS as f64;
    let e_n = (da * (1.0 + da).ln()) / (n * (1.0 + da));

    let err_rel = (c_salida - c_piston).abs() / c_piston;

    assert!(
        err_rel < 1.1 * e_n,
        "Error relativo ({err_rel:.4e}) superó la cota 1.1 * E_N ({:.4e})",
        1.1 * e_n
    );
}

#[test]
fn test_pfr_convergencia_espacial_orden_uno() {
    let u = core::model::ReactorParams::default_reference_inputs();
    let params = core::model::ReactorParams::reference();
    let c0 = u.ca0; // 2000.0 mol/m³
    let t_fixed = u.t0; // 300 K

    let k = params_k(&params, t_fixed);
    let tau = params.volumen_reactor / u.f;
    let k_tau = k * tau;
    let da = k * c0 * tau;

    // Concentración de salida continua del PFR ideal:
    let c_piston = c0 / (1.0 + da);

    // Salida para N celdas usando la función de recurrencia pfr_recurrence:
    // alpha = k * (V/N) / F = k_tau / N
    let outlet_for_n = |n: usize| -> f64 {
        let alpha = k_tau / (n as f64);
        let c = pfr_recurrence(c0, alpha, n);
        c[n]
    };

    let c_10 = outlet_for_n(10);
    let c_20 = outlet_for_n(20);
    let c_40 = outlet_for_n(40);

    let err_10 = (c_10 - c_piston).abs();
    let err_20 = (c_20 - c_piston).abs();
    let err_40 = (c_40 - c_piston).abs();

    // Verificamos que el error se reduzca aproximadamente a la mitad al duplicar N:
    // ratio = err(N) / err(2N) ≈ 2.0 (convergencia de orden 1)
    let ratio_10_20 = err_10 / err_20;
    let ratio_20_40 = err_20 / err_40;

    assert!(
        (ratio_10_20 - 2.0).abs() < 0.2,
        "Ratio err_10/err_20={ratio_10_20:.3} se desvió del orden 1 esperado (~2.0)"
    );
    assert!(
        (ratio_20_40 - 2.0).abs() < 0.2,
        "Ratio err_20/err_40={ratio_20_40:.3} se desvió del orden 1 esperado (~2.0)"
    );
}

#[test]
fn test_stoichiometric_invariant_cstr_and_pfr_two_stream() {
    //valida que Fa/Fb que (Ca0 - Ca) = (Cb0 - Cb)
    use core::sim;
    use core::types::{PFR_CELLS, PfrState};

    let params = ReactorParams::saponification();
    // Alimentación bicomponente asimétrica: FA != FB
    let feed = TwoStreamFeed::new(0.006, 0.004, 1500.0, 1000.0, 305.0, 295.0);
    let u = feed.mix_into_inputs(0.005, 293.15);

    let cstr = CstrModel::new(params.clone());
    let mut x_cstr = State::new(u.ca0, u.cb0, u.t0, 295.0);
    let dt = 0.1;

    for step in 0..300 {
        x_cstr = sim::rk4_step(&cstr, &x_cstr, &u, dt);
        let consumed_a = u.ca0 - x_cstr.ca;
        let consumed_b = u.cb0 - x_cstr.cb;
        assert!(
            (consumed_a - consumed_b).abs() < 1e-11,
            "CSTR paso {step}: desviación estequiométrica {}",
            (consumed_a - consumed_b).abs()
        );
    }
    assert!(x_cstr.ca < u.ca0 - 1.0, "Debe existir reacción en CSTR");

    let pfr = PfrModel::new(params);
    let mut x_pfr = PfrState::uniform(State::new(u.ca0, u.cb0, u.t0, 295.0));

    for step in 0..300 {
        x_pfr = sim::rk4_step(&pfr, &x_pfr, &u, dt);
        for (i, cell) in x_pfr.cells.iter().enumerate() {
            let consumed_a = u.ca0 - cell.ca;
            let consumed_b = u.cb0 - cell.cb;
            assert!(
                (consumed_a - consumed_b).abs() < 1e-11,
                "PFR celda {i}, paso {step}: desviación {}",
                (consumed_a - consumed_b).abs()
            );
        }
    }
    assert!(
        x_pfr.cells[PFR_CELLS - 1].ca < u.ca0 - 1.0,
        "Debe existir reacción en PFR"
    );
}

#[test]
fn test_adiabatic_invariant_batch_and_pfr() {
    use core::sim;
    use core::types::{PFR_CELLS, PfrState};

    let mut params = ReactorParams::reference();
    params.coef_transferencia_ua = 0.0; // Condición estrictamente adiabática (UA = 0)
    let heat_coeff = (-params.entalpia_reaccion) / (params.densidad_proceso * params.cp_proceso);

    let feed = TwoStreamFeed::new(0.005, 0.005, 2000.0, 2000.0, 310.0, 310.0);
    let u = feed.mix_into_inputs(0.0, 290.0);

    // 1. Batch adiabático
    let batch = BatchModel::new(params.clone());
    let mut x_batch = State::new(u.ca0, u.cb0, u.t0, 290.0);
    let dt = 0.05;
    for step in 0..800 {
        x_batch = sim::rk4_step(&batch, &x_batch, &u, dt);
        let dt_expected = heat_coeff * (u.ca0 - x_batch.ca);
        let dt_actual = x_batch.t - u.t0;
        assert!(
            (dt_actual - dt_expected).abs() < 1e-10,
            "Batch adiabático paso {step}: dT_actual={dt_actual}, dT_esperado={dt_expected}"
        );
    }
    assert!(
        x_batch.t > u.t0 + 1.0,
        "Batch adiabático debe calentarse por calor de reacción (T={})",
        x_batch.t
    );

    // 2. PFR adiabático en las 20 celdas
    let pfr = PfrModel::new(params);
    let mut x_pfr = PfrState::uniform(State::new(u.ca0, u.cb0, u.t0, 290.0));
    for step in 0..800 {
        x_pfr = sim::rk4_step(&pfr, &x_pfr, &u, dt);
        for (i, cell) in x_pfr.cells.iter().enumerate() {
            let dt_expected = heat_coeff * (u.ca0 - cell.ca);
            let dt_actual = cell.t - u.t0;
            assert!(
                (dt_actual - dt_expected).abs() < 1e-10,
                "PFR adiabático celda {i}, paso {step}: err={}",
                (dt_actual - dt_expected).abs()
            );
        }
    }
    assert!(x_pfr.cells[PFR_CELLS - 1].t > u.t0 + 1.0);
}

#[test]
fn test_saponification_isothermal_analytical_batch_cstr_pfr() {
    use core::sim;
    use core::types::{PFR_CELLS, PfrState};

    let params = ReactorParams::saponification();
    let u = ReactorParams::saponification_feed().mix_into_inputs(0.005, 293.15);
    let t_fixed = u.t0; // 300 K
    let k = params.reaction_rate_constant(t_fixed);

    // 1. Batch isotérmico vs 1/CA - 1/CA0 = k*t
    let iso_batch = IsothermalBatchModel {
        model: BatchModel::new(params.clone()),
        fixed_t: t_fixed,
    };
    let mut x_b = State::new(u.ca0, u.cb0, t_fixed, t_fixed);
    let dt: f64 = 0.1;
    let total_t: f64 = 120.0;
    let steps = (total_t / dt).round() as usize;
    for _ in 0..steps {
        x_b = sim::rk4_step(&iso_batch, &x_b, &u, dt);
    }
    let exact_batch = 1.0 / ((1.0 / u.ca0) + k * total_t);
    assert!(
        (x_b.ca - exact_batch).abs() / exact_batch < 1e-6,
        "Batch saponificación: sim={}, exact={exact_batch}",
        x_b.ca
    );

    // 2. CSTR isotérmico estacionario vs F*(CA0 - CA) = V*k*CA*CB
    let iso_cstr = IsothermalCstrModel {
        model: CstrModel::new(params.clone()),
        fixed_t: t_fixed,
    };
    let mut x_c = State::new(u.ca0, u.cb0, t_fixed, t_fixed);
    for _ in 0..20_000 {
        x_c = sim::rk4_step(&iso_cstr, &x_c, &u, dt);
    }
    let exact_cstr = analytical_steady_state_ca(&params, u.f, u.ca0, t_fixed);
    assert!(
        (x_c.ca - exact_cstr).abs() / exact_cstr < 1e-6,
        "CSTR saponificación: sim={}, exact={exact_cstr}",
        x_c.ca
    );
    let balance_res = u.f * (u.ca0 - x_c.ca) - params.volumen_reactor * k * x_c.ca * x_c.cb;
    assert!(balance_res.abs() < 1e-6);

    // 3. PFR isotérmico (20 celdas) vs recurrencia analítica de tanques en serie
    let iso_pfr = IsothermalPfrModel {
        model: PfrModel::new(params.clone()),
    };
    let mut x_p = PfrState::uniform(State::new(u.ca0, u.cb0, t_fixed, t_fixed));
    for _ in 0..20_000 {
        x_p = sim::rk4_step(&iso_pfr, &x_p, &u, dt);
    }
    let alpha = k * (params.volumen_reactor / PFR_CELLS as f64) / u.f;
    let c_ref = pfr_recurrence(u.ca0, alpha, PFR_CELLS);
    for (i, cell) in x_p.cells.iter().enumerate() {
        let rel = (cell.ca - c_ref[i + 1]).abs() / c_ref[i + 1];
        assert!(rel < 1e-6, "PFR saponificación celda {i}: rel={rel}");
    }
}
