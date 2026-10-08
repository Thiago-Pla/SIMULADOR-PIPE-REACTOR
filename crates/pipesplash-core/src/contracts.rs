//! Contratos compartidos entre los cuatro módulos.
//!
//! **Cualquier cambio en este archivo requiere PR aprobado por los 4.**
//!
//! Convenciones:
//! - Unidades SI. Temperaturas en K, tiempos en s, caudales en m³/s,
//!   concentraciones en mol/m³.
//! - El PID manipula la **apertura de la válvula** (normalizada, 0.0–1.0), que fija
//!   el caudal de la chaqueta `fj`. La conversión apertura → `fj` vive en
//!   `sim::plant` y está descripta en `docs/contratos.md`.

/// Estado del reactor.
///
/// - `ca`, `cb`: concentraciones de A y B \[mol/m³\]
/// - `t`: temperatura del reactor \[K\]
/// - `tj`: temperatura de la chaqueta \[K\]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    pub ca: f64,
    pub cb: f64,
    pub t: f64,
    pub tj: f64,
}

/// Entradas del proceso.
///
/// - `f`: caudal de alimentación \[m³/s\]
/// - `ca0`, `cb0`: concentraciones de alimentación \[mol/m³\]
/// - `t0`: temperatura de alimentación \[K\]
/// - `fj`: caudal de la chaqueta \[m³/s\] (**lo fija la válvula**)
/// - `tj0`: temperatura de entrada a la chaqueta \[K\]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inputs {
    pub f: f64,
    pub ca0: f64,
    pub cb0: f64,
    pub t0: f64,
    pub fj: f64,
    pub tj0: f64,
}

/// Dinámica del proceso: devuelve `dx/dt`.
///
/// Unidades de salida: `[mol/m³/s, mol/m³/s, K/s, K/s]` en el orden `ca, cb, t, tj`.
pub trait Dynamics {
    fn deriv(&self, x: &State, u: &Inputs) -> State;
}

/// Actuador (válvula).
///
/// - `cmd`: apertura comandada, normalizada \[0, 1\]
/// - `dt`: paso de tiempo \[s\]
/// - retorna: apertura real, normalizada \[0, 1\]
pub trait Actuator {
    fn step(&mut self, cmd: f64, dt: f64) -> f64;
}

/// Sensor.
///
/// - `truth`: valor real, en la unidad de la variable medida (p. ej. K)
/// - `dt`: paso de tiempo \[s\]
/// - retorna: medición (con lag, retardo y ruido), misma unidad que `truth`
pub trait Sensor {
    fn measure(&mut self, truth: f64, dt: f64) -> f64;
}

/// Fuente de ruido. Cada llamada devuelve una muestra de N(0, 1), salvo que la
/// implementación documente otra distribución. El escalado por σ lo hace el sensor.
pub trait NoiseSource {
    fn sample(&mut self) -> f64;
}

/// Controlador (PID).
///
/// - `pv`: variable de proceso medida (p. ej. K)
/// - `sp`: consigna, misma unidad que `pv`
/// - `dt`: período de muestreo \[s\] (fijo, 1 s)
/// - retorna: comando de apertura normalizado \[0, 1\]
pub trait Controller {
    fn update(&mut self, pv: f64, sp: f64, dt: f64) -> f64;
}
