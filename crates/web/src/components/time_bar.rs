//! Componente de Barra Superior de Control de Tiempo y Velocidades.

use common::protocol::dto::{ReactorType, SimSpeed};
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;
use yew::prelude::*;

const SPEEDS: [(SimSpeed, &str); 4] = [
    (SimSpeed::X1, "×1"),
    (SimSpeed::X5, "×5"),
    (SimSpeed::X10, "×10"),
    (SimSpeed::X50, "×50"),
];

/// propiedades del componente `TimeBar`.
#[derive(Properties, PartialEq, Clone)]
pub struct TimeBarProps {
    pub selected_reactor: ReactorType,
    #[prop_or_default]
    pub room_id: AttrValue,
    #[prop_or(SimSpeed::Paused)]
    pub speed: SimSpeed,
    #[prop_or_default]
    pub sim_time: f64,
    #[prop_or_default]
    pub focus_mode: bool,
    #[prop_or(true)]
    pub show_left_panel: bool,
    #[prop_or(true)]
    pub show_right_panel: bool,

    #[prop_or_default]
    pub on_speed_change: Callback<SimSpeed>,
    #[prop_or_default]
    pub on_rewind: Callback<f64>,
    #[prop_or_default]
    pub on_go_to_lobby: Callback<()>,
    #[prop_or_default]
    pub on_export_csv: Callback<()>,
    #[prop_or_default]
    pub on_toggle_focus: Callback<()>,
    #[prop_or_default]
    pub on_toggle_left_panel: Callback<()>,
    #[prop_or_default]
    pub on_toggle_right_panel: Callback<()>,
    #[prop_or_default]
    pub children: Children,
}

fn reactor_badge_info(reactor: ReactorType) -> (&'static str, &'static str) {
    match reactor {
        ReactorType::Cstr => ("CSTR", "#10b981"),
        ReactorType::Batch => ("BATCH", "#ec4899"),
        ReactorType::Pfr => ("PFR", "#f59e0b"),
    }
}

/// Barra superior de control del simulador (reloj, velocidades, sala y paneles).
#[function_component(TimeBar)]
pub fn time_bar(props: &TimeBarProps) -> Html {
    let (label, color) = reactor_badge_info(props.selected_reactor);

    html! {
        <header class="h-13 px-3.5 border-b border-[var(--line)] bg-[var(--panel)] flex items-center justify-between gap-3 text-xs select-none">
            <div class="flex items-center gap-2.5">
                <button
                    onclick={let cb = props.on_toggle_left_panel.clone(); move |_| cb.emit(())}
                    class={if props.show_left_panel {
                        "p-1.5 rounded-lg border transition-all bg-[var(--chip)] text-sky-400 border-[var(--line)]"
                    } else {
                        "p-1.5 rounded-lg border transition-all bg-[var(--bg)] text-[var(--muted)] border-[var(--line)] hover:border-sky-400"
                    }}
                    title={if props.show_left_panel { "Ocultar Panel Izquierdo (Escenarios)" } else { "Mostrar Panel Izquierdo" }}
                >
                    <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                        <rect x="3" y="3" width="18" height="18" rx="2" />
                        <path d="M9 3v18" />
                    </svg>
                </button>

                <button
                    onclick={let cb = props.on_go_to_lobby.clone(); move |_| cb.emit(())}
                    class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--chip)] border border-[var(--line)] hover:border-sky-500/50 text-[var(--ink)] transition-all font-medium text-[11px]"
                    title="Salir al Menú Principal / Cambiar de Sala"
                >
                    <span>{ "←" }</span>
                    <span>{ "Lobby" }</span>
                </button>

                <div class="flex items-center gap-2 px-3 py-1 rounded-lg bg-[var(--bg)] border border-[var(--line)]">
                    <span class="w-2 h-2 rounded-full" style={format!("background-color: {}", color)} />
                    <span class="font-bold text-white text-[11.5px]">{ label }</span>
                    <span class="text-[10px] text-[var(--muted)] font-mono">
                        { if props.room_id.is_empty() { "Sala #A1B2".to_string() } else { format!("Sala #{}", props.room_id) } }
                    </span>
                </div>
            </div>

            <div class="flex items-center gap-0.5 bg-[var(--bg)] p-0.5 rounded-lg border border-[var(--line)]">
                <button
                    onclick={let cb = props.on_speed_change.clone(); move |_| cb.emit(SimSpeed::Paused)}
                    class={if props.speed == SimSpeed::Paused {
                        "px-2 py-1 rounded-md text-[10.5px] font-bold transition-all bg-rose-600 text-white shadow-xs"
                    } else {
                        "px-2 py-1 rounded-md text-[10.5px] font-bold transition-all text-[var(--muted)] hover:text-[var(--ink)]"
                    }}
                    title="Pausar simulación"
                >
                    { "|| Pausa" }
                </button>

                {
                    SPEEDS.iter().map(|&(spd, text)| {
                        let is_active = props.speed == spd;
                        let cb = props.on_speed_change.clone();
                        html! {
                            <button
                                key={text}
                                onclick={move |_| cb.emit(spd)}
                                class={if is_active {
                                    "px-2 py-1 rounded-md text-[10.5px] font-bold transition-all bg-sky-500 text-white shadow-xs"
                                } else {
                                    "px-2 py-1 rounded-md text-[10.5px] font-bold transition-all text-[var(--muted)] hover:text-[var(--ink)]"
                                }}
                            >
                                { text }
                            </button>
                        }
                    }).collect::<Html>()
                }
            </div>

            <div class="hidden lg:flex items-center gap-2 max-w-xs flex-1">
                <span class="text-[10.5px] text-[var(--muted)] font-mono whitespace-nowrap">
                    { format!("t: {:.1} s", props.sim_time) }
                </span>
                <input
                    type="range"
                    min="0"
                    max={format!("{}", (10.0_f64).max(props.sim_time))}
                    step="0.1"
                    value={format!("{:.1}", props.sim_time)}
                    oninput={
                        let cb = props.on_rewind.clone();
                        move |e: InputEvent| {
                            let Some(target) = e.target() else { return };
                            let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                            if let Ok(val) = input.value().parse::<f64>() {
                                cb.emit(val);
                            }
                        }
                    }
                    class="w-full accent-sky-400 cursor-pointer"
                    title="Deslizar para rebobinar"
                />
            </div>

            <div class="flex items-center gap-2">
                {
                    if props.children.is_empty() {
                        html! {
                            <button
                                onclick={let cb = props.on_export_csv.clone(); move |_| cb.emit(())}
                                class="px-2.5 py-1.5 rounded-lg border border-[var(--line)] bg-[var(--chip)] hover:border-sky-500/50 text-[var(--ink)] flex items-center gap-1.5 transition-all text-[11px] font-medium shadow-xs"
                                title="Descargar registro de simulación en CSV"
                            >
                                <svg class="w-3.5 h-3.5 text-sky-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                    <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
                                    <polyline points="7 10 12 15 17 10" />
                                    <line x1="12" y1="15" x2="12" y2="3" />
                                </svg>
                                <span class="hidden sm:inline">{ "Exportar CSV" }</span>
                            </button>
                        }
                    } else {
                        html! { for props.children.iter() }
                    }
                }

                <button
                    onclick={let cb = props.on_toggle_focus.clone(); move |_| cb.emit(())}
                    class={if props.focus_mode {
                        "p-1.5 rounded-lg border transition-all bg-sky-500 text-white border-sky-400 shadow-xs"
                    } else {
                        "p-1.5 rounded-lg border transition-all border-[var(--line)] bg-[var(--chip)] text-[var(--ink)] hover:border-sky-500/50"
                    }}
                    title="Modo Focus"
                >
                    <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                        <path d="M8 3H5a2 2 0 0 0-2 2v3m18 0V5a2 2 0 0 0-2-2h-3m0 18h3a2 2 0 0 0 2-2v-3M3 16v3a2 2 0 0 0 2 2h3" />
                    </svg>
                </button>

                <button
                    onclick={let cb = props.on_toggle_right_panel.clone(); move |_| cb.emit(())}
                    class={if props.show_right_panel {
                        "p-1.5 rounded-lg border transition-all bg-[var(--chip)] text-sky-400 border-[var(--line)]"
                    } else {
                        "p-1.5 rounded-lg border transition-all bg-[var(--bg)] text-[var(--muted)] border-[var(--line)] hover:border-sky-400"
                    }}
                    title={if props.show_right_panel { "Ocultar Panel Derecho" } else { "Mostrar Panel Derecho" }}
                >
                    <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                        <rect x="3" y="3" width="18" height="18" rx="2" />
                        <path d="M15 3v18" />
                    </svg>
                </button>
            </div>
        </header>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reactor_badge_info_colors_and_labels() {
        assert_eq!(reactor_badge_info(ReactorType::Cstr), ("CSTR", "#10b981"));
        assert_eq!(reactor_badge_info(ReactorType::Batch), ("BATCH", "#ec4899"));
        assert_eq!(reactor_badge_info(ReactorType::Pfr), ("PFR", "#f59e0b"));
    }

    #[test]
    fn test_speeds_definition_constant() {
        assert_eq!(SPEEDS.len(), 4);
        assert_eq!(SPEEDS[0], (SimSpeed::X1, "×1"));
        assert_eq!(SPEEDS[1], (SimSpeed::X5, "×5"));
        assert_eq!(SPEEDS[2], (SimSpeed::X10, "×10"));
        assert_eq!(SPEEDS[3], (SimSpeed::X50, "×50"));
    }
}
