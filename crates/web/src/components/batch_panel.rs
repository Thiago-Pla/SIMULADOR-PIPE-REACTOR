//! Panel de fases operativas de reactores por lotes (Batch).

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
        "El reactor discontinuo se encuentra en reposo y vacío. Haga clic en '1. Cargar' para ingresar los reactivos y preparar el volumen de operación."
    } else if is_charging {
        "El tanque está siendo llenado con reactivo A y catalizador. Al finalizar la carga, presione '2. Reaccionar' para activar la agitación y la cinética térmica."
    } else if is_reacting {
        "Reacción exotérmica en curso. El lazo PID modula la apertura de la camisa de refrigeración para sostener la temperatura de consigna."
    } else if is_draining {
        "Descarga por gravedad del producto B obtenido en el lote. Al vaciarse, la unidad retornará a estado inactivo."
    } else {
        ""
    };

    html! {
        <div class="border-t border-[var(--line)] pt-3 mb-3 flex flex-col gap-2">
            <div class="flex items-center justify-between">
                <span class="text-[10.5px] tracking-[0.14em] uppercase font-bold text-white">
                    { "FASES DEL LOTE (BATCH)" }
                </span>
                <span class="text-[10.5px] font-bold text-sky-300 px-2.5 py-0.5 rounded-full bg-sky-500/15 border border-sky-500/30">
                    { match props.current_phase {
                        Some(BatchPhaseDto::Idle) | None => "REPOSO",
                        Some(BatchPhaseDto::Charging) => "CARGANDO",
                        Some(BatchPhaseDto::Reacting) => "REACCIONANDO",
                        Some(BatchPhaseDto::Draining) => "DESCARGANDO",
                    } }
                </span>
            </div>

            <div class="grid grid-cols-3 gap-2">
                <button
                    onclick={on_charge}
                    class={classes!(
                        "py-2", "px-1.5", "rounded-xl", "text-[11px]", "font-bold", "border", "transition-all", "cursor-pointer", "shadow-sm",
                        if is_charging {
                            "bg-sky-500 text-white border-sky-400 ring-2 ring-sky-300/40"
                        } else if is_idle {
                            "bg-sky-500/20 text-white border-sky-500/40 hover:bg-sky-500/30"
                        } else {
                            "bg-[var(--chip)] text-white border-[var(--line)] hover:border-white/20"
                        }
                    )}
                >
                    { "1. Cargar" }
                </button>
                <button
                    onclick={on_react}
                    class={classes!(
                        "py-2", "px-1.5", "rounded-xl", "text-[11px]", "font-bold", "border", "transition-all", "cursor-pointer", "shadow-sm",
                        if is_reacting {
                            "bg-pink-500 text-white border-pink-400 ring-2 ring-pink-300/40"
                        } else if is_charging {
                            "bg-pink-500/20 text-white border-pink-500/40 hover:bg-pink-500/30"
                        } else {
                            "bg-[var(--chip)] text-white border-[var(--line)] hover:border-white/20"
                        }
                    )}
                >
                    { "2. Reaccionar" }
                </button>
                <button
                    onclick={on_drain}
                    class={classes!(
                        "py-2", "px-1.5", "rounded-xl", "text-[11px]", "font-bold", "border", "transition-all", "cursor-pointer", "shadow-sm",
                        if is_draining {
                            "bg-indigo-500 text-white border-indigo-400 ring-2 ring-indigo-300/40"
                        } else {
                            "bg-[var(--chip)] text-white border-[var(--line)] hover:border-white/20"
                        }
                    )}
                >
                    { "3. Vaciar" }
                </button>
            </div>

            <p class="scada-text-justify text-[10px] text-white leading-relaxed m-0 px-0.5">
                { hint_text }
            </p>
        </div>
    }
}
