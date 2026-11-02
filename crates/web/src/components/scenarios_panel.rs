//! Sidebar izquierdo de escenarios y perturbaciones SCADA.
//! Dueño: D (P0)

use common::protocol::dto::ReactorType;
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct ScenariosPanelProps {
    pub current_reactor: ReactorType,
    #[prop_or_default]
    pub on_select_reactor: Callback<ReactorType>,
    pub on_open_van_heerden: Callback<()>,
    pub on_go_to_lobby: Callback<()>,
    #[prop_or_default]
    pub is_lobby: bool,
}

#[function_component(ScenariosPanel)]
pub fn scenarios_panel(props: &ScenariosPanelProps) -> Html {
    let on_lobby = props.on_go_to_lobby.clone();
    let on_van_heerden = props.on_open_van_heerden.clone();

    html! {
        <aside class="w-[210px] h-full flex flex-col p-3.5 border-r border-[var(--line)] bg-[var(--panel)] text-xs select-none">
            <div class="font-bold text-sm text-white mb-2">{ "Escenarios" }</div>
            <button
                onclick={Callback::from(move |_| on_lobby.emit(()))}
                class="px-2 py-1 rounded bg-[var(--chip)] text-sky-300 mb-2 text-left cursor-pointer"
            >
                { "Galería 3D" }
            </button>
            <button
                onclick={Callback::from(move |_| on_van_heerden.emit(()))}
                class="px-2 py-1 rounded bg-[var(--chip)] text-emerald-300 text-left cursor-pointer"
            >
                { "Curvas van Heerden" }
            </button>
        </aside>
    }
}
