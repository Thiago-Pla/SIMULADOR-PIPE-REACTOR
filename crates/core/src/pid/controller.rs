use crate::pid::config::{AntiWindupMode, ControlMode, DerivativeMode, PidConfig};
use crate::pid::error::PidError;
use crate::traits::Controller;

/// Telemetría interna del controlador PID.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PidState {
    pub mode: ControlMode,
    pub error: f64,
    pub p_term: f64,
    pub i_term: f64,
    pub d_term: f64,
    pub output: f64,
    pub manual_output: f64,
    pub is_saturated: bool,
}

/// Controlador PID industrial discreto con anti-windup,
/// derivada filtrada y transferencia manual/automática sin salto.
#[derive(Debug, Clone, PartialEq)]
pub struct PidController {
    config: PidConfig,
    mode: ControlMode,
    manual_output: f64,
    integral_state: f64,
    derivative_state: f64,
    prev_pv: Option<f64>,
    prev_error: Option<f64>,
    just_switched_to_auto: bool,
    last_error: f64,
    last_p: f64,
    last_i: f64,
    last_d: f64,
    last_output: f64,
    last_saturated: bool,
}

impl PidController {
    /// Crea un nuevo controlador PID a partir de una configuración.
    pub fn new(config: PidConfig) -> Self {
        let initial_out = config.out_min;
        Self {
            config,
            mode: ControlMode::Auto,
            manual_output: initial_out,
            integral_state: 0.0,
            derivative_state: 0.0,
            prev_pv: None,
            prev_error: None,
            just_switched_to_auto: false,
            last_error: 0.0,
            last_p: 0.0,
            last_i: 0.0,
            last_d: 0.0,
            last_output: initial_out,
            last_saturated: false,
        }
    }

    /// Crea un nuevo controlador validando previamente la configuración.
    pub fn try_new(config: PidConfig) -> Result<Self, PidError> {
        config.validate()?;
        Ok(Self::new(config))
    }

    /// Actualiza Kp, Ti, Td preservando el estado interno.
    pub fn set_parameters(&mut self, kp: f64, ti: f64, td: f64) -> Result<(), PidError> {
        let mut new_cfg = self.config;
        new_cfg.kp = kp;
        new_cfg.ti = ti;
        new_cfg.td = td;
        new_cfg.validate()?;
        self.config = new_cfg;
        Ok(())
    }

    /// Referencia a la configuración actual.
    pub fn config(&self) -> &PidConfig {
        &self.config
    }

    /// Reemplaza la configuración completa tras validarla.
    pub fn set_config(&mut self, config: PidConfig) -> Result<(), PidError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    /// Modo de control actual (Auto o Manual).
    pub fn mode(&self) -> ControlMode {
        self.mode
    }

    /// Cambia el modo con transferencia sin salto (bumpless transfer).
    pub fn set_mode(&mut self, mode: ControlMode) {
        if self.mode == mode {
            return;
        }

        match mode {
            ControlMode::Manual => {
                self.manual_output = self.last_output;
                self.just_switched_to_auto = false;
            }
            ControlMode::Auto => {
                // I = u_manual - P para que la primera salida auto iguale la manual
                let p = self.config.kp * self.last_error;
                let target_i = self.manual_output - p;
                self.integral_state = target_i.clamp(self.config.out_min, self.config.out_max);
                self.derivative_state = 0.0;
                self.last_output = self.manual_output;
                self.just_switched_to_auto = true;
            }
        }

        self.mode = mode;
    }

    /// Fija la salida manual (limitada a [out_min, out_max]).
    pub fn set_manual_output(&mut self, output: f64) {
        let clamped = output.clamp(self.config.out_min, self.config.out_max);
        self.manual_output = clamped;
        if self.mode == ControlMode::Manual {
            self.last_output = clamped;
            let p = self.config.kp * self.last_error;
            self.integral_state = (clamped - p).clamp(self.config.out_min, self.config.out_max);
        }
    }

    /// Valor actual de la salida manual.
    pub fn manual_output(&self) -> f64 {
        self.manual_output
    }

    /// Inicializa la salida base (bias) del controlador y su integrador en [out_min, out_max].
    pub fn set_output_bias(&mut self, bias: f64) {
        let clamped = bias.clamp(self.config.out_min, self.config.out_max);
        self.manual_output = clamped;
        self.integral_state = clamped;
        self.last_output = clamped;
    }

    /// Inicializa el estado del controlador para corresponder suavemente a `pv`, `sp` y `output_pct`
    /// sin saltos derivativos ni integrales tras un cambio de punto de operación.
    pub fn reset_at(&mut self, pv: f64, sp: f64, output_pct: f64) {
        let clamped = output_pct.clamp(self.config.out_min, self.config.out_max);
        let sign = if self.config.reverse_acting {
            -1.0
        } else {
            1.0
        };
        let error = sign * (sp - pv);
        let p = self.config.kp * error;
        self.manual_output = clamped;
        self.integral_state = (clamped - p).clamp(self.config.out_min, self.config.out_max);
        self.derivative_state = 0.0;
        self.prev_pv = Some(pv);
        self.prev_error = Some(error);
        self.just_switched_to_auto = false;
        self.last_error = error;
        self.last_p = p;
        self.last_i = self.integral_state;
        self.last_d = 0.0;
        self.last_output = clamped;
        self.last_saturated = false;
    }

    /// Reinicia todos los estados internos.
    pub fn reset(&mut self) {
        self.integral_state = 0.0;
        self.derivative_state = 0.0;
        self.prev_pv = None;
        self.prev_error = None;
        self.just_switched_to_auto = false;
        self.last_error = 0.0;
        self.last_p = 0.0;
        self.last_i = 0.0;
        self.last_d = 0.0;
        self.last_output = self.config.out_min;
        self.last_saturated = false;
    }

    /// Snapshot del estado actual para telemetría.
    pub fn state(&self) -> PidState {
        PidState {
            mode: self.mode,
            error: self.last_error,
            p_term: self.last_p,
            i_term: self.last_i,
            d_term: self.last_d,
            output: self.last_output,
            manual_output: self.manual_output,
            is_saturated: self.last_saturated,
        }
    }

    /// Ejecuta un paso de control discreto (PV, SP, dt) y retorna la salida u.
    pub fn step(&mut self, pv: f64, sp: f64, dt: f64) -> f64 {
        let sign = if self.config.reverse_acting {
            -1.0
        } else {
            1.0
        };
        let error = sign * (sp - pv);
        self.last_error = error;

        if !dt.is_finite() || dt <= 0.0 {
            return self.last_output;
        }

        if self.mode == ControlMode::Manual {
            let u_man = self
                .manual_output
                .clamp(self.config.out_min, self.config.out_max);
            let p = self.config.kp * error;

            self.integral_state = (u_man - p).clamp(self.config.out_min, self.config.out_max);
            self.derivative_state = 0.0;
            self.prev_pv = Some(pv);
            self.prev_error = Some(error);

            self.last_p = p;
            self.last_i = self.integral_state;
            self.last_d = 0.0;
            self.last_output = u_man;
            self.last_saturated = false;
            return u_man;
        }

        // Término Proporcional
        let p = self.config.kp * error;

        // Término Derivativo Filtrado (filtro de primer orden, tau_f = Td / N)
        let d = if self.config.td > 0.0 {
            let n = if self.config.n_filter > 0.0 {
                self.config.n_filter
            } else {
                10.0
            };
            let tau_f = self.config.td / n;
            let denom = tau_f + dt;

            match self.config.derivative_mode {
                DerivativeMode::OnMeasurement => {
                    // Derivada sobre PV para evitar derivative kick
                    let delta_pv = match self.prev_pv {
                        Some(prev) => pv - prev,
                        None => 0.0,
                    };

                    if denom > 1e-12 {
                        (tau_f / denom) * self.derivative_state
                            - sign * (self.config.kp * self.config.td / denom) * delta_pv
                    } else {
                        0.0
                    }
                }
                DerivativeMode::OnError => {
                    let delta_e = match self.prev_error {
                        Some(prev) => error - prev,
                        None => 0.0,
                    };

                    if denom > 1e-12 {
                        (tau_f / denom) * self.derivative_state
                            + (self.config.kp * self.config.td / denom) * delta_e
                    } else {
                        0.0
                    }
                }
            }
        } else {
            0.0
        };

        self.derivative_state = d;
        self.prev_pv = Some(pv);
        self.prev_error = Some(error);

        // Término Integral con Anti-Windup
        if self.config.ti.is_finite() && self.config.ti > 1e-12 {
            let delta_i = if self.just_switched_to_auto {
                self.just_switched_to_auto = false;
                0.0
            } else {
                (self.config.kp / self.config.ti) * error * dt
            };

            match self.config.anti_windup {
                AntiWindupMode::Clamping => {
                    let candidate_i = self.integral_state + delta_i;
                    let u_unsat = p + candidate_i + d;

                    let mut freeze_integration = false;
                    if u_unsat >= self.config.out_max && (error * self.config.kp) > 0.0 {
                        freeze_integration = true;
                    }
                    if u_unsat <= self.config.out_min && (error * self.config.kp) < 0.0 {
                        freeze_integration = true;
                    }

                    if !freeze_integration {
                        self.integral_state =
                            candidate_i.clamp(self.config.out_min, self.config.out_max);
                    }
                }
                AntiWindupMode::BackCalculation { tracking_time } => {
                    let tt = if tracking_time > 1e-12 {
                        tracking_time
                    } else {
                        self.config.ti
                    };
                    let candidate_i = self.integral_state + delta_i;
                    let u_unsat = p + candidate_i + d;
                    let u_sat = u_unsat.clamp(self.config.out_min, self.config.out_max);
                    let tracking_adjustment = (dt / tt) * (u_sat - u_unsat);

                    self.integral_state = (candidate_i + tracking_adjustment)
                        .clamp(self.config.out_min, self.config.out_max);
                }
            }
        } else {
            self.integral_state = 0.0;
        }

        let u_unsat = p + self.integral_state + d;
        let u_sat = u_unsat.clamp(self.config.out_min, self.config.out_max);

        self.last_p = p;
        self.last_i = self.integral_state;
        self.last_d = d;
        self.last_output = u_sat;
        self.last_saturated = (u_unsat - u_sat).abs() > 1e-9;

        u_sat
    }
}

impl Controller for PidController {
    #[inline]
    fn update(&mut self, pv: f64, sp: f64, dt: f64) -> f64 {
        self.step(pv, sp, dt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_step_response_synthetic() {
        let config = PidConfig::new(2.0, 10.0, 1.0)
            .with_limits(0.0, 100.0)
            .with_dt_nominal(1.0);
        let mut pid = PidController::new(config);

        let dt = 1.0;
        let sp = 50.0;
        let mut pv = 0.0;

        for _ in 0..100 {
            let u = pid.step(pv, sp, dt);
            pv += 0.1 * (u - pv);
        }

        assert!((pv - sp).abs() < 0.1, "PV ({pv}) no convergió al SP ({sp})");
    }

    #[test]
    fn test_anti_windup_clamping_prevents_windup_delay() {
        let config = PidConfig::new(5.0, 5.0, 0.0).with_limits(0.0, 100.0);
        let mut pid_clamped = PidController::new(config);

        let dt = 1.0;
        for _ in 0..50 {
            let u = pid_clamped.step(0.0, 1000.0, dt);
            assert_eq!(u, 100.0);
        }

        let state = pid_clamped.state();
        assert!(
            state.i_term <= 100.0,
            "Integrador acumuló windup excesivo: {}",
            state.i_term
        );

        let u_recovered = pid_clamped.step(10.0, 0.0, dt);
        assert!(
            u_recovered < 100.0,
            "El controlador no desaturó inmediatamente: u={u_recovered}"
        );
    }

    #[test]
    fn test_filtered_derivative_suppresses_high_frequency_noise() {
        let config = PidConfig::new(1.0, f64::INFINITY, 5.0)
            .with_filter_n(10.0)
            .with_limits(-1000.0, 1000.0);
        let mut pid = PidController::new(config);

        let dt = 1.0;
        let sp = 0.0;

        let mut d_values = Vec::new();
        for k in 0..20 {
            let noise = if k % 2 == 0 { 1.0 } else { -1.0 };
            pid.step(noise, sp, dt);
            d_values.push(pid.state().d_term.abs());
        }

        let max_d = d_values.iter().cloned().fold(0.0, f64::max);
        assert!(
            max_d < 10.0,
            "Derivada filtrada amplificó excesivamente el ruido: max_d={max_d}"
        );
    }

    #[test]
    fn test_derivative_kick_avoidance_on_setpoint_step() {
        let config =
            PidConfig::new(2.0, 10.0, 5.0).with_derivative_mode(DerivativeMode::OnMeasurement);
        let mut pid = PidController::new(config);

        let dt = 1.0;
        pid.step(25.0, 25.0, dt);
        assert_eq!(pid.state().d_term, 0.0);

        pid.step(25.0, 100.0, dt);

        assert_eq!(
            pid.state().d_term,
            0.0,
            "Se detectó derivative kick en salto de SP con PV constante"
        );
    }

    #[test]
    fn test_bumpless_transfer_manual_to_auto() {
        let config = PidConfig::new(2.0, 10.0, 1.0).with_limits(0.0, 100.0);
        let mut pid = PidController::new(config);

        pid.set_mode(ControlMode::Manual);
        pid.set_manual_output(42.5);

        let dt = 1.0;
        let u_man = pid.step(20.0, 30.0, dt);
        assert_eq!(u_man, 42.5);

        pid.set_mode(ControlMode::Auto);

        let u_auto = pid.step(20.0, 30.0, dt);
        assert!(
            (u_auto - 42.5).abs() < 1e-9,
            "Salto en transferencia Manual -> Auto: esperada 42.5, obtenida {u_auto}"
        );
    }

    #[test]
    fn test_bumpless_transfer_auto_to_manual() {
        let config = PidConfig::new(1.5, 8.0, 0.5).with_limits(0.0, 100.0);
        let mut pid = PidController::new(config);

        let dt = 1.0;
        let u_auto = pid.step(15.0, 35.0, dt);

        pid.set_mode(ControlMode::Manual);
        assert_eq!(
            pid.manual_output(),
            u_auto,
            "Salida manual no se sincronizó con la última salida automática"
        );

        let u_man = pid.step(15.0, 35.0, dt);
        assert_eq!(u_man, u_auto);
    }

    #[test]
    fn test_back_calculation_anti_windup() {
        let config = PidConfig::new(2.0, 4.0, 0.0)
            .with_limits(0.0, 50.0)
            .with_anti_windup(AntiWindupMode::BackCalculation { tracking_time: 4.0 });
        let mut pid = PidController::new(config);

        let dt = 1.0;
        for _ in 0..20 {
            pid.step(0.0, 100.0, dt);
        }

        assert!(pid.state().i_term <= 50.0);
    }
}
