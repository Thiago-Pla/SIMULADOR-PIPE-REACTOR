use crate::pid::error::PidError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControlMode {
    #[default]
    Auto,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AntiWindupMode {
    Clamping,
    BackCalculation {
        tracking_time: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DerivativeMode {
    #[default]
    OnMeasurement,
    OnError,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PidConfig {
    pub kp: f64,
    pub ti: f64,
    pub td: f64,
    pub n_filter: f64,
    pub out_min: f64,
    pub out_max: f64,
    pub anti_windup: AntiWindupMode,
    pub derivative_mode: DerivativeMode,
    pub dt_nominal: f64,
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
    pub fn new(kp: f64, ti: f64, td: f64) -> Self {
        Self {
            kp,
            ti,
            td,
            ..Default::default()
        }
    }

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

    pub fn with_reverse_action(mut self, reverse: bool) -> Self {
        self.reverse_acting = reverse;
        self
    }
}
