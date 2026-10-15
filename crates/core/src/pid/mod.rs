//! Módulo PID y sintonización Ziegler-Nichols (Módulo C).
//!
//! Controlador PID discreto con derivada filtrada, anti-windup,
//! transferencia bumpless y herramientas de auto-sintonización.

pub mod config;
pub mod controller;
pub mod error;
pub mod synthetic;
pub mod ziegler_nichols;

pub use config::{AntiWindupMode, ControlMode, DerivativeMode, PidConfig};
pub use controller::{PidController, PidState};
pub use error::PidError;
pub use synthetic::{ClosureProcess, FirstOrderPlusDeadTime, LoopProcess, SecondOrderSystem};
pub use ziegler_nichols::{ControllerType, CriticalParameters, TuningRule, ZieglerNichols};
