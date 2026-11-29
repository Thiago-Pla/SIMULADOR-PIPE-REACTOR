//! Biblioteca del frontend PipeSplash (Yew/WASM).

pub mod app;
pub mod components;
pub mod scene_frame;
pub mod state;

pub use app::App;
pub use components::{ExportBtn, TelemetryCharts};
pub use state::{ClientState, Transport};
