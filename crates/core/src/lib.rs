pub mod instrumentation;
pub mod model;
pub mod pid;
pub mod protocol;
pub mod scenarios;
pub mod sim;
pub mod traits;
pub mod types;

pub use model::{CstrModel, ReactorParams};
pub use pid::{PidConfig, PidController, PidError, PidState, ZieglerNichols};
pub use protocol::{AccionReloj, ClientMsg, EstadoSala, ProtocolError, ServerMsg};
pub use scenarios::{Escenario, Perturbacion, TipoEscenario};
pub use sim::{
    MAX_SUBSTEPS, Plant, RoomSimulator, SimulationCheckpoint, rk4_adaptive, rk4_step,
    rk4_step_doubling, rk4_step_safe,
};
pub use traits::*;
pub use types::*;
