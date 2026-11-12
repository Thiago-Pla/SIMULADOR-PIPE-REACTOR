//! SCADA Variables de Proceso y Control Termico.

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
    /// Operaciones de batch (cargar, reaccionar, vaciar) que emite el BatchPanel.
    #[prop_or_default]
    pub on_batch_op: Callback<BatchOpDto>,
}

fn reactor_name(reactor: ReactorType) -> &'static str {
    match reactor {
        ReactorType::Cstr => "CSTR",
        ReactorType::Batch => "BATCH",
        ReactorType::Pfr => "PFR",
    }
}

fn gauge_bar_color(t_k: f64) -> &'static str {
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

/// Conversion de A en porcentaje, con la concentracion inicial de referencia en 1.0 mol/L.
fn conversion_label(ca: Option<f64>) -> String {
    match ca {
        Some(ca) => format!(
            "{:.1}%",
            ((1.0 - ca.clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0)
        ),
        None => "0.0%".to_string(),
    }
}

/// Ancho de la barra termica (escala 280-370 K), con un minimo visible de 5 %.
fn gauge_width_pct(t_k: f64) -> f64 {
    (((t_k - 280.0) / 90.0) * 100.0).clamp(5.0, 100.0)
}

/// Posicion sobre la escala 280-370 K.
fn setpoint_needle_pct(sp_k: f64) -> f64 {
    (((sp_k - 280.0) / 90.0) * 100.0).clamp(0.0, 100.0)
}

/// SCADA con variables de proceso, barra de evolucion termica y panel PID.
#[function_component(DetailCard)]
pub fn detail_card(props: &DetailCardProps) -> Html {
    let name = reactor_name(props.reactor_kind);

    let t_real_val = props.t_real.unwrap_or(330.0);
    let conversion = conversion_label(props.ca);

    let gauge_pct = gauge_width_pct(t_real_val);
    let sp_needle_pct = setpoint_needle_pct(props.pid_sp);
    let gauge_color = gauge_bar_color(t_real_val);

    let is_closeup = props.zoom_state > 2.0;

    html! {
        <article
            aria-live="polite"
            class="h-full flex flex-col bg-[var(--panel)] border border-[var(--line)] rounded-xl p-4 overflow-y-auto text-xs select-none"
        >
            <span class="text-[9.5px] tracking-[0.18em] uppercase font-semibold text-[var(--muted)]">
                { "Reactor Químico" }
            </span>

            <h1 class="text-2xl font-bold text-[var(--ink)] mt-1 tracking-tight">
                { name }
            </h1>

            <div class="flex flex-wrap items-center gap-1.5 mt-2 mb-3.5">
                <span
                    class={if props.pid_auto {
                        "px-2.5 py-0.5 rounded-full font-semibold text-[10.5px] flex items-center gap-1.5 bg-sky-500/15 text-sky-400 border border-sky-500/30"
                    } else {
                        "px-2.5 py-0.5 rounded-full font-semibold text-[10.5px] flex items-center gap-1.5 bg-amber-500/15 text-amber-300 border border-amber-500/30"
                    }}
                >
                    <span class={if props.pid_auto { "w-1.5 h-1.5 rounded-full bg-sky-400 animate-pulse" } else { "w-1.5 h-1.5 rounded-full bg-amber-400" }} />
                    { if props.pid_auto { "PID Auto" } else { "Modo Manual" } }
                </span>

                {
                    if let Some(phase) = props.batch_phase {
                        let phase_text = match phase {
                            BatchPhaseDto::Idle => "INACTIVO",
                            BatchPhaseDto::Charging => "CARGANDO",
                            BatchPhaseDto::Reacting => "REACCIONANDO",
                            BatchPhaseDto::Draining => "DESCARGANDO",
                        };
                        html! {
                            <span class="px-2.5 py-0.5 rounded-full font-semibold text-[10.5px] bg-pink-500/15 text-pink-300 border border-pink-500/30 uppercase">
                                { format!("Fase: {}", phase_text) }
                            </span>
                        }
                    } else {
                        html! {}
                    }
                }

                <span
                    class={if props.stiffness_warning {
                        "px-2.5 py-0.5 rounded-full font-medium text-[10.5px] flex items-center gap-1 bg-rose-500/20 text-rose-300 border border-rose-500/40 font-bold"
                    } else {
                        "px-2.5 py-0.5 rounded-full font-medium text-[10.5px] flex items-center gap-1 bg-[var(--chip)] text-[var(--muted)] border border-[var(--line)]"
                    }}
                >
                    { if props.stiffness_warning { "Alerta" } else { "Normal" } }
                </span>
            </div>

            <div class="border-t border-[var(--line)] pt-3 mb-3.5">
                <div class="text-[10px] tracking-wider uppercase font-semibold text-[var(--muted)] mb-2">
                    { "Variables de Proceso" }
                </div>
                <div class="grid grid-cols-2 gap-2 text-[11px]">
                    <div class="bg-[var(--chip)] p-2 rounded-lg border border-[var(--line)] flex flex-col">
                        <span class="text-[var(--muted)] text-[10px]">{ "T real Reactor" }</span>
                        <span class="font-bold text-sm text-[var(--ink)] mt-0.5">
                            {
                                if let Some(t) = props.t_real {
                                    format!("{:.1} K ({:.1} °C)", t, t - 273.15)
                                } else {
                                    "---".to_string()
                                }
                            }
                        </span>
                    </div>

                    <div class="bg-[var(--chip)] p-2 rounded-lg border border-[var(--line)] flex flex-col">
                        <span class="text-[var(--muted)] text-[10px]">{ "T medida" }</span>
                        <span class="font-bold text-sm text-[var(--ink)] mt-0.5">
                            {
                                if let Some(tm) = props.t_measured {
                                    format!("{:.1} K", tm)
                                } else {
                                    "---".to_string()
                                }
                            }
                        </span>
                    </div>

                    <div class="bg-[var(--chip)] p-2 rounded-lg border border-[var(--line)] flex flex-col">
                        <span class="text-[var(--muted)] text-[10px]">{ "Conversion X_A" }</span>
                        <span class="font-bold text-sm text-emerald-400 mt-0.5">{ conversion }</span>
                    </div>

                    <div class="bg-[var(--chip)] p-2 rounded-lg border border-[var(--line)] flex flex-col">
                        <div class="flex justify-between items-center text-[10px]">
                            <span class="text-[var(--muted)]">{ "T_j chaqueta fria" }</span>
                            {
                                if props.pid_auto {
                                    html! {
                                        <span class="text-[8.5px] px-1 py-0.2 rounded font-bold bg-sky-500/20 text-sky-400 border border-sky-500/30">
                                            { "🤖 AUTO" }
                                        </span>
                                    }
                                } else {
                                    html! {}
                                }
                            }
                        </div>
                        <span class="font-bold text-sm text-sky-400 mt-0.5">
                            {
                                if let Some(tj) = props.tj {
                                    format!("{:.1} K", tj)
                                } else {
                                    "---".to_string()
                                }
                            }
                        </span>
                    </div>
                </div>

                <div class="mt-2 bg-[var(--chip)] p-2 rounded-lg border border-[var(--line)]">
                    <div class="flex justify-between items-center text-[10px] text-[var(--muted)] mb-1">
                        <span class="font-medium text-[var(--ink)]">{ "Evolución térmica" }</span>
                        <span class="font-mono text-amber-300 font-semibold">{ format!("SP: {:.1} K", props.pid_sp) }</span>
                    </div>
                    <div class="relative w-full h-2.5 bg-[var(--bg)] rounded-full overflow-hidden border border-[var(--line)]">
                        <div
                            class="h-full rounded-full transition-all duration-300"
                            style={format!("width: {:.1}%; background-color: {};", gauge_pct, gauge_color)}
                        />
                        <div
                            class="absolute top-0 bottom-0 w-1 bg-amber-400 z-10 shadow-xs"
                            style={format!("left: {:.1}%;", sp_needle_pct)}
                            title={format!("SP: {:.1} K", props.pid_sp)}
                        />
                    </div>
                    <div class="flex justify-between text-[9px] text-[var(--muted)] mt-1 font-mono">
                        <span>{ "280 K (7°C)" }</span>
                        <span class="text-sky-400 font-bold">
                            {
                                if let Some(tj) = props.tj {
                                    format!("Chaqueta: {:.1} K", tj)
                                } else {
                                    "Chaqueta: --- K".to_string()
                                }
                            }
                        </span>
                        <span>{ "370 K (97°C)" }</span>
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

            <button
                onclick={
                    let cb = props.on_toggle_closeup.clone();
                    move |_| cb.emit(())
                }
                class={if is_closeup {
                    "w-full mt-auto p-2.5 rounded-xl border transition-all flex items-center justify-between text-left shadow-sm bg-sky-500/20 border-sky-500/60 text-white"
                } else {
                    "w-full mt-auto p-2.5 rounded-xl border transition-all flex items-center justify-between text-left shadow-sm bg-[var(--chip)] border-[var(--line)] hover:border-sky-500/40 text-[var(--ink)]"
                }}
            >
                <div class="flex items-center gap-2.5">
                    <div class="w-9 h-9 rounded-full border border-[var(--line)] bg-[var(--panel)] flex items-center justify-center">
                        <div class={if is_closeup { "w-5 h-5 rounded-full flex items-center justify-center text-[9px] font-bold bg-sky-500 text-white" } else { "w-5 h-5 rounded-full flex items-center justify-center text-[9px] font-bold bg-[var(--line)] text-[var(--muted)]" }}>
                            { if is_closeup { "2.6×" } else { "1.0×" } }
                        </div>
                    </div>
                    <div>
                        <div class="font-semibold text-xs text-[var(--ink)]">
                            { if is_closeup { "Alejar" } else { "Inspección Interna (Zoom 2.6×)" } }
                        </div>
                        <div class="text-[10px] text-[var(--muted)]">
                            { if is_closeup { "Restablecer escala 1.0×" } else { "Vista de tubos" } }
                        </div>
                    </div>
                </div>

                <svg
                    class={if is_closeup { "w-4 h-4 text-sky-400 rotate-180 transition-transform duration-200" } else { "w-4 h-4 text-[var(--muted)] transition-transform duration-200" }}
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                >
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
