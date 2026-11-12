//! Sidebar izquierdo de navegación, escenarios SCADA y perturbaciones dinámicas.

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
    let _on_go_to_lobby = props.on_go_to_lobby.clone();
    let on_open_van_heerden = props.on_open_van_heerden.clone();
    let on_apply_scenario = props.on_apply_scenario.clone();
    let on_apply_disturbance = props.on_apply_disturbance.clone();

    let reactor_name_str = match props.current_reactor {
        ReactorType::Cstr => "CSTR (Tanque)",
        ReactorType::Batch => "BATCH (Lotes)",
        ReactorType::Pfr => "PFR (Tubular)",
    };

    let volume_str = match props.current_reactor {
        ReactorType::Cstr => "100.0 L",
        ReactorType::Batch => "100.0 L (V_max)",
        ReactorType::Pfr => "19 Tubos · 20 Cel.",
    };

    html! {
        <aside class="w-[260px] h-full flex flex-col p-4 bg-[var(--panel)]/95 backdrop-blur-xl text-xs text-white select-none overflow-y-auto">
            <div class="flex items-center gap-2.5 mb-4 px-1 pb-3 border-b border-[var(--line)]">
                <FiubaMedallion size={32} />
                <div>
                    <div class="text-[13px] font-bold text-white leading-tight tracking-tight">
                        { "FIUBA · Reactores" }
                    </div>
                    <div class="text-[10px] text-white font-semibold tracking-wider uppercase mt-0.5">
                        { "Universidad de Buenos Aires" }
                    </div>
                </div>
            </div>

            <div class="mb-4">
                <div class="flex items-center justify-between text-[10.5px] tracking-[0.12em] uppercase font-bold text-white px-1 mb-2">
                    <span>{ "DATOS DE UNIDAD" }</span>
                    <svg class="w-3.5 h-3.5 text-white" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                        <polyline points="6 9 12 15 18 9" />
                    </svg>
                </div>
                <div class="bg-[var(--chip)]/75 p-2.5 rounded-xl border border-[var(--line)] flex flex-col gap-2">
                    <div class="scada-kv-row text-[11.5px]">
                        <span class="text-white font-semibold">{ "Reactor" }</span>
                        <span class="scada-kv-pill text-[11px] text-white font-bold">
                            { reactor_name_str }
                        </span>
                    </div>
                    <div class="scada-kv-row text-[11.5px]">
                        <span class="text-white font-semibold">{ "Volumen" }</span>
                        <span class="scada-kv-pill text-[11px] text-white font-bold">
                            { volume_str }
                        </span>
                    </div>
                    <div class="scada-kv-row text-[11.5px]">
                        <span class="text-white font-semibold">{ "Solver ODE" }</span>
                        <span class="scada-kv-pill text-[11px] text-emerald-400 font-bold">
                            { "Dopri5 + BDF1" }
                        </span>
                    </div>
                    <div class="scada-kv-row text-[11.5px]">
                        <span class="text-white font-semibold">{ "Régimen" }</span>
                        <span class="scada-kv-pill text-[11px] text-sky-300 font-bold">
                            { "RK45 Adapt." }
                        </span>
                    </div>
                </div>
            </div>

            <div class="mb-4">
                <div class="flex items-center justify-between text-[10.5px] tracking-[0.12em] uppercase font-bold text-white px-1 mb-2">
                    <span>{ "ESCENARIOS TÍPICOS" }</span>
                    <svg class="w-3.5 h-3.5 text-white" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                        <polyline points="6 9 12 15 18 9" />
                    </svg>
                </div>
                <div class="flex flex-col gap-1.5">
                    <button
                        onclick={{
                            let cb = on_apply_scenario.clone();
                            Callback::from(move |_| cb.emit(ScenarioKind::Startup))
                        }}
                        class="text-left px-3 py-2 rounded-xl bg-[var(--chip)]/80 hover:bg-[var(--chip-hover)] border border-[var(--line)] hover:border-white/40 transition-all flex items-center justify-between text-[11.5px] cursor-pointer"
                        title="Arranque en frío a 300 K hasta régimen permanente"
                    >
                        <span class="text-white font-semibold">
                            { "Arranque en Frío" }
                        </span>
                        <div class="flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-emerald-500/25 text-white border border-emerald-400/50 font-bold text-[10.5px]">
                            <span class="w-1.5 h-1.5 rounded-full bg-emerald-400" />
                            <span>{ "300 K" }</span>
                        </div>
                    </button>

                    <button
                        onclick={{
                            let cb = on_apply_scenario.clone();
                            Callback::from(move |_| cb.emit(ScenarioKind::Servo))
                        }}
                        class="text-left px-3 py-2 rounded-xl bg-[var(--chip)]/80 hover:bg-[var(--chip-hover)] border border-[var(--line)] hover:border-white/40 transition-all flex items-center justify-between text-[11.5px] cursor-pointer"
                        title="Evaluación de seguimiento de consigna (setpoint)"
                    >
                        <span class="text-white font-semibold">
                            { "Control Servo (SP)" }
                        </span>
                        <div class="flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-amber-500/25 text-white border border-amber-400/50 font-bold text-[10.5px]">
                            <span class="w-1.5 h-1.5 rounded-full bg-amber-400" />
                            <span>{ "+10 K" }</span>
                        </div>
                    </button>

                    <button
                        onclick={{
                            let cb = on_apply_scenario;
                            Callback::from(move |_| cb.emit(ScenarioKind::Regulatory))
                        }}
                        class="text-left px-3 py-2 rounded-xl bg-[var(--chip)]/80 hover:bg-[var(--chip-hover)] border border-[var(--line)] hover:border-white/40 transition-all flex items-center justify-between text-[11.5px] cursor-pointer"
                        title="Rechazo de perturbación en caudal y temperatura de alimentación"
                    >
                        <span class="text-white font-semibold">
                            { "Regulatorio (Feed)" }
                        </span>
                        <div class="flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-rose-500/25 text-white border border-rose-400/50 font-bold text-[10.5px]">
                            <span class="w-1.5 h-1.5 rounded-full bg-rose-400" />
                            <span>{ "ΔT₀" }</span>
                        </div>
                    </button>
                </div>
            </div>

            <div class="mb-4">
                <div class="flex items-center justify-between text-[10.5px] tracking-[0.12em] uppercase font-bold text-white px-1 mb-2">
                    <span>{ "INYECTAR PERTURBACIÓN" }</span>
                    <svg class="w-3.5 h-3.5 text-white" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                        <polyline points="6 9 12 15 18 9" />
                    </svg>
                </div>
                <div class="grid grid-cols-2 gap-2 text-[11.5px]">
                    <button
                        onclick={{
                            let cb = on_apply_disturbance.clone();
                            Callback::from(move |_| cb.emit(PerturbationKind::FeedTempStep { delta_t0_k: 10.0 }))
                        }}
                        class="py-2 px-1.5 rounded-xl border border-[var(--line)] bg-[var(--chip)] hover:bg-[var(--chip-hover)] hover:border-white/40 text-center transition-all text-white font-bold cursor-pointer shadow-sm"
                        title="Inyectar +10 K a temperatura de entrada T0"
                    >
                        { "+10 K (T₀)" }
                    </button>

                    <button
                        onclick={{
                            let cb = on_apply_disturbance.clone();
                            Callback::from(move |_| cb.emit(PerturbationKind::FeedFlowStep { delta_f: 0.3 }))
                        }}
                        class="py-2 px-1.5 rounded-xl border border-[var(--line)] bg-[var(--chip)] hover:bg-[var(--chip-hover)] hover:border-white/40 text-center transition-all text-white font-bold cursor-pointer shadow-sm"
                        title="Aumentar caudal de alimentación F un 30%"
                    >
                        { "+30% (F)" }
                    </button>

                    <button
                        onclick={{
                            let cb = on_apply_disturbance.clone();
                            Callback::from(move |_| cb.emit(PerturbationKind::FeedConcStep { delta_ca0: 300.0, delta_cb0: 0.0 }))
                        }}
                        class="py-2 px-1.5 rounded-xl border border-[var(--line)] bg-[var(--chip)] hover:bg-[var(--chip-hover)] hover:border-white/40 text-center transition-all text-white font-bold cursor-pointer shadow-sm"
                        title="Pico de concentración +0.3 M (300 mol/m³)"
                    >
                        { "+0.3 M (C_A)" }
                    </button>

                    <button
                        onclick={{
                            let cb = on_apply_disturbance;
                            Callback::from(move |_| cb.emit(PerturbationKind::JacketTempStep { delta_tj0_k: 8.0 }))
                        }}
                        class="py-2 px-1.5 rounded-xl border border-[var(--line)] bg-[var(--chip)] hover:bg-[var(--chip-hover)] hover:border-white/40 text-center transition-all text-white font-bold cursor-pointer shadow-sm"
                        title="Falla temporal en camisa de refrigeración (+8 K Tj)"
                    >
                        { "+8 K (T_j)" }
                    </button>
                </div>
            </div>

            {
                if props.current_reactor == ReactorType::Cstr {
                    html! {
                        <div class="mb-4">
                            <button
                                onclick={Callback::from(move |_| on_open_van_heerden.emit(()))}
                                class="w-full flex items-center justify-between px-3 py-2.5 rounded-xl bg-emerald-500/15 border border-emerald-400/40 hover:border-emerald-400 transition-all text-white font-bold text-[11.5px] cursor-pointer"
                            >
                                <div class="flex items-center gap-2">
                                    <svg class="w-4 h-4 text-emerald-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                                        <path d="M3 3v18h18" />
                                        <path d="M19 9c-5 0-6 8-12 8" />
                                    </svg>
                                    <span>{ "Curvas van Heerden" }</span>
                                </div>
                                <svg class="w-3.5 h-3.5 text-emerald-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                                    <polyline points="9 18 15 12 9 6" />
                                </svg>
                            </button>
                        </div>
                    }
                } else {
                    html! {}
                }
            }

            <div class="mt-auto p-3 rounded-2xl bg-[var(--chip)]/85 text-white border border-[var(--line)] text-[11px]">
                <div class="font-bold text-[10.5px] uppercase tracking-wider text-sky-400 mb-1.5 flex items-center justify-between">
                    <span>{ "MODELO MATEMÁTICO" }</span>
                    <span class="text-[10px] text-white font-bold">{ "SI" }</span>
                </div>
                <div class="text-[10.5px] font-semibold leading-relaxed text-white bg-[var(--bg)]/85 px-2.5 py-2 rounded-lg border border-[var(--line)] mb-2">
                    <div>{ "dC_A/dt = (F/V)(C_A0 - C_A) - k·C_A" }</div>
                    <div class="mt-0.5 text-amber-300">{ "dT/dt = q_feed + q_rxn - q_jacket" }</div>
                </div>
                <p class="scada-text-justify text-[10px] text-white leading-relaxed m-0">
                    { "El balance de materia y energía se integra mediante el algoritmo Dormand-Prince Dopri5(4) de paso adaptativo acoplado a lazo PID térmico." }
                </p>
            </div>
        </aside>
    }
}
