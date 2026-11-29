use std::fmt;

/// Errores de configuración, ejecución y sintonización del controlador PID.
#[derive(Debug, Clone, PartialEq)]
pub enum PidError {
    InvalidKp(f64),
    InvalidTi(f64),
    InvalidTd(f64),
    InvalidFilterN(f64),
    InvalidLimits { min: f64, max: f64 },
    InvalidDt(f64),
    NoOscillationsDetected,
    ConvergenceFailure(String),
}

impl fmt::Display for PidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKp(v) => write!(f, "Kp inválida ({v}): debe ser finita y >= 0.0"),
            Self::InvalidTi(v) => write!(f, "Ti inválido ({v}): debe ser > 0.0 o INFINITY"),
            Self::InvalidTd(v) => write!(f, "Td inválido ({v}): debe ser finito y >= 0.0"),
            Self::InvalidFilterN(v) => write!(f, "Filtro N inválido ({v}): debe ser > 0.0"),
            Self::InvalidLimits { min, max } => {
                write!(f, "Límites inválidos: min ({min}) debe ser < max ({max})")
            }
            Self::InvalidDt(v) => write!(f, "dt inválido ({v}): debe ser finito y > 0.0"),
            Self::NoOscillationsDetected => {
                write!(f, "No se detectaron oscilaciones para calcular Ku y Pu")
            }
            Self::ConvergenceFailure(msg) => {
                write!(f, "Fallo de convergencia en Ziegler-Nichols: {msg}")
            }
        }
    }
}

impl std::error::Error for PidError {}
