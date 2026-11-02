//! Vista de Lobby / Galería 3D para selección de reactor e ingreso a sala.
//! Dueño: D (P0)

use common::protocol::dto::{ReactorType, Role};
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct LobbyViewProps {
    pub selected_reactor: ReactorType,
    pub carousel_braked: bool,
    pub on_select_reactor: Callback<ReactorType>,
    pub on_toggle_carousel_braked: Callback<bool>,
    pub on_enter_simulation: Callback<(String, Role)>,
}

#[function_component(LobbyView)]
pub fn lobby_view(_props: &LobbyViewProps) -> Html {
    html! {
        <div class="lobby-view-placeholder absolute inset-0 pointer-events-auto flex items-center justify-center">
            { "LobbyView Placeholder" }
        </div>
    }
}
