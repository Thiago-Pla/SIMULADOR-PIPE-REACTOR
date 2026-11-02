//! Tarjeta derecha SCADA con estado de variables de proceso y evolución térmica.
//! Dueño: B (P0)

use common::protocol::dto::ReactorType;
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct DetailCardProps {
    pub reactor_kind: ReactorType,
    #[prop_or(1.0)]
    pub zoom_state: f64,
    pub on_toggle_closeup: Callback<()>,
}

#[function_component(DetailCard)]
pub fn detail_card(props: &DetailCardProps) -> Html {
    let on_zoom = props.on_toggle_closeup.clone();
    html! {
        <aside class="detail-card-placeholder flex flex-col justify-between h-full text-xs text-[var(--ink)]">
            <div>
                <h2 class="text-sm font-bold text-white mb-1">{ format!("{:?} · Variables de Proceso", props.reactor_kind) }</h2>
                <p class="text-[var(--muted)]">{ "Panel SCADA de instrumentación y lazo PID" }</p>
            </div>
            <button
                onclick={Callback::from(move |_| on_zoom.emit(()))}
                class="mt-auto px-3 py-1.5 rounded bg-sky-500 text-white font-semibold text-center hover:bg-sky-400 cursor-pointer"
            >
                { if props.zoom_state > 2.0 { "Vista Global (1.0x)" } else { "Inspección Interna (2.6x)" } }
            </button>
        </aside>
    }
}
