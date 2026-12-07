use common::protocol::dto::{BatchOpDto, BatchPhaseDto, ReactorType};
use yew::prelude::*;

use crate::components::batch_panel::BatchPanel;
use crate::components::pid_panel::PidPanel;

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
    #[prop_or(false)]
    pub read_only: bool,

    #[prop_or(0.005)]
    pub flow_a: f64,
    #[prop_or(0.005)]
    pub flow_b: f64,
    #[prop_or(4000.0)]
    pub ca_tank: f64,
    #[prop_or(4000.0)]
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
    #[prop_or_default]
    pub on_close_drawer: Option<Callback<()>>,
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

pub fn conversion_label(ca: Option<f64>) -> String {
    match ca {
        Some(ca) => format!(
            "{:.1}%",
            ((1.0 - ca.clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0)
        ),
        None => "0.0%".to_string(),
    }
}

pub fn gauge_width_pct(t_k: f64) -> f64 {
    (((t_k - 280.0) / 90.0) * 100.0).clamp(5.0, 100.0)
}

pub fn setpoint_needle_pct(sp_k: f64) -> f64 {
    (((sp_k - 280.0) / 90.0) * 100.0).clamp(0.0, 100.0)
}

#[function_component(DetailCard)]
pub fn detail_card(props: &DetailCardProps) -> Html {
    let name = reactor_name(props.reactor_kind);
    let t_real_val = props.t_real.unwrap_or(330.0);
    let conversion = conversion_label(props.ca);
    let gauge_pct = gauge_width_pct(t_real_val);
    let sp_needle_pct = setpoint_needle_pct(props.pid_sp);
    let _gauge_color = gauge_bar_color(t_real_val);
    let is_cutaway = props.cutaway_active;
    let is_read_only = props.read_only;
    let active_cells = ((gauge_pct / 100.0) * 36.0).round().clamp(1.0, 36.0) as usize;

    let on_toggle_mode_auto = {
        let cb = props.on_toggle_pid_mode.clone();
        Callback::from(move |_| {
            if !is_read_only {
                cb.emit(true);
            }
        })
    };

    let on_toggle_mode_manual = {
        let cb = props.on_toggle_pid_mode.clone();
        Callback::from(move |_| {
            if !is_read_only {
                cb.emit(false);
            }
        })
    };

    html! {
        <article
            aria-live="polite"
            class="h-full flex flex-col gap-2.5 bg-[#080d14]/70 backdrop-blur-md p-2.5 sm:p-3 overflow-y-auto text-xs select-none text-[var(--ink)]"
        >
            {
                if let Some(on_close) = &props.on_close_drawer {
                    let on_close = on_close.clone();
                    html! {
                        <div class="lg:hidden flex items-center justify-between pb-1.5 border-b border-[var(--line)]">
                            <span class="jf-tiny font-semibold text-[var(--coral)]">{ "CONTROL & TELEMETRÍA" }</span>
                            <button
                                type="button"
                                onclick={move |_| on_close.emit(())}
                                class="jf-btn !px-2 !py-1 !text-[10px]"
                            >
                                { "✕ Cerrar" }
                            </button>
                        </div>
                    }
                } else {
                    html! {}
                }
            }

            {
                if is_read_only {
                    html! {
                        <div class="jf-card !bg-[#091018]/90 px-2.5 py-2 flex items-center justify-between gap-2 border border-[var(--line)]">
                            <span class="jf-tiny !text-[9.5px] font-semibold !text-[var(--ink)]">
                                { "MODO VISUALIZADOR · CONTROLES EN SOLO LECTURA" }
                            </span>
                            <span class="jf-tag idle">{ "VISOR" }</span>
                        </div>
                    }
                } else {
                    html! {}
                }
            }

            <section class="jf-card p-3 flex flex-col gap-2.5">
                <div class="jf-ct">
                    <span>{ "CARGA TÉRMICA Y KPIS" }</span>
                    <small>{ "04" }</small>
                </div>

                <div class="flex items-center justify-between gap-1.5 flex-wrap">
                    <div class="flex items-center gap-1.5">
                        <span class="font-display font-bold text-sm text-[var(--ink)]">
                            { name }
                        </span>
                        <span class={if props.pid_auto { "jf-tag" } else { "jf-tag hot" }}>
                            { if props.pid_auto { "PID AUTO" } else { "MANUAL" } }
                        </span>
                        {
                            if props.stiffness_warning {
                                html! {
                                    <span class="jf-tag hot animate-pulse">{ "RIGIDEZ" }</span>
                                }
                            } else {
                                html! {
                                    <span class="jf-tag">{ "ESTABLE" }</span>
                                }
                            }
                        }
                    </div>

                    <button
                        onclick={let cb = props.on_toggle_cutaway.clone(); move |_| cb.emit(())}
                        class={classes!(
                            "jf-btn", "flex", "items-center", "gap-1", "!px-2", "!py-1", "!text-[10px]",
                            if is_cutaway { Some("on") } else { None }
                        )}
                        title={if is_cutaway { "Desactivar Visión Interna" } else { "Activar Visión Interna del Reactor" }}
                    >
                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                            <path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
                            <circle cx="12" cy="12" r="3" />
                        </svg>
                        <span>{ if is_cutaway { "Corte ON" } else { "Visión Interna" } }</span>
                    </button>
                </div>

                <div class="grid grid-cols-2 gap-1.5">
                    <button
                        disabled={is_read_only}
                        onclick={on_toggle_mode_auto}
                        class={classes!(
                            "jf-btn", "!py-1.5", "!text-[10.5px]", "text-center",
                            if props.pid_auto { Some("teal-on") } else { None }
                        )}
                        title={if is_read_only { "Solo lectura (Visualizador)" } else { "Modo Automático: el lazo PID modula la válvula" }}
                    >
                        { "PID AUTO" }
                    </button>
                    <button
                        disabled={is_read_only}
                        onclick={on_toggle_mode_manual}
                        class={classes!(
                            "jf-btn", "!py-1.5", "!text-[10.5px]", "text-center",
                            if !props.pid_auto { Some("on") } else { None }
                        )}
                        title={if is_read_only { "Solo lectura (Visualizador)" } else { "Modo Manual: ajuste libre de apertura de válvula" }}
                    >
                        { "MANUAL" }
                    </button>
                </div>

                <div class="grid grid-cols-2 gap-2">
                    <div class="bg-[#091018]/80 p-2 rounded-xl border border-[var(--line)] flex flex-col justify-between">
                        <span class="jf-tiny !text-[9px]">{ "Temp. Real Reactor" }</span>
                        <div class="jf-big !text-2xl mt-1">
                            {
                                if let Some(t) = props.t_real {
                                    html! { <>{ format!("{:.1}", t) }<small>{ "K" }</small></> }
                                } else {
                                    html! { "---" }
                                }
                            }
                        </div>
                        <span class="jf-tiny !text-[9px] mt-1">
                            {
                                if let Some(t) = props.t_real {
                                    format!("{:.1} °C", t - 273.15)
                                } else {
                                    "-- °C".to_string()
                                }
                            }
                        </span>
                    </div>

                    <div class="bg-[#091018]/80 p-2 rounded-xl border border-[var(--line)] flex flex-col justify-between">
                        <span class="jf-tiny !text-[9px]">{ "Temp. Medida RTD" }</span>
                        <div class="jf-big !text-2xl mt-1">
                            {
                                if let Some(tm) = props.t_measured {
                                    html! { <>{ format!("{:.1}", tm) }<small>{ "K" }</small></> }
                                } else {
                                    html! { "---" }
                                }
                            }
                        </div>
                        <span class="jf-tiny !text-[9px] !text-[var(--coral)] font-semibold mt-1">
                            { format!("SP {:.1} K", props.pid_sp) }
                        </span>
                    </div>

                    <div class="bg-[#091018]/80 p-2 rounded-xl border border-[var(--line)] flex flex-col justify-between">
                        <span class="jf-tiny !text-[9px]">{ "Conversión de A" }</span>
                        <div class="jf-big !text-2xl !text-[var(--teal)] mt-1">
                            { conversion.trim_end_matches('%') }
                            <small>{ "%" }</small>
                        </div>
                        <span class="jf-tiny !text-[9px] mt-1">{ "Rendimiento" }</span>
                    </div>

                    <div class="bg-[#091018]/80 p-2 rounded-xl border border-[var(--line)] flex flex-col justify-between">
                        <span class="jf-tiny !text-[9px]">{ "Temp. Camisa" }</span>
                        <div class="jf-big !text-2xl mt-1">
                            {
                                if let Some(tj) = props.tj {
                                    html! { <>{ format!("{:.1}", tj) }<small>{ "K" }</small></> }
                                } else {
                                    html! { "---" }
                                }
                            }
                        </div>
                        <span class="jf-tiny !text-[9px] mt-1">{ "Refrigerante" }</span>
                    </div>
                </div>

                <div class="bg-[#091018]/80 p-2 rounded-xl border border-[var(--line)] flex flex-col gap-1.5">
                    <div class="flex justify-between items-center">
                        <span class="jf-tiny !text-[9.5px] font-semibold !text-[var(--ink)]">
                            { "Evolución Térmica 280–370 K" }
                        </span>
                        <span class="text-[10px] font-semibold text-[var(--coral)] tabular-nums">
                            { format!("SP: {:.1} K", props.pid_sp) }
                        </span>
                    </div>

                    <div class="relative w-full py-0.5">
                        <div class="jf-cellbar">
                            {
                                for (0..36).map(|i| {
                                    let cell_t = 280.0 + (i as f64 / 35.0) * 90.0;
                                    let bg = if i < active_cells {
                                        if cell_t < 320.0 {
                                            "var(--aqua)"
                                        } else if cell_t <= 345.0 {
                                            "var(--teal)"
                                        } else {
                                            "var(--coral)"
                                        }
                                    } else {
                                        "var(--line)"
                                    };
                                    html! {
                                        <i key={i} style={format!("background: {bg};")} />
                                    }
                                })
                            }
                        </div>
                        <div
                            class="absolute top-0 bottom-0 w-[2px] bg-[#e8f4f3] ring-1 ring-black/70 z-10 pointer-events-none"
                            style={format!("left: {:.1}%;", sp_needle_pct)}
                            title={format!("SP: {:.1} K", props.pid_sp)}
                        />
                    </div>

                    <div class="jf-tiny !text-[8.5px] flex justify-between">
                        <span>{ "FRÍO 280K" }</span>
                        <span>{ "NOMINAL" }</span>
                        <span class="text-[var(--coral)]">{ "EMBALAMIENTO 370K" }</span>
                    </div>
                </div>
            </section>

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
                read_only={is_read_only}
                on_toggle_mode={props.on_toggle_pid_mode.clone()}
                on_setpoint_change={props.on_setpoint_change.clone()}
                on_manual_valve_change={props.on_manual_valve_change.clone()}
                on_params_change={props.on_params_change.clone()}
                on_feed_change={props.on_feed_change.clone()}
            />

            {
                if props.reactor_kind == ReactorType::Batch {
                    html! {
                        <BatchPanel
                            current_phase={props.batch_phase}
                            read_only={is_read_only}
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
                    "jf-btn", "w-full", "mt-auto", "!p-2.5", "flex", "items-center", "justify-between", "!normal-case", "!tracking-normal",
                    if is_cutaway { Some("on") } else { None }
                )}
            >
                <div class="flex items-center gap-2.5 text-left">
                    <svg class="w-4 h-4 flex-shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
                        <circle cx="12" cy="12" r="3" />
                    </svg>
                    <div>
                        <div class="font-bold text-[11px] leading-tight">
                            { if is_cutaway { "Visión Interna: ACTIVA" } else { "Visión Interna" } }
                        </div>
                        <div class={if is_cutaway { "text-[9.5px] text-white/85" } else { "text-[9.5px] text-[var(--mid)]" }}>
                            { if is_cutaway { "Ocultar corte interior" } else { "Corte longitudinal del reactor" } }
                        </div>
                    </div>
                </div>
                <span class="font-bold">{ "→" }</span>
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
