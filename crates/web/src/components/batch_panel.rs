use common::protocol::dto::{BatchOpDto, BatchPhaseDto};
use yew::prelude::*;

#[derive(Properties, PartialEq, Clone)]
pub struct BatchPanelProps {
    #[prop_or_default]
    pub current_phase: Option<BatchPhaseDto>,
    #[prop_or_default]
    pub on_batch_op: Callback<BatchOpDto>,
}

#[function_component(BatchPanel)]
pub fn batch_panel(props: &BatchPanelProps) -> Html {
    let is_charging = props.current_phase == Some(BatchPhaseDto::Charging);
    let is_reacting = props.current_phase == Some(BatchPhaseDto::Reacting);
    let is_draining = props.current_phase == Some(BatchPhaseDto::Draining);
    let is_idle = props.current_phase.is_none() || props.current_phase == Some(BatchPhaseDto::Idle);

    let on_charge = {
        let cb = props.on_batch_op.clone();
        Callback::from(move |_: MouseEvent| cb.emit(BatchOpDto::Charge))
    };

    let on_react = {
        let cb = props.on_batch_op.clone();
        Callback::from(move |_: MouseEvent| cb.emit(BatchOpDto::StartReaction))
    };

    let on_drain = {
        let cb = props.on_batch_op.clone();
        Callback::from(move |_: MouseEvent| cb.emit(BatchOpDto::Drain))
    };

    let hint_text = if is_idle {
        "Reactor en espera. Clic en '1. Cargar' para ingresar reactivos."
    } else if is_charging {
        "Lote cargado con reactivo A. Clic en '2. Reaccionar' para iniciar cinética y lazo PID."
    } else if is_reacting {
        "Reacción exotérmica en curso. El lazo PID controla la camisa de refrigeración."
    } else if is_draining {
        "Descargando producto B obtenido en el lote."
    } else {
        ""
    };

    html! {
        <div class="border-t border-[var(--line)] pt-3 mb-3.5">
            <div class="flex items-center justify-between mb-1.5">
                <span class="text-[10px] tracking-wider uppercase font-semibold text-[var(--muted)]">
                    { "Fases del Lote (Batch)" }
                </span>
                <span class="text-[9.5px] font-mono text-sky-400">
                    { match props.current_phase {
                        Some(BatchPhaseDto::Idle) | None => "Reposo (Idle)",
                        Some(BatchPhaseDto::Charging) => "Cargando",
                        Some(BatchPhaseDto::Reacting) => "Reaccionando",
                        Some(BatchPhaseDto::Draining) => "Vaciando",
                    } }
                </span>
            </div>

            <div class="grid grid-cols-3 gap-1.5 mb-2">
                <button
                    onclick={on_charge}
                    class={classes!(
                        "py-1.5", "px-2", "rounded-lg", "text-[10.5px]", "font-semibold", "border", "transition-all", "cursor-pointer",
                        if is_charging {
                            "bg-sky-600 text-white border-sky-500 shadow-sm"
                        } else if is_idle {
                            "bg-sky-500/20 text-sky-300 border-sky-500/50 hover:bg-sky-500/30"
                        } else {
                            "bg-[var(--chip)] text-[var(--muted)] border-[var(--line)] hover:border-sky-500/50"
                        }
                    )}
                >
                    { "1. Cargar" }
                </button>
                <button
                    onclick={on_react}
                    class={classes!(
                        "py-1.5", "px-2", "rounded-lg", "text-[10.5px]", "font-semibold", "border", "transition-all", "cursor-pointer",
                        if is_reacting {
                            "bg-pink-600 text-white border-pink-500 shadow-sm"
                        } else if is_charging {
                            "bg-pink-500/20 text-pink-300 border-pink-500/50 hover:bg-pink-500/30"
                        } else {
                            "bg-[var(--chip)] text-[var(--muted)] border-[var(--line)] hover:border-pink-500/50"
                        }
                    )}
                >
                    { "2. Reaccionar" }
                </button>
                <button
                    onclick={on_drain}
                    class={classes!(
                        "py-1.5", "px-2", "rounded-lg", "text-[10.5px]", "font-semibold", "border", "transition-all", "cursor-pointer",
                        if is_draining {
                            "bg-indigo-600 text-white border-indigo-500 shadow-sm"
                        } else {
                            "bg-[var(--chip)] text-[var(--muted)] border-[var(--line)] hover:border-indigo-500/50"
                        }
                    )}
                >
                    { "3. Vaciar" }
                </button>
            </div>

            <div class="text-[9px] text-[var(--muted)] italic leading-tight px-1">
                { hint_text }
            </div>
        </div>
    }
}
