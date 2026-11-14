use crate::pid::error::PidError;

/// Modo de operación del controlador PID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControlMode {
    #[default]
    Auto,
    Manual,
}

/// Estrategia de anti-windup.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AntiWindupMode {
    /// Integración condicional: congela el integrador cuando la salida está saturada.
    Clamping,
    /// Reajusta el integrador según la diferencia entre salida saturada y no saturada.
    BackCalculation {
        /// Constante de tiempo de seguimiento Tt (segundos).
        tracking_time: f64,
    },
}

/// Señal sobre la cual se calcula la acción derivativa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DerivativeMode {
    /// Sobre la medición (PV). Evita derivative kick ante saltos de consigna.
    #[default]
    OnMeasurement,
    /// Sobre el error (SP - PV).
    OnError,
}

/// Configuración de un controlador PID discreto.
///
/// Formulación:
/// ```text
/// u(t) = Kp * [ e(t) + (1/Ti) * integral(e) - Td * d(PV_filtrado)/dt ]
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PidConfig {
    /// Ganancia proporcional Kp.
    pub kp: f64,
    /// Tiempo integral Ti (segundos). `f64::INFINITY` desactiva la acción integral.
    pub ti: f64,
    /// Tiempo derivativo Td (segundos). `0.0` desactiva la acción derivativa.
    pub td: f64,
    /// Factor de filtrado N de la derivada (típicamente 8–20, por defecto 10).
    pub n_filter: f64,
    /// Límite inferior de salida (ej. 0.0%).
    pub out_min: f64,
    /// Límite superior de salida (ej. 100.0%).
    pub out_max: f64,
    /// Estrategia de anti-windup.
    pub anti_windup: AntiWindupMode,
    /// Modo de cálculo de la derivada.
    pub derivative_mode: DerivativeMode,
    /// Período nominal de muestreo (segundos).
    pub dt_nominal: f64,
    /// Si es `true`, invierte el signo de acción (`error = PV - SP`) para lazos de enfriamiento.
    pub reverse_acting: bool,
}

impl Default for PidConfig {
    fn default() -> Self {
        Self {
            kp: 1.0,
            ti: 20.0,
            td: 0.0,
            n_filter: 10.0,
            out_min: 0.0,
            out_max: 100.0,
            anti_windup: AntiWindupMode::Clamping,
            derivative_mode: DerivativeMode::OnMeasurement,
            dt_nominal: 1.0,
            reverse_acting: false,
        }
    }
}

impl PidConfig {
    /// Crea una configuración con Kp, Ti y Td; el resto toma valores por defecto.
    pub fn new(kp: f64, ti: f64, td: f64) -> Self {
        Self {
            kp,
            ti,
            td,
            ..Default::default()
        }
    }

    /// Valida que los parámetros sean físicamente consistentes.
    pub fn validate(&self) -> Result<(), PidError> {
        if !self.kp.is_finite() || self.kp < 0.0 {
            return Err(PidError::InvalidKp(self.kp));
        }
        if !self.ti.is_nan() && (self.ti <= 0.0) {
            return Err(PidError::InvalidTi(self.ti));
        }
        if !self.td.is_finite() || self.td < 0.0 {
            return Err(PidError::InvalidTd(self.td));
        }
        if !self.n_filter.is_finite() || self.n_filter <= 0.0 {
            return Err(PidError::InvalidFilterN(self.n_filter));
        }
        if !self.out_min.is_finite() || !self.out_max.is_finite() || self.out_min >= self.out_max {
            return Err(PidError::InvalidLimits {
                min: self.out_min,
                max: self.out_max,
            });
        }
        if !self.dt_nominal.is_finite() || self.dt_nominal <= 0.0 {
            return Err(PidError::InvalidDt(self.dt_nominal));
        }
        if let AntiWindupMode::BackCalculation { tracking_time } = self.anti_windup
            && (!tracking_time.is_finite() || tracking_time <= 0.0)
        {
            return Err(PidError::InvalidTi(tracking_time));
        }
        Ok(())
    }

    /// Configura los límites de saturación.
    pub fn with_limits(mut self, min: f64, max: f64) -> Self {
        self.out_min = min;
        self.out_max = max;
        self
    }

    /// Configura la estrategia de anti-windup.
    pub fn with_anti_windup(mut self, mode: AntiWindupMode) -> Self {
        self.anti_windup = mode;
        self
    }

    /// Configura el factor de filtrado N.
    pub fn with_filter_n(mut self, n: f64) -> Self {
        self.n_filter = n;
        self
    }

    /// Configura el período de muestreo nominal.
    pub fn with_dt_nominal(mut self, dt: f64) -> Self {
        self.dt_nominal = dt;
        self
    }

    /// Configura el modo de cálculo de la derivada.
    pub fn with_derivative_mode(mut self, mode: DerivativeMode) -> Self {
        self.derivative_mode = mode;
        self
    }

    /// Configura la acción inversa (`PV - SP`) para controladores de enfriamiento.
    pub fn with_reverse_action(mut self, reverse: bool) -> Self {
        self.reverse_acting = reverse;
        self
    }
}
