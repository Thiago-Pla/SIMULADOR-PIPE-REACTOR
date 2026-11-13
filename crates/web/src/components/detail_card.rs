//! SCADA Variables de Proceso y Control Térmico.

use common::protocol::dto::{BatchOpDto, BatchPhaseDto, ReactorType};
use yew::prelude::*;

use crate::components::batch_panel::BatchPanel;
use crate::components::pid_panel::PidPanel;

/// Propiedades del componente DetailCard.
#[derive(Properties, PartialEq, Clone)]
pub struct DetailCardProps {
    pub reactor_kind: ReactorType,
    #[prop_or_default]
    pub t_real: Option<f64>,
    #[prop_or_default]
    pub t_measured: Option<f64>,
    #[prop_or_default]
    pub ca: Option<f64>,
    #[prop_or_default]
    pub tj: Option<f64>,
    #[prop_or_default]
    pub pid_auto: bool,
    #[prop_or(330.0)]
    pub pid_sp: f64,
    #[prop_or_default]
    pub manual_valve_pct: f64,
    #[prop_or(1.0)]
    pub kp: f64,
    #[prop_or(10.0)]
    pub ti: f64,
    #[prop_or(0.0)]
    pub td: f64,
    #[prop_or_default]
    pub stiffness_warning: bool,
    #[prop_or_default]
    pub batch_phase: Option<BatchPhaseDto>,
    #[prop_or(1.0)]
    pub zoom_state: f64,
    #[prop_or(false)]
    pub cutaway_active: bool,

    // Caudales bicomponente Tubo A y Tubo B [m^3/s]
    #[prop_or(0.005)]
    pub flow_a: f64,
    #[prop_or(0.005)]
    pub flow_b: f64,
    #[prop_or(2000.0)]
    pub ca_tank: f64,
    #[prop_or(2000.0)]
    pub cb_tank: f64,

    #[prop_or_default]
    pub on_toggle_pid_mode: Callback<bool>,
    #[prop_or_default]
    pub on_setpoint_change: Callback<f64>,
    #[prop_or_default]
    pub on_manual_valve_change: Callback<f64>,
    #[prop_or_default]
    pub on_params_change: Callback<(f64, f64, f64)>,
    #[prop_or_default]
    pub on_feed_change: Callback<(f64, f64)>,
    #[prop_or_default]
    pub on_toggle_closeup: Callback<()>,
    #[prop_or_default]
    pub on_toggle_cutaway: Callback<()>,
    #[prop_or_default]
    pub on_batch_op: Callback<BatchOpDto>,
}

pub fn reactor_name(reactor: ReactorType) -> &'static str {
    match reactor {
        ReactorType::Cstr => "CSTR",
        ReactorType::Batch => "BATCH",
        ReactorType::Pfr => "PFR",
    }
}

pub fn gauge_bar_color(t_k: f64) -> &'static str {
    if t_k < 320.0 {
        "#38bdf8"
    } else if t_k < 335.0 {
        "#10b981"
    } else if t_k < 348.0 {
        "#f59e0b"
    } else {
        "#ef4444"
    }
}

/// Conversión de A en porcentaje, con la concentración inicial de referencia en 1.0 mol/L.
pub fn conversion_label(ca: Option<f64>) -> String {
    match ca {
        Some(ca) => format!(
            "{:.1}%",
            ((1.0 - ca.clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0)
        ),
        None => "0.0%".to_string(),
    }
}

/// Ancho de la barra térmica (escala 280-370 K), con un mínimo visible de 5 %.
pub fn gauge_width_pct(t_k: f64) -> f64 {
    (((t_k - 280.0) / 90.0) * 100.0).clamp(5.0, 100.0)
}

/// Posición sobre la escala 280-370 K.
pub fn setpoint_needle_pct(sp_k: f64) -> f64 {
    (((sp_k - 280.0) / 90.0) * 100.0).clamp(0.0, 100.0)
}

/// Panel lateral derecho con variables de proceso y control PID.
#[function_component(DetailCard)]
pub fn detail_card(props: &DetailCardProps) -> Html {
    let name = reactor_name(props.reactor_kind);
    let t_real_val = props.t_real.unwrap_or(330.0);
    let conversion = conversion_label(props.ca);
    let gauge_pct = gauge_width_pct(t_real_val);
    let sp_needle_pct = setpoint_needle_pct(props.pid_sp);
    let gauge_color = gauge_bar_color(t_real_val);
    let is_cutaway = props.cutaway_active;

    let on_toggle_mode_auto = {
        let cb = props.on_toggle_pid_mode.clone();
        Callback::from(move |_| cb.emit(true))
    };

    let on_toggle_mode_manual = {
        let cb = props.on_toggle_pid_mode.clone();
        Callback::from(move |_| cb.emit(false))
    };

    html! {
        <article
            aria-live="polite"
            class="h-full flex flex-col bg-[var(--panel)]/95 backdrop-blur-xl border border-[var(--line)] rounded-2xl p-4 overflow-y-auto text-xs select-none shadow-xl"
        >
            <div class="flex items-center justify-between gap-2 mb-3">
                <div class="flex items-center gap-1.5 flex-1">
                    <button
                        onclick={on_toggle_mode_auto}
                        class={classes!(
                            "flex-1", "py-1.5", "px-2.5", "rounded-xl", "text-[11px]", "font-bold", "tracking-wider", "transition-all", "cursor-pointer", "shadow-sm", "text-center",
                            if props.pid_auto {
                                "bg-white text-[#0d0f14] shadow-md ring-1 ring-white/60"
                            } else {
                                "bg-[var(--chip)] text-white border border-[var(--line)] hover:border-white/40"
                            }
                        )}
                        title="Modo Automático: el lazo PID modula la válvula"
                    >
                        { "PID AUTO" }
                    </button>

                    <button
                        onclick={on_toggle_mode_manual}
                        class={classes!(
                            "flex-1", "py-1.5", "px-2.5", "rounded-xl", "text-[11px]", "font-bold", "tracking-wider", "transition-all", "cursor-pointer", "shadow-sm", "text-center",
                            if !props.pid_auto {
                                "bg-amber-500 text-white shadow-md ring-1 ring-amber-400"
                            } else {
                                "bg-[var(--chip)] text-white border border-[var(--line)] hover:border-white/40"
                            }
                        )}
                        title="Modo Manual: ajuste libre de apertura de válvula"
                    >
                        { "MANUAL" }
                    </button>
                </div>

                <button
                    onclick={let cb = props.on_toggle_cutaway.clone(); move |_| cb.emit(())}
                    class={classes!(
                        "w-8", "h-8", "rounded-xl", "border", "transition-all", "flex", "items-center", "justify-center", "font-bold", "text-xs", "cursor-pointer", "shadow-sm",
                        if is_cutaway {
                            "bg-sky-500 text-white border-sky-400 ring-2 ring-sky-300/40"
                        } else {
                            "bg-[var(--chip)] text-white border-[var(--line)] hover:border-white/40"
                        }
                    )}
                    title={if is_cutaway { "Desactivar Visión Interna" } else { "Activar Visión Interna del Reactor" }}
                >
                    <svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
                        <circle cx="12" cy="12" r="3" />
                    </svg>
                </button>
            </div>

            <div class="flex items-center justify-between mb-3 px-0.5">
                <div>
                    <span class="text-[10px] tracking-[0.16em] uppercase font-bold text-white">
                        { "UNIDAD OPERATIVA" }
                    </span>
                    <h1 class="text-xl font-black text-white tracking-tight mt-0.5">
                        { name }
                    </h1>
                </div>

                <div class="flex items-center gap-1.5">
                    {
                        if props.stiffness_warning {
                            html! {
                                <span class="px-2.5 py-1 rounded-full font-bold text-[10px] bg-red-500/25 text-white border border-red-400 animate-pulse">
                                    { "RIGIDEZ" }
                                </span>
                            }
                        } else {
                            html! {
                                <span class="px-2.5 py-1 rounded-full font-bold text-[10px] bg-emerald-500/20 text-emerald-300 border border-emerald-400/50">
                                    { "ESTABLE" }
                                </span>
                            }
                        }
                    }
                </div>
            </div>

            <PidPanel
                auto={props.pid_auto}
                setpoint_k={props.pid_sp}
                manual_valve_pct={props.manual_valve_pct}
                kp={props.kp}
                ti={props.ti}
                td={props.td}
                flow_a={props.flow_a}
                flow_b={props.flow_b}
                ca_tank={props.ca_tank}
                cb_tank={props.cb_tank}
                on_toggle_mode={props.on_toggle_pid_mode.clone()}
                on_setpoint_change={props.on_setpoint_change.clone()}
                on_manual_valve_change={props.on_manual_valve_change.clone()}
                on_params_change={props.on_params_change.clone()}
                on_feed_change={props.on_feed_change.clone()}
            />

            <div class="bg-[var(--chip)]/85 px-3 py-2 rounded-xl border border-[var(--line)] flex items-center justify-between mb-3">
                <span class="text-[11px] font-semibold text-white">{ "Salida de Proceso" }</span>
                <span class="font-extrabold text-[13px] text-emerald-400 tabular-nums tracking-tight">
                    { format!("Conversión: {}", conversion) }
                </span>
            </div>

            <div class="border-t border-[var(--line)] pt-3 mb-3 flex flex-col gap-2">
                <div class="flex items-center justify-between text-[10.5px] tracking-[0.14em] uppercase font-bold text-white px-0.5">
                    <span>{ "VARIABLES DE PROCESO" }</span>
                    <svg class="w-3.5 h-3.5 text-white" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <polyline points="6 9 12 15 18 9" />
                    </svg>
                </div>

                <div class="grid grid-cols-2 gap-2 text-[11px]">
                    <div class="bg-[var(--chip)]/75 p-2.5 rounded-xl border border-[var(--line)] flex flex-col">
                        <span class="text-white text-[10px] font-semibold">{ "Temp. Real Reactor" }</span>
                        <span class="font-extrabold text-base text-white mt-0.5 tabular-nums tracking-tight">
                            {
                                if let Some(t) = props.t_real {
                                    format!("{:.1} K", t)
                                } else {
                                    "---".to_string()
                                }
                            }
                        </span>
                        <span class="text-[10px] text-white font-medium tabular-nums">
                            {
                                if let Some(t) = props.t_real {
                                    format!("({:.1} °C)", t - 273.15)
                                } else {
                                    "".to_string()
                                }
                            }
                        </span>
                    </div>

                    <div class="bg-[var(--chip)]/75 p-2.5 rounded-xl border border-[var(--line)] flex flex-col">
                        <span class="text-white text-[10px] font-semibold">{ "Temp. Medida RTD" }</span>
                        <span class="font-extrabold text-base text-white mt-0.5 tabular-nums tracking-tight">
                            {
                                if let Some(tm) = props.t_measured {
                                    format!("{:.1} K", tm)
                                } else {
                                    "---".to_string()
                                }
                            }
                        </span>
                        <span class="text-[10px] text-amber-300 font-bold tabular-nums">
                            { format!("SP: {:.1} K", props.pid_sp) }
                        </span>
                    </div>

                    <div class="bg-[var(--chip)]/75 p-2.5 rounded-xl border border-[var(--line)] flex flex-col">
                        <span class="text-white text-[10px] font-semibold">{ "Conversión de A" }</span>
                        <span class="font-extrabold text-base text-emerald-400 mt-0.5 tabular-nums tracking-tight">
                            { conversion }
                        </span>
                        <span class="text-[10px] text-white font-medium">{ "Rendimiento" }</span>
                    </div>

                    <div class="bg-[var(--chip)]/75 p-2.5 rounded-xl border border-[var(--line)] flex flex-col">
                        <span class="text-white text-[10px] font-semibold">{ "Temp. Camisa" }</span>
                        <span class="font-extrabold text-base text-sky-300 mt-0.5 tabular-nums tracking-tight">
                            {
                                if let Some(tj) = props.tj {
                                    format!("{:.1} K", tj)
                                } else {
                                    "---".to_string()
                                }
                            }
                        </span>
                        <span class="text-[10px] text-white font-medium">{ "Refrigerante" }</span>
                    </div>
                </div>

                <div class="mt-1 bg-[var(--chip)]/75 p-2.5 rounded-xl border border-[var(--line)]">
                    <div class="flex justify-between items-center text-[11px] mb-1.5">
                        <span class="font-bold text-white">{ "Evolución Térmica" }</span>
                        <span class="text-amber-300 font-extrabold tabular-nums">{ format!("SP: {:.1} K", props.pid_sp) }</span>
                    </div>
                    <div class="relative w-full h-3 bg-[var(--bg)] rounded-full overflow-hidden border border-[var(--line)]">
                        <div
                            class="h-full rounded-full transition-all duration-300 shadow-sm"
                            style={format!("width: {:.1}%; background-color: {};", gauge_pct, gauge_color)}
                        />
                        <div
                            class="absolute top-0 bottom-0 w-1 bg-white z-10 shadow-md ring-1 ring-black"
                            style={format!("left: {:.1}%;", sp_needle_pct)}
                            title={format!("SP: {:.1} K", props.pid_sp)}
                        />
                    </div>
                    <div class="flex justify-between text-[10px] text-white font-bold mt-1.5 tabular-nums">
                        <span>{ "280 K" }</span>
                        <span class="text-sky-300 font-extrabold">
                            {
                                if let Some(tj) = props.tj {
                                    format!("Camisa: {:.1} K", tj)
                                } else {
                                    "Camisa: --- K".to_string()
                                }
                            }
                        </span>
                        <span>{ "370 K" }</span>
                    </div>
                </div>
            </div>

            {
                if props.reactor_kind == ReactorType::Batch {
                    html! {
                        <BatchPanel
                            current_phase={props.batch_phase}
                            on_batch_op={props.on_batch_op.clone()}
                        />
                    }
                } else {
                    html! {}
                }
            }

            <button
                onclick={
                    let cb = props.on_toggle_cutaway.clone();
                    move |_| cb.emit(())
                }
                class={classes!(
                    "w-full", "mt-auto", "p-2.5", "rounded-xl", "border", "transition-all", "flex", "items-center", "justify-between", "cursor-pointer", "shadow-sm",
                    if is_cutaway {
                        "bg-sky-500/25 border-sky-400 text-white ring-1 ring-sky-400/50"
                    } else {
                        "bg-[var(--chip)] border-[var(--line)] hover:border-white/40 text-white"
                    }
                )}
            >
                <div class="flex items-center gap-2.5">
                    <div class={classes!(
                        "w-8", "h-8", "rounded-lg", "flex", "items-center", "justify-center", "font-bold", "text-[10px]",
                        if is_cutaway { "bg-sky-500 text-white" } else { "bg-[var(--bg)] text-sky-300" }
                    )}>
                        <svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                            <path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
                            <circle cx="12" cy="12" r="3" />
                        </svg>
                    </div>
                    <div class="text-left">
                        <div class="font-bold text-[11.5px] leading-tight text-white">
                            { if is_cutaway { "Visión Interna: ACTIVA" } else { "Visión Interna" } }
                        </div>
                        <div class="text-[10px] text-white font-medium">
                            { if is_cutaway { "Ocultar corte interior" } else { "Corte longitudinal del reactor" } }
                        </div>
                    </div>
                </div>
                <svg class="w-4 h-4 text-white" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                    <polyline points="9 18 15 12 9 6" />
                </svg>
            </button>
        </article>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reactor_name() {
        assert_eq!(reactor_name(ReactorType::Cstr), "CSTR");
        assert_eq!(reactor_name(ReactorType::Batch), "BATCH");
        assert_eq!(reactor_name(ReactorType::Pfr), "PFR");
    }

    #[test]
    fn test_gauge_color_thresholds() {
        assert_eq!(gauge_bar_color(310.0), "#38bdf8");
        assert_eq!(gauge_bar_color(330.0), "#10b981");
        assert_eq!(gauge_bar_color(340.0), "#f59e0b");
        assert_eq!(gauge_bar_color(360.0), "#ef4444");
    }

    #[test]
    fn test_conversion_label_clamps_and_formats() {
        assert_eq!(conversion_label(None), "0.0%");
        assert_eq!(conversion_label(Some(1.0)), "0.0%");
        assert_eq!(conversion_label(Some(0.25)), "75.0%");
        assert_eq!(conversion_label(Some(-0.5)), "100.0%");
        assert_eq!(conversion_label(Some(3.0)), "0.0%");
    }

    #[test]
    fn test_gauge_width_scale_280_to_370() {
        assert_eq!(gauge_width_pct(280.0), 5.0);
        assert_eq!(gauge_width_pct(325.0), 50.0);
        assert_eq!(gauge_width_pct(370.0), 100.0);
        assert_eq!(gauge_width_pct(500.0), 100.0);
    }

    #[test]
    fn test_setpoint_needle_position() {
        assert_eq!(setpoint_needle_pct(280.0), 0.0);
        assert_eq!(setpoint_needle_pct(325.0), 50.0);
        assert_eq!(setpoint_needle_pct(100.0), 0.0);
    }
}
