use common::protocol::dto::{PerturbationKind, ReactorType, ScenarioKind};
use yew::prelude::*;

use crate::components::fiuba_medallion::FiubaMedallion;

#[derive(Properties, PartialEq)]
pub struct ScenariosPanelProps {
    pub current_reactor: ReactorType,
    #[prop_or_default]
    pub on_select_reactor: Callback<ReactorType>,
    #[prop_or_default]
    pub on_apply_scenario: Callback<ScenarioKind>,
    #[prop_or_default]
    pub on_apply_disturbance: Callback<PerturbationKind>,
    pub on_open_van_heerden: Callback<()>,
    pub on_go_to_lobby: Callback<()>,
    #[prop_or_default]
    pub is_lobby: bool,
    #[prop_or(false)]
    pub read_only: bool,
    #[prop_or_default]
    pub on_close_drawer: Option<Callback<()>>,
}

#[function_component(ScenariosPanel)]
pub fn scenarios_panel(props: &ScenariosPanelProps) -> Html {
    let _on_go_to_lobby = props.on_go_to_lobby.clone();
    let on_open_van_heerden = props.on_open_van_heerden.clone();
    let on_apply_scenario = props.on_apply_scenario.clone();
    let on_apply_disturbance = props.on_apply_disturbance.clone();
    let is_read_only = props.read_only;

    let reactor_name_str = match props.current_reactor {
        ReactorType::Cstr => "CSTR (Tanque)",
        ReactorType::Batch => "BATCH (Lotes)",
        ReactorType::Pfr => "PFR (Tubular)",
    };

    let volume_str = match props.current_reactor {
        ReactorType::Cstr => "1000.0 L (1.0 m³)",
        ReactorType::Batch => "1000.0 L (V_max)",
        ReactorType::Pfr => "19 Tubos · 20 Cel.",
    };

    html! {
        <aside class="w-full h-full flex flex-col gap-2.5 p-2.5 sm:p-3 bg-[#080d14]/70 backdrop-blur-md text-xs text-[var(--ink)] select-none overflow-y-auto">
            {
                if let Some(on_close) = &props.on_close_drawer {
                    let on_close = on_close.clone();
                    html! {
                        <div class="lg:hidden flex items-center justify-between pb-1.5 border-b border-[var(--line)]">
                            <span class="jf-tiny font-semibold text-[var(--coral)]">{ "MENÚ & ESCENARIOS" }</span>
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
            <div class="jf-card p-2.5 flex items-center gap-2.5">
                <FiubaMedallion size={32} />
                <div class="min-w-0">
                    <div class="font-display text-[12.5px] font-bold text-[var(--ink)] leading-tight tracking-tight truncate">
                        { "FIUBA · Reactores" }
                    </div>
                    <div class="jf-tiny !text-[9px] mt-0.5 truncate">
                        { "Universidad de Buenos Aires" }
                    </div>
                </div>
            </div>

            <section class="jf-card p-3 flex flex-col gap-2">
                <div class="jf-ct">
                    <span>{ "ESPECIFICACIONES" }</span>
                    <small>{ "01" }</small>
                </div>
                <div class="flex flex-col text-[11px]">
                    <div class="flex items-center justify-between py-1.5 border-b border-[var(--line)]">
                        <span class="text-[var(--mid)] font-medium">{ "Unidad" }</span>
                        <span class="font-semibold text-[var(--ink)]">{ reactor_name_str }</span>
                    </div>
                    <div class="flex items-center justify-between py-1.5 border-b border-[var(--line)]">
                        <span class="text-[var(--mid)] font-medium">{ "Volumen" }</span>
                        <span class="font-semibold text-[var(--ink)]">{ volume_str }</span>
                    </div>
                    <div class="flex items-center justify-between py-1.5 border-b border-[var(--line)]">
                        <span class="text-[var(--mid)] font-medium">{ "Solver ODE" }</span>
                        <span class="font-semibold text-[var(--teal)]">{ "Dopri5 + BDF1" }</span>
                    </div>
                    <div class="flex items-center justify-between pt-1.5">
                        <span class="text-[var(--mid)] font-medium">{ "Régimen" }</span>
                        <span class="font-semibold text-[var(--ink)]">{ "RK45 Adapt." }</span>
                    </div>
                </div>
            </section>

            <section class="jf-card p-3 flex flex-col gap-2">
                <div class="jf-ct">
                    <span>{ "ESCENARIOS" }</span>
                    <small>{ "02" }</small>
                </div>
                <div class="flex flex-col gap-1.5">
                    <button
                        disabled={is_read_only}
                        onclick={{
                            let cb = on_apply_scenario.clone();
                            Callback::from(move |_| {
                                if !is_read_only {
                                    cb.emit(ScenarioKind::Startup);
                                }
                            })
                        }}
                        class="jf-btn w-full flex items-center justify-between !text-[10.5px] !normal-case !tracking-normal text-left"
                        title={if is_read_only { "Solo lectura (Visualizador)" } else { "Arranque en frío a 300 K hasta régimen permanente" }}
                    >
                        <span class="font-semibold text-[var(--ink)]">{ "Arranque en Frío" }</span>
                        <span class="jf-tag">{ "300 K" }</span>
                    </button>

                    <button
                        disabled={is_read_only}
                        onclick={{
                            let cb = on_apply_scenario.clone();
                            Callback::from(move |_| {
                                if !is_read_only {
                                    cb.emit(ScenarioKind::Servo);
                                }
                            })
                        }}
                        class="jf-btn w-full flex items-center justify-between !text-[10.5px] !normal-case !tracking-normal text-left"
                        title={if is_read_only { "Solo lectura (Visualizador)" } else { "Evaluación de seguimiento de consigna (setpoint)" }}
                    >
                        <span class="font-semibold text-[var(--ink)]">{ "Control Servo (SP)" }</span>
                        <span class="jf-tag">{ "340 K" }</span>
                    </button>

                    <button
                        disabled={is_read_only}
                        onclick={{
                            let cb = on_apply_scenario;
                            Callback::from(move |_| {
                                if !is_read_only {
                                    cb.emit(ScenarioKind::Regulatory);
                                }
                            })
                        }}
                        class="jf-btn w-full flex items-center justify-between !text-[10.5px] !normal-case !tracking-normal text-left"
                        title={if is_read_only { "Solo lectura (Visualizador)" } else { "Rechazo de perturbación en caudal y temperatura de alimentación" }}
                    >
                        <span class="font-semibold text-[var(--ink)]">{ "Regulatorio (Carga)" }</span>
                        <span class="jf-tag hot">{ "350 K" }</span>
                    </button>
                </div>

                {
                    if props.current_reactor == ReactorType::Cstr {
                        html! {
                            <button
                                onclick={Callback::from(move |_| on_open_van_heerden.emit(()))}
                                class="jf-btn w-full flex items-center justify-between !border-[var(--teal)] hover:!border-[var(--coral)] !bg-[#101c28]/90 !py-2 mt-1"
                            >
                                <div class="flex items-center gap-2">
                                    <svg class="w-4 h-4 text-[var(--coral)]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                                        <path d="M3 3v18h18" />
                                        <path d="M19 9c-5 0-6 8-12 8" />
                                    </svg>
                                    <span class="font-semibold text-[var(--ink)]">{ "Curvas van Heerden" }</span>
                                </div>
                                <span class="text-[var(--coral)] font-bold">{ "→" }</span>
                            </button>
                        }
                    } else {
                        html! {}
                    }
                }
            </section>

            <section class="jf-card p-3 flex flex-col gap-2">
                <div class="jf-ct">
                    <span>{ "PERTURBACIONES" }</span>
                    <small>{ "03" }</small>
                </div>
                <div class="grid grid-cols-2 gap-1.5 text-[10.5px]">
                    <button
                        disabled={is_read_only}
                        onclick={{
                            let cb = on_apply_disturbance.clone();
                            Callback::from(move |_| {
                                if !is_read_only {
                                    cb.emit(PerturbationKind::FeedTempStep { delta_t0_k: 10.0 });
                                }
                            })
                        }}
                        class="jf-btn !px-1.5 !py-2 text-center !text-[10px]"
                        title={if is_read_only { "Solo lectura (Visualizador)" } else { "Inyectar +10 K a temperatura de entrada T0" }}
                    >
                        { "+10 K (T₀)" }
                    </button>

                    <button
                        disabled={is_read_only}
                        onclick={{
                            let cb = on_apply_disturbance.clone();
                            Callback::from(move |_| {
                                if !is_read_only {
                                    cb.emit(PerturbationKind::FeedFlowStep { delta_f: 0.003 });
                                }
                            })
                        }}
                        class="jf-btn !px-1.5 !py-2 text-center !text-[10px]"
                        title={if is_read_only { "Solo lectura (Visualizador)" } else { "Aumentar caudal de alimentación un 30%" }}
                    >
                        { "+30% Caudal" }
                    </button>

                    <button
                        disabled={is_read_only}
                        onclick={{
                            let cb = on_apply_disturbance.clone();
                            Callback::from(move |_| {
                                if !is_read_only {
                                    cb.emit(PerturbationKind::FeedConcStep { delta_ca0: 300.0, delta_cb0: 0.0 });
                                }
                            })
                        }}
                        class="jf-btn !px-1.5 !py-2 text-center !text-[10px]"
                        title={if is_read_only { "Solo lectura (Visualizador)" } else { "Pico de concentración +0.3 M (300 mol/m³)" }}
                    >
                        { "+0.3 M Conc. A" }
                    </button>

                    <button
                        disabled={is_read_only}
                        onclick={{
                            let cb = on_apply_disturbance;
                            Callback::from(move |_| {
                                if !is_read_only {
                                    cb.emit(PerturbationKind::JacketTempStep { delta_tj0_k: 8.0 });
                                }
                            })
                        }}
                        class="jf-btn !px-1.5 !py-2 text-center !text-[10px]"
                        title={if is_read_only { "Solo lectura (Visualizador)" } else { "Falla temporal en camisa de refrigeración (+8 K)" }}
                    >
                        { "+8 K Camisa" }
                    </button>
                </div>
            </section>
        </aside>
    }
}
