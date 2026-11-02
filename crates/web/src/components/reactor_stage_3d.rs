//! Escenario 3D interactivo con Three.js / WebGL.
//! Dueño: A (P0)

use common::protocol::dto::ReactorType;
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct ReactorStage3DProps {
    #[prop_or_default]
    pub mode: String,
    #[prop_or(ReactorType::Cstr)]
    pub selected_reactor: ReactorType,
    #[prop_or_default]
    pub carousel_braked: bool,
    #[prop_or_default]
    pub focus_mode: bool,
    #[prop_or(1.0)]
    pub zoom_state: f64,
}

#[function_component(ReactorStage3D)]
pub fn reactor_stage_3d(props: &ReactorStage3DProps) -> Html {
    html! {
        <div class="reactor-stage-3d-placeholder flex items-center justify-center h-full text-[var(--muted)] text-sm">
            { format!("ReactorStage3D ({}, {:?}, zoom: {:.1}x)", props.mode, props.selected_reactor, props.zoom_state) }
        </div>
    }
}
