//! # pipesplash-core
//!
//! Núcleo de PipeSplash: modelo del reactor CSTR, simulación, PID e instrumentación.
//! Rust puro, **sin dependencias externas**.
//!
//! Unidades: SI, temperaturas en K (ver [`contracts`]).
//!
//! | Módulo              | Responsable | Contenido                                   |
//! |---------------------|-------------|---------------------------------------------|
//! | [`model`]           | A           | Ecuaciones del CSTR, parámetros, estacionario |
//! | [`sim`]             | B           | RK4, planta, lazo cerrado, barrido, CSV     |
//! | [`pid`]             | C           | PID completo y Ziegler–Nichols              |
//! | [`instrumentation`] | D           | Válvula, sensor, retardo y ruido            |
//!
//! Regla de dependencias: `model`, `pid` e `instrumentation` solo dependen de
//! [`contracts`] y **no se conocen entre sí**. `sim` es genérico sobre los traits.

// TODO(sprint 1): quitar este allow cuando los módulos estén implementados.
#![allow(dead_code, unused_variables)]

pub mod contracts;
pub mod instrumentation;
pub mod model;
pub mod pid;
pub mod sim;

#[cfg(test)]
pub(crate) mod testutil;

pub use contracts::{Actuator, Controller, Dynamics, Inputs, NoiseSource, Sensor, State};
