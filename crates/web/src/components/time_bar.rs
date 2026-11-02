//! Barra superior SCADA con velocidades de simulación, toggles e insignia de sala.
//! Dueño: B (P0 / P1)

use common::protocol::dto::{ReactorType, SimSpeed};
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct TimeBarProps {
    pub selected_reactor: ReactorType,
    pub on_go_to_lobby: Callback<()>,
    pub speed: SimSpeed,
    pub on_speed_change: Callback<SimSpeed>,
    #[prop_or_default]
    pub sim_time: f64,
    pub on_rewind: Callback<f64>,
    pub on_export_csv: Callback<()>,
    pub focus_mode: bool,
    pub on_toggle_focus: Callback<()>,
    pub show_left_panel: bool,
    pub on_toggle_left_panel: Callback<()>,
    pub show_right_panel: bool,
    pub on_toggle_right_panel: Callback<()>,
}

#[function_component(TimeBar)]
pub fn time_bar(props: &TimeBarProps) -> Html {
    let on_go_to_lobby = props.on_go_to_lobby.clone();
    let on_toggle_focus = props.on_toggle_focus.clone();
    let on_toggle_left = props.on_toggle_left_panel.clone();
    let on_toggle_right = props.on_toggle_right_panel.clone();

    html! {
        <header class="h-12 border-b border-[var(--line)] bg-[var(--panel)] px-4 flex items-center justify-between text-xs">
            <div class="flex items-center gap-3">
                <button
                    onclick={Callback::from(move |_| on_toggle_left.emit(()))}
                    class="p-1 rounded bg-[var(--chip)] text-[var(--muted)] hover:text-white cursor-pointer"
                    title="Alternar panel izquierdo"
                >
                    { if props.show_left_panel { "◀" } else { "▶" } }
                </button>
                <button
                    onclick={Callback::from(move |_| on_go_to_lobby.emit(()))}
                    class="px-2 py-1 rounded bg-[var(--chip)] text-sky-400 font-semibold hover:bg-[var(--line)] cursor-pointer"
                >
                    { "← Lobby (Cambiar Sala)" }
                </button>
                <span class="font-bold text-white uppercase">{ format!("Sala #A1B2 · {:?}", props.selected_reactor) }</span>
            </div>
            <div class="flex items-center gap-2">
                <button
                    onclick={Callback::from(move |_| on_toggle_focus.emit(()))}
                    class="px-2 py-1 rounded bg-[var(--chip)] text-[var(--ink)] hover:text-white font-medium cursor-pointer"
                >
                    { if props.focus_mode { "Salir de Focus" } else { "Modo Focus" } }
                </button>
                <button
                    onclick={Callback::from(move |_| on_toggle_right.emit(()))}
                    class="p-1 rounded bg-[var(--chip)] text-[var(--muted)] hover:text-white cursor-pointer"
                    title="Alternar panel derecho"
                >
                    { if props.show_right_panel { "▶" } else { "◀" } }
                </button>
            </div>
        </header>
    }
}
