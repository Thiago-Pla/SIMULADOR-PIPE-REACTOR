//! Punto de entrada de la aplicación Yew/WASM PipeSplash.

pub mod app;
pub mod components;
pub mod state;

use app::App;

fn main() {
    yew::Renderer::<App>::new().render();
}
