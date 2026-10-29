//! Botón de descarga de corrida de telemetría en archivo CSV.
//! Dueño: C (P1)

use yew::prelude::*;

#[function_component(ExportBtn)]
pub fn export_btn() -> Html {
    html! {
        <button class="export-btn-placeholder">{ "Export CSV" }</button>
    }
}

