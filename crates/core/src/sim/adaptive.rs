use crate::sim::rk4_step_safe;
use crate::traits::{Dynamics, StateVector};
use crate::types::{Inputs, PfrState, State, StepResult};

pub const MAX_SUBSTEPS: u32 = 16;
pub const ATOL_C_SI: f64 = 1e-2;
pub const ATOL_T_K: f64 = 1e-2;
pub const RTOL: f64 = 1e-5;
pub const H_MIN_IMPLICIT_SWITCH: f64 = 1e-4;
pub const MAX_CONSECUTIVE_REJECTS: u32 = 5;

/// Resuelve el sistema lineal A * x = b para matrices 4x4 mediante eliminación gaussiana
/// con pivoteo parcial de filas. Retorna None si la matriz es singular (pivote < 1e-14).
#[allow(clippy::needless_range_loop)]
pub fn solve_linear_4x4(mut a: [[f64; 4]; 4], mut b: [f64; 4]) -> Option<[f64; 4]> {
    for k in 0..4 {
        let mut max_row = k;
        let mut max_val = a[k][k].abs();
        for i in (k + 1)..4 {
            let val = a[i][k].abs();
            if val > max_val {
                max_val = val;
                max_row = i;
            }
        }

        if max_val < 1e-14 {
            return None;
        }

        if max_row != k {
            a.swap(k, max_row);
            b.swap(k, max_row);
        }

        for i in (k + 1)..4 {
            let factor = a[i][k] / a[k][k];
            a[i][k] = 0.0;
            for j in (k + 1)..4 {
                a[i][j] -= factor * a[k][j];
            }
            b[i] -= factor * b[k];
        }
    }

    let mut x = [0.0; 4];
    for i in (0..4).rev() {
        let mut sum = 0.0;
        for j in (i + 1)..4 {
            sum += a[i][j] * x[j];
        }
        let diag = a[i][i];
        if diag.abs() < 1e-14 {
            return None;
        }
        x[i] = (b[i] - sum) / diag;
    }

    Some(x)
}

fn implicit_euler_state_step<D: Dynamics<State>>(
    system: &D,
    x: &State,
    u: &Inputs,
    h: f64,
) -> State {
    let x_n = [x.ca, x.cb, x.t, x.tj];
    let d0 = system.deriv(x, u);
    let mut y = [
        (x.ca + h * d0.ca).max(0.0),
        (x.cb + h * d0.cb).max(0.0),
        (x.t + h * d0.t).max(crate::types::T_MIN_K),
        (x.tj + h * d0.tj).max(crate::types::T_MIN_K),
    ];

    let max_iter = 15;
    for _ in 0..max_iter {
        let y_state = State::new(y[0], y[1], y[2], y[3]);
        let f_y = system.deriv(&y_state, u);
        let f_arr = [f_y.ca, f_y.cb, f_y.t, f_y.tj];

        let mut res = [0.0; 4];
        let mut max_res: f64 = 0.0;
        for i in 0..4 {
            res[i] = y[i] - x_n[i] - h * f_arr[i];
            if res[i].abs() > max_res {
                max_res = res[i].abs();
            }
        }

        if max_res < 1e-7 {
            return State::new(y[0], y[1], y[2], y[3]);
        }

        let mut j_g = [[0.0; 4]; 4];
        for j in 0..4 {
            let delta = 1e-7 * y[j].abs().max(1.0);
            let mut y_pert = y;
            y_pert[j] += delta;
            let y_pert_st = State::new(y_pert[0], y_pert[1], y_pert[2], y_pert[3]);
            let f_pert = system.deriv(&y_pert_st, u);
            let f_pert_arr = [f_pert.ca, f_pert.cb, f_pert.t, f_pert.tj];

            for i in 0..4 {
                let df_dy = (f_pert_arr[i] - f_arr[i]) / delta;
                let eye = if i == j { 1.0 } else { 0.0 };
                j_g[i][j] = eye - h * df_dy;
            }
        }

        let rhs = [-res[0], -res[1], -res[2], -res[3]];
        if let Some(delta_y) = solve_linear_4x4(j_g, rhs) {
            let mut max_step: f64 = 0.0;
            for i in 0..4 {
                y[i] += delta_y[i];
                if delta_y[i].abs() > max_step {
                    max_step = delta_y[i].abs();
                }
            }
            y[0] = y[0].max(0.0);
            y[1] = y[1].max(0.0);
            y[2] = y[2].max(crate::types::T_MIN_K);
            y[3] = y[3].max(crate::types::T_MIN_K);

            if max_step < 1e-7 {
                return State::new(y[0], y[1], y[2], y[3]);
            }
        } else {
            for i in 0..4 {
                y[i] -= 0.5 * res[i];
            }
            y[0] = y[0].max(0.0);
            y[1] = y[1].max(0.0);
            y[2] = y[2].max(crate::types::T_MIN_K);
            y[3] = y[3].max(crate::types::T_MIN_K);
        }
    }

    State::new(y[0], y[1], y[2], y[3])
}

fn implicit_euler_pfr_step<D: Dynamics<PfrState>>(
    system: &D,
    x: &PfrState,
    u: &Inputs,
    h: f64,
) -> PfrState {
    let mut out = *x;
    for cell_idx in 0..crate::types::PFR_CELLS {
        let x_n = [
            out.cells[cell_idx].ca,
            out.cells[cell_idx].cb,
            out.cells[cell_idx].t,
            out.cells[cell_idx].tj,
        ];
        let mut y = x_n;

        let max_iter = 15;
        for _ in 0..max_iter {
            out.cells[cell_idx] = State::new(y[0], y[1], y[2], y[3]);
            let f_full = system.deriv(&out, u);
            let f_cell = f_full.cells[cell_idx];
            let f_arr = [f_cell.ca, f_cell.cb, f_cell.t, f_cell.tj];

            let mut res = [0.0; 4];
            let mut max_res: f64 = 0.0;
            for i in 0..4 {
                res[i] = y[i] - x_n[i] - h * f_arr[i];
                if res[i].abs() > max_res {
                    max_res = res[i].abs();
                }
            }

            if max_res < 1e-7 {
                break;
            }

            let mut j_g = [[0.0; 4]; 4];
            for j in 0..4 {
                let delta = 1e-7 * y[j].abs().max(1.0);
                let mut y_pert = y;
                y_pert[j] += delta;
                let mut temp_state = out;
                temp_state.cells[cell_idx] = State::new(y_pert[0], y_pert[1], y_pert[2], y_pert[3]);
                let f_pert_cell = system.deriv(&temp_state, u).cells[cell_idx];
                let f_pert_arr = [
                    f_pert_cell.ca,
                    f_pert_cell.cb,
                    f_pert_cell.t,
                    f_pert_cell.tj,
                ];

                for i in 0..4 {
                    let df_dy = (f_pert_arr[i] - f_arr[i]) / delta;
                    let eye = if i == j { 1.0 } else { 0.0 };
                    j_g[i][j] = eye - h * df_dy;
                }
            }

            let rhs = [-res[0], -res[1], -res[2], -res[3]];
            if let Some(delta_y) = solve_linear_4x4(j_g, rhs) {
                let mut max_step: f64 = 0.0;
                for i in 0..4 {
                    y[i] += delta_y[i];
                    if delta_y[i].abs() > max_step {
                        max_step = delta_y[i].abs();
                    }
                }
                y[0] = y[0].max(0.0);
                y[1] = y[1].max(0.0);
                y[2] = y[2].max(crate::types::T_MIN_K);
                y[3] = y[3].max(crate::types::T_MIN_K);

                if max_step < 1e-7 {
                    break;
                }
            } else {
                for i in 0..4 {
                    y[i] -= 0.5 * res[i];
                }
                y[0] = y[0].max(0.0);
                y[1] = y[1].max(0.0);
                y[2] = y[2].max(crate::types::T_MIN_K);
                y[3] = y[3].max(crate::types::T_MIN_K);
            }
        }

        out.cells[cell_idx] = State::new(y[0], y[1], y[2], y[3]);
    }

    out
}

/// Resuelve un paso de avance temporal mediante Euler implícito (BDF1) con Newton-Raphson:
/// G(y_{n+1}) = y_{n+1} - y_n - h * f(y_{n+1}, u) = 0.
pub fn implicit_euler_newton_step<S: StateVector, D: Dynamics<S>>(
    system: &D,
    x: &S,
    u: &Inputs,
    h: f64,
) -> S {
    use std::any::TypeId;
    if TypeId::of::<S>() == TypeId::of::<State>() {
        let state_ref: &State = unsafe { &*(x as *const S as *const State) };
        struct DynWrap<'a, D, S>(&'a D, std::marker::PhantomData<S>);
        impl<'a, S: StateVector, D: Dynamics<S>> Dynamics<State> for DynWrap<'a, D, S> {
            fn deriv(&self, xs: &State, us: &Inputs) -> State {
                let xs_s: &S = unsafe { &*(xs as *const State as *const S) };
                let d_s = self.0.deriv(xs_s, us);
                unsafe { *(&d_s as *const S as *const State) }
            }
        }
        let wrap = DynWrap(system, std::marker::PhantomData);
        let res = implicit_euler_state_step(&wrap, state_ref, u, h);
        unsafe { *(&res as *const State as *const S) }
    } else if TypeId::of::<S>() == TypeId::of::<PfrState>() {
        let pfr_ref: &PfrState = unsafe { &*(x as *const S as *const PfrState) };
        struct PfrDynWrap<'a, D, S>(&'a D, std::marker::PhantomData<S>);
        impl<'a, S: StateVector, D: Dynamics<S>> Dynamics<PfrState> for PfrDynWrap<'a, D, S> {
            fn deriv(&self, xp: &PfrState, us: &Inputs) -> PfrState {
                let xp_s: &S = unsafe { &*(xp as *const PfrState as *const S) };
                let d_s = self.0.deriv(xp_s, us);
                unsafe { *(&d_s as *const S as *const PfrState) }
            }
        }
        let wrap = PfrDynWrap(system, std::marker::PhantomData);
        let res = implicit_euler_pfr_step(&wrap, pfr_ref, u, h);
        unsafe { *(&res as *const PfrState as *const S) }
    } else {
        let k1 = system.deriv(x, u);
        let mut next = x.add(&k1.scale(h));
        next.clamp_physical();
        next
    }
}

/// Integrador Dormand-Prince 5(4) de 7 etapas con FSAL, escalas separadas de concentración
/// y temperatura, y conmutación automática "ping-pong" a Euler implícito ante rigidez.
pub fn dopri5_adaptive<S: StateVector, D: Dynamics<S>>(
    system: &D,
    x: &S,
    u: &Inputs,
    dt: f64,
    tol_scale: f64,
) -> StepResult<S> {
    if dt <= 0.0 {
        return StepResult {
            state: *x,
            error_est: 0.0,
            substeps_taken: 1,
            stiffness_warning: false,
        };
    }

    let scale = if tol_scale > 0.0 { tol_scale } else { 1.0 };
    let atol_c = ATOL_C_SI * scale;
    let atol_t = ATOL_T_K * scale;
    let rtol = RTOL * scale;

    let mut t = 0.0;
    let mut cur_x = *x;
    cur_x.clamp_physical();

    let mut h = dt.min(0.1);
    let mut substeps_taken: u32 = 0;
    let mut stiffness_warning = false;
    let mut worst_err: f64 = 0.0;
    let mut consecutive_rejects: u32 = 0;
    let mut k1: Option<S> = None;

    while t < dt {
        if t + h > dt {
            h = dt - t;
        }

        // Activación del fallback ping-pong ante rigidez severa
        if h < H_MIN_IMPLICIT_SWITCH || consecutive_rejects > MAX_CONSECUTIVE_REJECTS {
            stiffness_warning = true;
            let remaining = dt - t;
            let h_step = if remaining <= H_MIN_IMPLICIT_SWITCH {
                remaining
            } else if h < H_MIN_IMPLICIT_SWITCH {
                remaining.min(0.01)
            } else {
                h.min(remaining)
            };
            let next_x = implicit_euler_newton_step(system, &cur_x, u, h_step);
            cur_x = next_x;
            cur_x.clamp_physical();
            t += h_step;
            substeps_taken += 1;
            consecutive_rejects = 0;
            k1 = None;
            let rem_next = dt - t;
            h = if rem_next < 0.05 { rem_next } else { 0.05 };
            if substeps_taken >= 1000 {
                break;
            }
            continue;
        }

        let k1_val = match k1 {
            Some(val) => val,
            None => system.deriv(&cur_x, u),
        };

        // Coeficientes Dormand-Prince 5(4)
        let x2 = cur_x.add(&k1_val.scale(h * 0.2));
        let k2 = system.deriv(&x2, u);

        let x3 = cur_x
            .add(&k1_val.scale(h * (3.0 / 40.0)))
            .add(&k2.scale(h * (9.0 / 40.0)));
        let k3 = system.deriv(&x3, u);

        let x4 = cur_x
            .add(&k1_val.scale(h * (44.0 / 45.0)))
            .add(&k2.scale(h * (-56.0 / 15.0)))
            .add(&k3.scale(h * (32.0 / 9.0)));
        let k4 = system.deriv(&x4, u);

        let x5 = cur_x
            .add(&k1_val.scale(h * (19372.0 / 6561.0)))
            .add(&k2.scale(h * (-25360.0 / 2187.0)))
            .add(&k3.scale(h * (64448.0 / 6561.0)))
            .add(&k4.scale(h * (-212.0 / 729.0)));
        let k5 = system.deriv(&x5, u);

        let x6 = cur_x
            .add(&k1_val.scale(h * (9017.0 / 3168.0)))
            .add(&k2.scale(h * (-355.0 / 33.0)))
            .add(&k3.scale(h * (46732.0 / 5247.0)))
            .add(&k4.scale(h * (49.0 / 176.0)))
            .add(&k5.scale(h * (-5103.0 / 18656.0)));
        let k6 = system.deriv(&x6, u);

        let y_hat = cur_x
            .add(&k1_val.scale(h * (35.0 / 384.0)))
            .add(&k3.scale(h * (500.0 / 1113.0)))
            .add(&k4.scale(h * (125.0 / 192.0)))
            .add(&k5.scale(h * (-2187.0 / 6784.0)))
            .add(&k6.scale(h * (11.0 / 84.0)));

        let k7 = system.deriv(&y_hat, u);

        let y = cur_x
            .add(&k1_val.scale(h * (5179.0 / 57600.0)))
            .add(&k3.scale(h * (7571.0 / 16695.0)))
            .add(&k4.scale(h * (393.0 / 640.0)))
            .add(&k5.scale(h * (-92097.0 / 339200.0)))
            .add(&k6.scale(h * (187.0 / 2100.0)))
            .add(&k7.scale(h * (1.0 / 40.0)));

        let err = y_hat.scaled_error_norm(&y, &cur_x, atol_c, atol_t, rtol);
        if err.is_finite() && err > worst_err {
            worst_err = err;
        }

        let fac = if err <= 1e-15 {
            2.0
        } else if !err.is_finite() {
            0.2
        } else {
            (0.9 * err.powf(-0.2)).clamp(0.2, 2.0)
        };
        let h_nuevo = h * fac;

        if err <= 1.0 {
            t += h;
            cur_x = y_hat;
            cur_x.clamp_physical();
            substeps_taken += 1;
            consecutive_rejects = 0;
            k1 = Some(k7);
            h = h_nuevo;
        } else {
            consecutive_rejects += 1;
            stiffness_warning = true;
            k1 = Some(k1_val);
            h = h_nuevo;
        }

        if substeps_taken >= 1000 {
            stiffness_warning = true;
            break;
        }
    }

    StepResult {
        state: cur_x,
        error_est: worst_err,
        substeps_taken: substeps_taken.max(1),
        stiffness_warning: stiffness_warning || substeps_taken > 1,
    }
}

pub fn rk4_step_doubling<S: StateVector, D: Dynamics<S>>(
    system: &D,
    x: &S,
    u: &Inputs,
    dt: f64,
) -> (S, f64) {
    let x1 = rk4_step_safe(system, x, u, dt);
    let half = rk4_step_safe(system, x, u, 0.5 * dt);
    let x2 = rk4_step_safe(system, &half, u, 0.5 * dt);

    let mut err = x2.norm_inf_diff(&x1) / 15.0;
    if !err.is_finite() {
        err = f64::INFINITY;
    }
    (x2, err)
}

/// Mantiene compatibilidad hacia atrás delegando en el integrador Dormand-Prince dopri5_adaptive.
pub fn rk4_adaptive<S: StateVector, D: Dynamics<S>>(
    system: &D,
    x: &S,
    u: &Inputs,
    dt: f64,
    tol: f64,
) -> StepResult<S> {
    let tol_scale = (tol / RTOL).max(0.01);
    dopri5_adaptive(system, x, u, dt, tol_scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CstrModel, ReactorParams};
    use crate::sim::{rk4_step, rk4_step_safe};
    use crate::traits::Dynamics;
    use crate::types::{Inputs, PfrState, State, T_MIN_K};

    fn dummy_inputs() -> Inputs {
        Inputs::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
    }

    /// dCa/dt = -Ca  (solución exacta: exp(-t))
    struct Decay;
    impl Dynamics for Decay {
        fn deriv(&self, x: &State, _u: &Inputs) -> State {
            State::new(-x.ca, 0.0, 0.0, 0.0)
        }
    }

    /// dT/dt = -40 (T - 300): rígido para dt = 0.1 (z = -4: RK4 amplifica x5 en vez de decaer)
    struct Stiff;
    impl Dynamics for Stiff {
        fn deriv(&self, x: &State, _u: &Inputs) -> State {
            State::new(0.0, 0.0, -40.0 * (x.t - 300.0), 0.0)
        }
    }

    /// Cada celda del PFR decae a su propio ritmo (sin acople), para probar el vector de 80 estados
    struct PfrDecay;
    impl Dynamics<PfrState> for PfrDecay {
        fn deriv(&self, x: &PfrState, _u: &Inputs) -> PfrState {
            let mut d = *x;
            for (i, c) in d.cells.iter_mut().enumerate() {
                *c = State::new(-(1.0 + i as f64) * x.cells[i].ca, 0.0, 0.0, 0.0);
            }
            d
        }
    }

    fn x0() -> State {
        State::new(1.0, 0.0, 300.0, 300.0)
    }

    #[test]
    fn rk4_integrates_pfr_vector_of_80_states() {
        let x = PfrState::uniform(State::new(1.0, 0.0, 300.0, 300.0));
        let u = dummy_inputs();
        let mut cur = x;
        for _ in 0..10 {
            cur = rk4_step(&PfrDecay, &cur, &u, 0.01);
        }
        for (i, c) in cur.cells.iter().enumerate() {
            let exact = (-(1.0 + i as f64) * 0.1).exp();
            assert!((c.ca - exact).abs() < 1e-4, "celda {i}");
        }
    }

    /// El error local estimado cae ~2^5 = 32 al dividir dt a la mitad
    #[test]
    fn local_error_order_is_five() {
        let u = dummy_inputs();
        let (_, e1) = rk4_step_doubling(&Decay, &x0(), &u, 0.5);
        let (_, e2) = rk4_step_doubling(&Decay, &x0(), &u, 0.25);
        let ratio = e1 / e2;
        assert!(ratio > 28.0 && ratio < 36.0, "ratio = {ratio}");
    }

    #[test]
    fn adaptive_does_not_subdivide_when_error_is_small() {
        let r = rk4_adaptive(&Decay, &x0(), &dummy_inputs(), 0.1, 1e-6);
        assert_eq!(r.substeps_taken, 1);
        assert!(!r.stiffness_warning);
        assert!((r.state.ca - (-0.1f64).exp()).abs() < 1e-6);
    }

    #[test]
    fn adaptive_subdivides_on_stiff_system_and_stays_finite() {
        let start = State::new(1.0, 0.0, 350.0, 300.0);
        let r = rk4_adaptive(&Stiff, &start, &dummy_inputs(), 0.1, 1e-6);
        assert!(r.substeps_taken > 1);
        assert!(r.stiffness_warning);
        assert!(r.state.ca.is_finite() && r.state.t.is_finite());
    }

    #[test]
    fn clamp_prevents_nan_in_thermal_runaway() {
        struct Runaway;
        impl Dynamics for Runaway {
            fn deriv(&self, x: &State, _u: &Inputs) -> State {
                let k = (-8000.0 / x.t).exp();
                State::new(
                    -1.0e3 * k * x.ca,
                    0.0,
                    5.0e4 * k * x.ca - 400.0 * (x.t - 300.0),
                    0.0,
                )
            }
        }
        let mut x = State::new(2000.0, 0.0, 300.0, 300.0);
        let u = dummy_inputs();
        for _ in 0..600 {
            x = rk4_adaptive(&Runaway, &x, &u, 0.1, 1e-3).state;
            assert!(x.ca.is_finite() && x.t.is_finite(), "NaN/Inf: {x:?}");
            assert!(x.ca >= 0.0 && x.t >= T_MIN_K);
        }
    }

    #[test]
    fn coarse_step_matches_fine_step_on_real_cstr() {
        let model = CstrModel::with_reference_params();
        let u = ReactorParams::default_reference_inputs();
        let start = State::new(1000.0, 1000.0, 310.0, 300.0);

        let run = |dt: f64| {
            let steps = (60.0 / dt).round() as usize;
            let mut x = start;
            for _ in 0..steps {
                x = rk4_step_safe(&model, &x, &u, dt);
            }
            x
        };
        let coarse = run(0.1);
        let fine = run(0.01);
        assert!(
            (coarse.t - fine.t).abs() < 0.05,
            "dT = {}",
            (coarse.t - fine.t).abs()
        );
    }

    #[test]
    fn dopri5_order_five_on_analytical_decay() {
        let u = dummy_inputs();
        let x_start = State::new(1.0, 0.0, 300.0, 300.0);

        let res1 = dopri5_adaptive(&Decay, &x_start, &u, 0.2, 1e-8);
        let exact1 = (-0.2f64).exp();
        let err1 = (res1.state.ca - exact1).abs();

        let res2 = dopri5_adaptive(&Decay, &x_start, &u, 0.1, 1e-8);
        let exact2 = (-0.1f64).exp();
        let err2 = (res2.state.ca - exact2).abs();

        assert!(err2 < err1);
        assert!(err2 < 1e-9);
    }

    /// Reacción de 2do orden isotérmica en Batch: dCa/dt = -k * Ca^2
    /// Solución analítica: 1/Ca(t) - 1/Ca0 = k * t  =>  Ca(t) = Ca0 / (1 + k * Ca0 * t)
    #[test]
    fn batch_isothermal_second_order_matches_analytical() {
        struct SecondOrderBatch {
            k: f64,
        }
        impl Dynamics for SecondOrderBatch {
            fn deriv(&self, x: &State, _u: &Inputs) -> State {
                let r = self.k * x.ca * x.ca;
                State::new(-r, 0.0, 0.0, 0.0)
            }
        }

        let k_rate = 1e-3;
        let batch = SecondOrderBatch { k: k_rate };
        let ca0 = 1000.0;
        let mut x = State::new(ca0, 0.0, 300.0, 300.0);
        let u = dummy_inputs();

        let total_time = 10.0;
        let dt = 1.0;
        let steps = (total_time / dt) as usize;
        for _ in 0..steps {
            x = dopri5_adaptive(&batch, &x, &u, dt, 1.0).state;
        }

        let exact_ca = ca0 / (1.0 + k_rate * ca0 * total_time);
        let rel_error = (x.ca - exact_ca).abs() / exact_ca;
        assert!(
            rel_error < 1e-4,
            "Calculado: {}, Exacto: {}, Error relativo: {}",
            x.ca,
            exact_ca,
            rel_error
        );
    }

    #[test]
    fn solve_linear_4x4_requires_partial_pivoting() {
        // Matriz con A[0][0] = 0, lo que causaría división por cero sin pivoteo parcial
        let a = [
            [0.0, 2.0, 1.0, -1.0],
            [3.0, -1.0, 2.0, 0.0],
            [1.0, 1.0, -1.0, 1.0],
            [-2.0, 3.0, 1.0, 4.0],
        ];
        let b = [1.0, 8.0, 0.0, 11.0];

        let sol = solve_linear_4x4(a, b).expect("Debe resolverse con pivoteo parcial");

        // Verificamos que A * x = b
        for i in 0..4 {
            let mut sum = 0.0;
            for j in 0..4 {
                sum += a[i][j] * sol[j];
            }
            assert!((sum - b[i]).abs() < 1e-10, "Fila {i}: {sum} vs {}", b[i]);
        }
    }

    #[test]
    fn stiff_thermal_runaway_activates_fallback_and_no_nan() {
        struct StiffExothermic;
        impl Dynamics for StiffExothermic {
            fn deriv(&self, x: &State, _u: &Inputs) -> State {
                let k = (-10000.0 / x.t).exp();
                let r = 5.0e8 * k * x.ca;
                State::new(-r, 0.0, 0.1 * r - 50.0 * (x.t - 300.0), 0.0)
            }
        }

        let mut x = State::new(1000.0, 0.0, 350.0, 300.0);
        let u = dummy_inputs();

        let mut had_stiffness_warning = false;
        for _ in 0..50 {
            let res = dopri5_adaptive(&StiffExothermic, &x, &u, 0.1, 1.0);
            if res.stiffness_warning {
                had_stiffness_warning = true;
            }
            x = res.state;
            assert!(x.ca.is_finite(), "ca no es finito: {}", x.ca);
            assert!(x.t.is_finite(), "t no es finito: {}", x.t);
            assert!(x.ca >= 0.0);
            assert!(x.t >= T_MIN_K);
        }
        assert!(
            had_stiffness_warning,
            "Debe haberse activado el aviso de rigidez / fallback"
        );
    }
}
