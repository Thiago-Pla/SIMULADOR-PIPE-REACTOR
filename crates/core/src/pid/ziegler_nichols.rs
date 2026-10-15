use std::f64::consts::PI;

use crate::pid::config::{AntiWindupMode, DerivativeMode, PidConfig};
use crate::pid::error::PidError;
use crate::pid::synthetic::LoopProcess;

/// Parámetros críticos obtenidos por ensayo de Ziegler-Nichols o relé.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CriticalParameters {
    /// Ganancia última Ku.
    pub ku: f64,
    /// Período último Pu (segundos).
    pub pu: f64,
}

/// Reglas de sintonización basadas en Ku y Pu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TuningRule {
    #[default]
    ClassicZieglerNichols,
    TyreusLuyben,
    NoOvershoot,
    PessenIntegral,
}

/// Tipo de controlador a sintonizar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControllerType {
    P,
    PI,
    #[default]
    PID,
}

/// Herramientas de sintonización Ziegler-Nichols.
pub struct ZieglerNichols;

impl ZieglerNichols {
    /// Calcula Kp, Ti, Td según la regla y tipo de controlador. Retorna un `PidConfig` validado.
    pub fn calculate_tuning(
        params: CriticalParameters,
        rule: TuningRule,
        controller_type: ControllerType,
    ) -> Result<PidConfig, PidError> {
        if params.ku <= 0.0 || !params.ku.is_finite() {
            return Err(PidError::InvalidKp(params.ku));
        }
        if params.pu <= 0.0 || !params.pu.is_finite() {
            return Err(PidError::InvalidTi(params.pu));
        }

        let ku = params.ku;
        let pu = params.pu;

        let (kp, ti, td) = match (rule, controller_type) {
            (TuningRule::ClassicZieglerNichols, ControllerType::P) => {
                (0.5 * ku, f64::INFINITY, 0.0)
            }
            (TuningRule::ClassicZieglerNichols, ControllerType::PI) => (0.45 * ku, pu / 1.2, 0.0),
            (TuningRule::ClassicZieglerNichols, ControllerType::PID) => {
                (0.6 * ku, 0.5 * pu, 0.125 * pu)
            }

            (TuningRule::TyreusLuyben, ControllerType::P) => (0.5 * ku, f64::INFINITY, 0.0),
            (TuningRule::TyreusLuyben, ControllerType::PI) => (0.31 * ku, 2.2 * pu, 0.0),
            (TuningRule::TyreusLuyben, ControllerType::PID) => (0.45 * ku, 2.2 * pu, pu / 6.3),

            (TuningRule::NoOvershoot, ControllerType::P) => (0.5 * ku, f64::INFINITY, 0.0),
            (TuningRule::NoOvershoot, ControllerType::PI) => (0.35 * ku, 1.2 * pu, 0.0),
            (TuningRule::NoOvershoot, ControllerType::PID) => (0.2 * ku, 0.5 * pu, 0.33 * pu),

            (TuningRule::PessenIntegral, ControllerType::P) => (0.5 * ku, f64::INFINITY, 0.0),
            (TuningRule::PessenIntegral, ControllerType::PI) => (0.45 * ku, 0.83 * pu, 0.0),
            (TuningRule::PessenIntegral, ControllerType::PID) => (0.7 * ku, 0.4 * pu, 0.15 * pu),
        };

        let mut config = PidConfig::new(kp, ti, td);
        config.anti_windup = AntiWindupMode::Clamping;
        config.derivative_mode = DerivativeMode::OnMeasurement;
        config.validate()?;
        Ok(config)
    }

    /// Determina Ku y Pu mediante el método del relé de Åström-Hägglund.
    ///
    /// Induce oscilaciones controladas y calcula:
    /// ```text
    /// Ku = (4 * d) / (pi * a)
    /// ```
    pub fn find_ku_pu_relay<P: LoopProcess>(
        plant: &mut P,
        sp: f64,
        u_bias: f64,
        relay_amplitude: f64,
        dt: f64,
        max_time: f64,
    ) -> Result<CriticalParameters, PidError> {
        if relay_amplitude <= 0.0 {
            return Err(PidError::InvalidLimits {
                min: 0.0,
                max: relay_amplitude,
            });
        }
        if dt <= 0.0 {
            return Err(PidError::InvalidDt(dt));
        }

        plant.reset();

        let total_steps = (max_time / dt).round() as usize;
        let mut t = 0.0;
        let mut u = u_bias + relay_amplitude;

        let mut pv_history: Vec<(f64, f64)> = Vec::with_capacity(total_steps);
        let mut peaks: Vec<(f64, f64)> = Vec::new();
        let mut valleys: Vec<(f64, f64)> = Vec::new();

        let hysteresis = 1e-4;

        for _ in 0..total_steps {
            let pv = plant.step(u, dt);
            t += dt;
            pv_history.push((t, pv));

            if pv > sp + hysteresis {
                u = u_bias - relay_amplitude;
            } else if pv < sp - hysteresis {
                u = u_bias + relay_amplitude;
            }

            let len = pv_history.len();
            if len >= 3 {
                let y_prev = pv_history[len - 3].1;
                let y_curr = pv_history[len - 2].1;
                let y_next = pv_history[len - 1].1;
                let t_curr = pv_history[len - 2].0;

                if y_curr > y_prev
                    && y_curr >= y_next
                    && y_curr > sp
                    && (peaks.is_empty() || (t_curr - peaks.last().map_or(0.0, |p| p.0)) > dt * 2.0)
                {
                    peaks.push((t_curr, y_curr));
                }

                if y_curr < y_prev
                    && y_curr <= y_next
                    && y_curr < sp
                    && (valleys.is_empty()
                        || (t_curr - valleys.last().map_or(0.0, |v| v.0)) > dt * 2.0)
                {
                    valleys.push((t_curr, y_curr));
                }
            }

            if peaks.len() >= 4 && valleys.len() >= 4 {
                let n_peaks = peaks.len();
                let p1 = peaks[n_peaks - 1];
                let p2 = peaks[n_peaks - 2];
                let p3 = peaks[n_peaks - 3];

                let period1 = p1.0 - p2.0;
                let period2 = p2.0 - p3.0;
                let avg_period = (period1 + period2) * 0.5;

                let n_val = valleys.len();
                let avg_valley = (valleys[n_val - 1].1 + valleys[n_val - 2].1) * 0.5;
                let avg_peak = (p1.1 + p2.1) * 0.5;
                let amplitude = (avg_peak - avg_valley) * 0.5;

                let period_diff_rel = (period1 - period2).abs() / avg_period;
                if period_diff_rel < 0.15 && amplitude > 1e-4 {
                    let ku = (4.0 * relay_amplitude) / (PI * amplitude);
                    return Ok(CriticalParameters { ku, pu: avg_period });
                }
            }
        }

        Err(PidError::NoOscillationsDetected)
    }

    /// Alternativa por búsqueda de oscilaciones (delega al método del relé).
    pub fn find_ku_pu_oscillation_search<P: LoopProcess>(
        plant: &mut P,
        sp: f64,
        u_bias: f64,
        k_low: f64,
        k_high: f64,
        dt: f64,
        test_duration: f64,
    ) -> Result<CriticalParameters, PidError> {
        if k_low >= k_high || k_low <= 0.0 {
            return Err(PidError::InvalidLimits {
                min: k_low,
                max: k_high,
            });
        }

        Self::find_ku_pu_relay(plant, sp, u_bias, 5.0, dt, test_duration)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pid::synthetic::{FirstOrderPlusDeadTime, SecondOrderSystem};

    #[test]
    fn test_calculate_tuning_rules() {
        let params = CriticalParameters { ku: 10.0, pu: 4.0 };

        let cfg_zn = ZieglerNichols::calculate_tuning(
            params,
            TuningRule::ClassicZieglerNichols,
            ControllerType::PID,
        )
        .expect("Fallo al calcular ZN PID");

        assert_eq!(cfg_zn.kp, 6.0);
        assert_eq!(cfg_zn.ti, 2.0);
        assert_eq!(cfg_zn.td, 0.5);

        let cfg_tl =
            ZieglerNichols::calculate_tuning(params, TuningRule::TyreusLuyben, ControllerType::PID)
                .expect("Fallo al calcular Tyreus-Luyben PID");

        assert_eq!(cfg_tl.kp, 4.5);
        assert_eq!(cfg_tl.ti, 8.8);
        assert!((cfg_tl.td - (4.0 / 6.3)).abs() < 1e-9);
    }

    #[test]
    fn test_find_ku_pu_relay_on_fopdt() {
        let mut plant = FirstOrderPlusDeadTime::new(1.0, 5.0, 2.0, 0.0);

        let critical = ZieglerNichols::find_ku_pu_relay(&mut plant, 10.0, 10.0, 5.0, 0.1, 100.0)
            .expect("Relé no encontró oscilaciones en FOPDT");

        assert!(
            critical.ku > 0.5 && critical.ku < 10.0,
            "Ku={}",
            critical.ku
        );
        assert!(
            critical.pu > 4.0 && critical.pu < 12.0,
            "Pu={}",
            critical.pu
        );
    }

    #[test]
    fn test_find_ku_pu_relay_on_second_order() {
        let mut plant = SecondOrderSystem::new(1.0, 1.0, 0.2, 0.0);

        let critical = ZieglerNichols::find_ku_pu_relay(&mut plant, 5.0, 5.0, 2.0, 0.05, 80.0)
            .expect("Relé no encontró oscilaciones en segundo orden");

        assert!(critical.ku > 0.1 && critical.ku < 20.0);
        assert!(critical.pu > 1.0 && critical.pu < 15.0);
    }

    #[test]
    fn test_closed_loop_with_zn_tuning() {
        let mut plant = FirstOrderPlusDeadTime::new(1.0, 4.0, 1.5, 0.0);

        let critical = ZieglerNichols::find_ku_pu_relay(&mut plant, 0.0, 0.0, 3.0, 0.1, 80.0)
            .expect("Fallo Ku/Pu");

        let config = ZieglerNichols::calculate_tuning(
            critical,
            TuningRule::TyreusLuyben,
            ControllerType::PID,
        )
        .expect("Fallo config PID");

        let mut pid = crate::pid::PidController::new(config.with_limits(-100.0, 100.0));
        plant.reset();

        let target_sp = 20.0;
        let dt = 0.1;
        let mut pv = 0.0;

        for _ in 0..600 {
            let u = pid.step(pv, target_sp, dt);
            pv = plant.step(u, dt);
        }

        let error = (pv - target_sp).abs();
        assert!(error < 1.0, "Error final {error} (PV={pv}, SP={target_sp})");
    }
}
