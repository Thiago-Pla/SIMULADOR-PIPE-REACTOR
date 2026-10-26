use crate::sim::rk4_step_safe;
use crate::traits::{Dynamics, StateVector};
use crate::types::{Inputs, StepResult};

pub const MAX_SUBSTEPS: u32 = 16;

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

pub fn rk4_adaptive<S: StateVector, D: Dynamics<S>>(
    system: &D,
    x: &S,
    u: &Inputs,
    dt: f64,
    tol: f64,
) -> StepResult<S> {
    let mut substeps: u32 = 1;
    loop {
        let h = dt / f64::from(substeps);
        let mut state = *x;
        let mut worst_err: f64 = 0.0;

        for _ in 0..substeps {
            let (next, err) = rk4_step_doubling(system, &state, u, h);
            state = next;
            if err > worst_err {
                worst_err = err;
            }
        }

        if worst_err <= tol || substeps >= MAX_SUBSTEPS {
            return StepResult {
                state,
                error_est: worst_err,
                substeps_taken: substeps,
                stiffness_warning: substeps > 1 || worst_err > tol,
            };
        }
        substeps *= 2;
    }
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
        assert!((r.state.ca - (-0.1f64).exp()).abs() < 1e-8);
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
        // Arrhenius con T fuera de dominio daría Inf/NaN sin clamp
        struct Runaway;
        impl Dynamics for Runaway {
            fn deriv(&self, x: &State, _u: &Inputs) -> State {
                let k = (-8000.0 / x.t).exp(); // T = 0 -> exp(-inf) = 0, T < 0 -> exp(+) enorme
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
}
