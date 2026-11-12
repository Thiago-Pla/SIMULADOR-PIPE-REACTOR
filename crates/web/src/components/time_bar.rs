//! Componente de Barra Superior de Control de Tiempo y Velocidades.

use common::protocol::dto::{ReactorType, SimSpeed};
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;
use yew::prelude::*;

pub const SPEEDS: [(SimSpeed, &str); 4] = [
    (SimSpeed::X1, "×1"),
    (SimSpeed::X5, "×5"),
    (SimSpeed::X10, "×10"),
    (SimSpeed::X50, "×50"),
];

/// Propiedades del componente `TimeBar`.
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
    #[prop_or(false)]
    pub has_alarm: bool,
    #[prop_or_default]
    pub children: Children,
}

pub fn reactor_badge_info(reactor: ReactorType) -> (&'static str, &'static str) {
    match reactor {
        ReactorType::Cstr => ("CSTR", "#10b981"),
        ReactorType::Batch => ("BATCH", "#ec4899"),
        ReactorType::Pfr => ("PFR", "#f59e0b"),
    }
}

/// Barra superior de control del simulador.
#[function_component(TimeBar)]
pub fn time_bar(props: &TimeBarProps) -> Html {
    let (reactor_label, reactor_color) = reactor_badge_info(props.selected_reactor);
    let is_paused = props.speed == SimSpeed::Paused;

    let on_toggle_play_pause = {
        let cb = props.on_speed_change.clone();
        Callback::from(move |_| {
            if is_paused {
                cb.emit(SimSpeed::X1);
            } else {
                cb.emit(SimSpeed::Paused);
            }
        })
    };

    html! {
        <header class="h-14 px-4 bg-[var(--panel)]/95 backdrop-blur-xl border-b border-[var(--line)] flex items-center justify-between gap-3 text-xs select-none shadow-sm z-30">
            <div class="flex items-center gap-2.5">
                <div class="flex items-center gap-2 px-2.5 py-1.5 rounded-xl bg-[var(--chip)] border border-[var(--line)]">
                    <div class="w-6 h-6 rounded-lg bg-white text-[#0d0f14] flex items-center justify-center shadow-sm">
                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="currentColor">
                            <path d="M13 2L3 14h9l-1 8 10-12h-9l1-8z" />
                        </svg>
                    </div>
                    <span class="font-bold tracking-wider text-[11.5px] text-white uppercase hidden sm:inline">
                        { "OPSMASTER · REACTOR" }
                    </span>
                </div>

                <button
                    onclick={let cb = props.on_toggle_left_panel.clone(); move |_| cb.emit(())}
                    class={if props.show_left_panel {
                        "p-2 rounded-xl border transition-all bg-white text-[#0d0f14] border-white shadow-sm cursor-pointer"
                    } else {
                        "p-2 rounded-xl border transition-all bg-[var(--chip)] text-white border-[var(--line)] hover:border-white/40 cursor-pointer"
                    }}
                    title={if props.show_left_panel { "Ocultar Panel Izquierdo" } else { "Mostrar Panel Izquierdo" }}
                >
                    <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                        <rect x="3" y="3" width="18" height="18" rx="2" />
                        <path d="M9 3v18" />
                    </svg>
                </button>

                <button
                    onclick={let cb = props.on_go_to_lobby.clone(); move |_| cb.emit(())}
                    class="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-[var(--chip)] border border-[var(--line)] hover:border-white/40 text-white transition-all font-semibold text-[11.5px] cursor-pointer"
                    title="Salir al Menú Principal / Galería 3D"
                >
                    <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                        <path d="M19 12H5M12 19l-7-7 7-7" />
                    </svg>
                    <span>{ "Lobby" }</span>
                </button>
            </div>

            <div class="flex items-center gap-2.5">
                <div class={classes!(
                    "px-4", "py-1.5", "rounded-xl", "font-bold", "text-xs", "tracking-wide", "flex", "items-center", "gap-2", "shadow-md",
                    if props.has_alarm {
                        "bg-red-600 text-white border border-red-400"
                    } else {
                        "bg-white text-[#0d0f14] border border-white"
                    }
                )}>
                    <span
                        class="w-2.5 h-2.5 rounded-full"
                        style={format!("background-color: {}", if props.has_alarm { "#ffffff" } else { reactor_color })}
                    />
                    <span>{ format!("REACTOR {}", reactor_label) }</span>
                </div>

                <div class="flex items-center gap-1 bg-[var(--bg)]/90 p-1 rounded-xl border border-[var(--line)]">
                    <button
                        onclick={on_toggle_play_pause}
                        class={if is_paused {
                            "px-3 py-1 rounded-lg text-[11px] font-bold transition-all bg-emerald-500 hover:bg-emerald-400 text-white shadow-sm flex items-center gap-1.5 cursor-pointer"
                        } else {
                            "px-3 py-1 rounded-lg text-[11px] font-bold transition-all bg-red-600 hover:bg-red-500 text-white shadow-sm flex items-center gap-1.5 cursor-pointer"
                        }}
                        title={if is_paused { "Reanudar simulación (Play)" } else { "Pausar simulación" }}
                    >
                        {
                            if is_paused {
                                html! {
                                    <>
                                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="currentColor">
                                            <polygon points="6 4 20 12 6 20 6 4" />
                                        </svg>
                                        <span>{ "Play" }</span>
                                    </>
                                }
                            } else {
                                html! {
                                    <>
                                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="currentColor">
                                            <rect x="6" y="4" width="4" height="16" rx="1" />
                                            <rect x="14" y="4" width="4" height="16" rx="1" />
                                        </svg>
                                        <span>{ "Pausa" }</span>
                                    </>
                                }
                            }
                        }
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
                                        "px-2.5 py-1 rounded-lg text-[11.5px] font-bold transition-all bg-sky-500 text-white shadow-sm cursor-pointer"
                                    } else {
                                        "px-2.5 py-1 rounded-lg text-[11.5px] font-semibold transition-all text-white/85 hover:text-white hover:bg-[var(--chip)] cursor-pointer"
                                    }}
                                >
                                    { text }
                                </button>
                            }
                        }).collect::<Html>()
                    }
                </div>

                <div class="hidden lg:flex items-center gap-2.5 bg-[var(--bg)]/90 px-3 py-1.5 rounded-xl border border-[var(--line)] w-56">
                    <span class="text-xs text-white font-bold whitespace-nowrap tabular-nums">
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
                        class="w-full accent-sky-400 cursor-pointer h-1.5 bg-[var(--chip)] rounded-lg"
                        title="Deslizar para rebobinar el tiempo físico"
                    />
                </div>
            </div>

            <div class="flex items-center gap-2">
                <div class="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-[var(--chip)] border border-[var(--line)] text-white text-xs">
                    <span class="w-2 h-2 rounded-full bg-emerald-400" />
                    <span class="font-bold">
                        { if props.room_id.is_empty() { "SALA LOCAL".to_string() } else { format!("SALA #{}", props.room_id) } }
                    </span>
                </div>

                {
                    if props.children.is_empty() {
                        html! {
                            <button
                                onclick={let cb = props.on_export_csv.clone(); move |_| cb.emit(())}
                                class="px-3 py-1.5 rounded-xl border border-[var(--line)] bg-[var(--chip)] hover:border-white/40 text-white flex items-center gap-1.5 transition-all text-xs font-semibold shadow-xs cursor-pointer"
                                title="Descargar registro de telemetría en CSV"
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
                        "p-2 rounded-xl border transition-all bg-sky-500 text-white border-sky-400 shadow-sm cursor-pointer"
                    } else {
                        "p-2 rounded-xl border transition-all border-[var(--line)] bg-[var(--chip)] text-white hover:border-white/40 cursor-pointer"
                    }}
                    title="Modo Focus (pantalla 3D completa)"
                >
                    <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                        <path d="M8 3H5a2 2 0 0 0-2 2v3m18 0V5a2 2 0 0 0-2-2h-3m0 18h3a2 2 0 0 0 2-2v-3M3 16v3a2 2 0 0 0 2 2h3" />
                    </svg>
                </button>

                <button
                    onclick={let cb = props.on_toggle_right_panel.clone(); move |_| cb.emit(())}
                    class={if props.show_right_panel {
                        "p-2 rounded-xl border transition-all bg-white text-[#0d0f14] border-white shadow-sm cursor-pointer"
                    } else {
                        "p-2 rounded-xl border transition-all bg-[var(--chip)] text-white border-[var(--line)] hover:border-white/40 cursor-pointer"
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
