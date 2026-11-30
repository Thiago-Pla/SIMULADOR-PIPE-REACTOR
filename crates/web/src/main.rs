pub mod app;
pub mod components;
pub mod scene_frame;
pub mod state;

use app::App;

fn main() {
    yew::Renderer::<App>::new().render();
}
