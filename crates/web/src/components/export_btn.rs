//! Componente del botón de exportación CSV de telemetría.
//!
//! Genera un archivo CSV mediante `common::csv::to_csv` a partir del historial acumulado
//! y dispara la descarga en el navegador utilizando `web_sys::Blob` y `web_sys::Url`.

use common::csv::to_csv;
use common::protocol::dto::TelemetrySample;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, Url};
use yew::prelude::*;

// Dispara la descarga de un archivo de texto en el navegador.
pub fn descargar_csv(filename: &str, csv_content: &str) -> Result<(), String> {
    let window =
        web_sys::window().ok_or_else(|| "No se encontró el objeto global window".to_string())?;
    let document = window
        .document()
        .ok_or_else(|| "No se encontró el objeto document".to_string())?;

    let options = BlobPropertyBag::new();
    options.set_type("text/csv;charset=utf-8");

    let array = js_sys::Array::new();
    array.push(&JsValue::from_str(csv_content));

    let blob = Blob::new_with_str_sequence_and_options(&array, &options)
        .map_err(|e| format!("Error creando Blob: {e:?}"))?;

    let url = Url::create_object_url_with_blob(&blob)
        .map_err(|e| format!("Error creando ObjectUrl: {e:?}"))?;

    let element = document
        .create_element("a")
        .map_err(|e| format!("Error creando elemento anchor: {e:?}"))?;

    let anchor: HtmlAnchorElement = element
        .dyn_into()
        .map_err(|_| "No se pudo convertir elemento a HtmlAnchorElement".to_string())?;

    anchor.set_href(&url);
    anchor.set_download(filename);
    anchor.click();

    Url::revoke_object_url(&url).map_err(|e| format!("Error revocando ObjectUrl: {e:?}"))?;

    Ok(())
}

// Genera el nombre del archivo CSV basado en el reactor.
#[must_use]
pub fn generar_nombre_archivo(reactor_name: Option<&str>) -> String {
    let nombre = reactor_name
        .map(|s| s.to_lowercase())
        .unwrap_or_else(|| "reactor".to_string());
    format!("pipesplash_{nombre}_telemetria.csv")
}

#[derive(Properties, PartialEq, Clone)]
pub struct ExportBtnProps {
    /// Muestras de telemetría a exportar.
    pub samples: Vec<TelemetrySample>,
    /// Nombre o tipo del reactor activo.
    #[prop_or_default]
    pub reactor_name: Option<String>,
    /// Callback opcional invocado al completar la descarga.
    #[prop_or_default]
    pub on_export: Option<Callback<()>>,
}

#[function_component(ExportBtn)]
pub fn export_btn(props: &ExportBtnProps) -> Html {
    let is_disabled = props.samples.is_empty();

    let samples = props.samples.clone();
    let reactor_name = props.reactor_name.clone();
    let on_export = props.on_export.clone();

    let onclick = Callback::from(move |e: MouseEvent| {
        e.prevent_default();
        if samples.is_empty() {
            return;
        }

        let csv_data = to_csv(&samples);
        let filename = generar_nombre_archivo(reactor_name.as_deref());

        if let Ok(()) = descargar_csv(&filename, &csv_data)
            && let Some(cb) = &on_export
        {
            cb.emit(());
        }
    });

    let button_class = if is_disabled {
        "px-2.5 py-1.5 rounded-lg border border-[var(--line)] bg-[var(--chip)] text-[var(--muted)] opacity-50 cursor-not-allowed flex items-center gap-1.5 text-[11px] font-medium shadow-xs"
    } else {
        "px-2.5 py-1.5 rounded-lg border border-[var(--line)] bg-[var(--chip)] hover:border-sky-500/50 text-[var(--ink)] flex items-center gap-1.5 transition-all text-[11px] font-medium shadow-xs cursor-pointer"
    };

    html! {
        <button
            {onclick}
            class={button_class}
            disabled={is_disabled}
            title={if is_disabled { "No hay datos de telemetría para exportar" } else { "Descargar registro de simulación en CSV" }}
        >
            <svg class="w-3.5 h-3.5 text-sky-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
                <polyline points="7 10 12 15 17 10" />
                <line x1="12" y1="15" x2="12" y2="3" />
            </svg>
            <span class="hidden sm:inline">{ "Exportar CSV" }</span>
        </button>
    }
}
