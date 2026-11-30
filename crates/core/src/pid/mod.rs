pub mod config;
pub mod controller;
pub mod error;
pub mod synthetic;
pub mod ziegler_nichols;

pub use config::{AntiWindupMode, ControlMode, DerivativeMode, PidConfig};
pub use controller::PidController;
pub use error::PidError;
pub use synthetic::LoopProcess;
pub use ziegler_nichols::{ControllerType, CriticalParameters, TuningRule, ZieglerNichols};
