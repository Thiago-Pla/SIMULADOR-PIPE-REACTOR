//! Sidebar izquierdo de navegación, escenarios SCADA y perturbaciones dinámicas.
//! Dueño: D (P0)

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
}

#[function_component(ScenariosPanel)]
pub fn scenarios_panel(props: &ScenariosPanelProps) -> Html {
    let on_go_to_lobby = props.on_go_to_lobby.clone();
    let on_open_van_heerden = props.on_open_van_heerden.clone();
    let on_apply_scenario = props.on_apply_scenario.clone();
    let on_apply_disturbance = props.on_apply_disturbance.clone();

    html! {
        <aside class="w-[210px] h-full flex flex-col p-3.5 border-r border-[var(--line)] bg-[var(--panel)] text-xs select-none">
            // Cabecera institucional con medallón FIUBA (32 px)
            <div class="flex items-center gap-2.5 mb-4 px-1">
                <FiubaMedallion size={32} />
                <div>
                    <div class="text-sm font-bold text-white leading-none tracking-tight">
                        { "FIUBA · Reactores" }
                    </div>
                    <div class="text-[9px] text-sky-400 font-semibold tracking-wider uppercase mt-0.5">
                        { "Universidad de Buenos Aires" }
                    </div>
                </div>
            </div>

            // Navegación
            <nav class="flex flex-col gap-1 mb-4">
                <button
                    onclick={Callback::from(move |_| on_go_to_lobby.emit(()))}
                    class={classes!(
                        "flex", "items-center", "gap-2.5", "px-2.5", "py-1.5", "rounded-lg",
                        "text-left", "transition-all", "cursor-pointer",
                        if props.is_lobby {
                            "bg-sky-500/20 text-sky-300 font-semibold border border-sky-500/30"
                        } else {
                            "text-[var(--ink)] hover:bg-[var(--chip)]"
                        }
                    )}
                >
                    <svg class="w-4 h-4 text-sky-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                        <rect x="3" y="3" width="7" height="7" rx="1.5" />
                        <rect x="14" y="3" width="7" height="7" rx="1.5" />
                        <rect x="14" y="14" width="7" height="7" rx="1.5" />
                        <rect x="3" y="14" width="7" height="7" rx="1.5" />
                    </svg>
                    <span class="font-medium text-[11.5px]">{ "Galería 3D (Lobby)" }</span>
                </button>

                {
                    if props.current_reactor == ReactorType::Cstr {
                        html! {
                            <button
                                onclick={Callback::from(move |_| on_open_van_heerden.emit(()))}
                                class="flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg text-left text-[var(--ink)] hover:bg-[var(--chip)] transition-all cursor-pointer"
                            >
                                <svg class="w-4 h-4 text-emerald-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                    <path d="M3 3v18h18" />
                                    <path d="M19 9c-5 0-6 8-12 8" />
                                </svg>
                                <span class="font-medium text-[11.5px]">{ "Curvas van Heerden" }</span>
                            </button>
                        }
                    } else {
                        html! {}
                    }
                }
            </nav>

            // Sección de Escenarios Típicos
            <div class="mb-4">
                <div class="text-[9.5px] tracking-[0.16em] uppercase font-bold text-[var(--muted)] px-1 mb-1.5">
                    { "Escenarios Típicos" }
                </div>
                <div class="flex flex-col gap-1">
                    <button
                        onclick={{
                            let cb = on_apply_scenario.clone();
                            Callback::from(move |_| cb.emit(ScenarioKind::Startup))
                        }}
                        class="text-left px-2.5 py-1.5 rounded-lg bg-[var(--chip)]/60 hover:bg-[var(--chip)] border border-[var(--line)] transition-colors flex items-center justify-between text-[11px] cursor-pointer"
                        title="Arranque en frío a 300 K hasta régimen permanente"
                    >
                        <span class="text-[var(--ink)] font-medium">{ "Arranque en Frío" }</span>
                        <span class="text-[9.5px] text-[var(--muted)]">{ "300 K" }</span>
                    </button>
                    <button
                        onclick={{
                            let cb = on_apply_scenario.clone();
                            Callback::from(move |_| cb.emit(ScenarioKind::Servo))
                        }}
                        class="text-left px-2.5 py-1.5 rounded-lg bg-[var(--chip)]/60 hover:bg-[var(--chip)] border border-[var(--line)] transition-colors flex items-center justify-between text-[11px] cursor-pointer"
                        title="Evaluación de seguimiento de consigna (setpoint)"
                    >
                        <span class="text-[var(--ink)] font-medium">{ "Control Servo (SP)" }</span>
                        <span class="text-[9.5px] text-amber-400 font-semibold">{ "+10 K" }</span>
                    </button>
                    <button
                        onclick={{
                            let cb = on_apply_scenario;
                            Callback::from(move |_| cb.emit(ScenarioKind::Regulatory))
                        }}
                        class="text-left px-2.5 py-1.5 rounded-lg bg-[var(--chip)]/60 hover:bg-[var(--chip)] border border-[var(--line)] transition-colors flex items-center justify-between text-[11px] cursor-pointer"
                        title="Rechazo de perturbación en caudal y temperatura de alimentación"
                    >
                        <span class="text-[var(--ink)] font-medium">{ "Regulatorio (Feed)" }</span>
                        <span class="text-[9.5px] text-rose-400 font-semibold">{ "ΔT₀" }</span>
                    </button>
                </div>
            </div>

            // Sección de Inyección de Perturbaciones Dinámicas (Grilla 2x2)
            <div class="mb-4">
                <div class="text-[9.5px] tracking-[0.16em] uppercase font-bold text-[var(--muted)] px-1 mb-1.5">
                    { "Inyectar Perturbación" }
                </div>
                <div class="grid grid-cols-2 gap-1.5 text-[10.5px]">
                    <button
                        onclick={{
                            let cb = on_apply_disturbance.clone();
                            Callback::from(move |_| cb.emit(PerturbationKind::FeedTempStep { delta_t0_k: 10.0 }))
                        }}
                        class="py-1.5 px-1 rounded-lg border border-[var(--line)] bg-[var(--chip)] hover:border-sky-500/50 text-center transition-all text-[var(--ink)] font-medium cursor-pointer"
                        title="Inyectar +10 K a temperatura de entrada T0"
                    >
                        { "+10 K (T₀)" }
                    </button>
                    <button
                        onclick={{
                            let cb = on_apply_disturbance.clone();
                            Callback::from(move |_| cb.emit(PerturbationKind::FeedFlowStep { delta_f: 0.3 }))
                        }}
                        class="py-1.5 px-1 rounded-lg border border-[var(--line)] bg-[var(--chip)] hover:border-sky-500/50 text-center transition-all text-[var(--ink)] font-medium cursor-pointer"
                        title="Aumentar caudal de alimentación F un 30%"
                    >
                        { "+30% (F)" }
                    </button>
                    <button
                        onclick={{
                            let cb = on_apply_disturbance.clone();
                            Callback::from(move |_| cb.emit(PerturbationKind::FeedConcStep { delta_ca0: 300.0, delta_cb0: 0.0 }))
                        }}
                        class="py-1.5 px-1 rounded-lg border border-[var(--line)] bg-[var(--chip)] hover:border-sky-500/50 text-center transition-all text-[var(--ink)] font-medium cursor-pointer"
                        title="Pico de concentración +0.3 M (300 mol/m³)"
                    >
                        { "+0.3 M (C_A)" }
                    </button>
                    <button
                        onclick={{
                            let cb = on_apply_disturbance;
                            Callback::from(move |_| cb.emit(PerturbationKind::JacketTempStep { delta_tj0_k: 8.0 }))
                        }}
                        class="py-1.5 px-1 rounded-lg border border-[var(--line)] bg-[var(--chip)] hover:border-sky-500/50 text-center transition-all text-[var(--ink)] font-medium cursor-pointer"
                        title="Falla temporal en camisa de refrigeración (+8 K Tj)"
                    >
                        { "+8 K (T_j)" }
                    </button>
                </div>
            </div>

            // Tarjeta de Modelo Matemático (fijada al fondo con mt-auto)
            <div class="mt-auto p-2.5 rounded-xl bg-[var(--chip)] text-[var(--ink)] border border-[var(--line)] text-[10.5px]">
                <div class="font-bold text-[9.5px] uppercase tracking-wider text-sky-400 mb-1">
                    { "Modelo Matemático" }
                </div>
                <div class="font-mono text-[9.5px] leading-tight text-[var(--muted)]">
                    { "dC_A/dt = (F/V)(C_A0 - C_A) - k·C_A" }
                </div>
                <div class="font-mono text-[9.5px] leading-tight text-[var(--muted)] mt-1">
                    { "dT/dt = q_feed + q_rxn - q_jacket" }
                </div>
                <div class="text-[9px] text-[var(--muted)]/80 mt-1.5">
                    { "Integrador RK4 Adaptive x16 sub-steps." }
                </div>
            </div>
        </aside>
    }
}
