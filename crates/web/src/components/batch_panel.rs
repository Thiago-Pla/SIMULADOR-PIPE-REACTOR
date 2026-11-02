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

    html! {
        <div class="border-t border-[var(--line)] pt-3 mb-3.5">
            <div class="text-[10px] tracking-wider uppercase font-semibold text-[var(--muted)] mb-1.5">
                { "Fases del Lote" }
            </div>
            <div class="grid grid-cols-3 gap-1.5">
                <button
                    onclick={on_charge}
                    class={classes!(
                        "py-1.5", "px-2", "rounded-lg", "text-[10.5px]", "font-semibold", "border", "transition-all",
                        if is_charging {
                            "bg-sky-600 text-white border-sky-500 shadow-sm"
                        } else {
                            "bg-[var(--chip)] text-[var(--ink)] border-[var(--line)] hover:border-sky-500/50"
                        }
                    )}
                >
                    { "1. Cargar" }
                </button>
                <button
                    onclick={on_react}
                    class={classes!(
                        "py-1.5", "px-2", "rounded-lg", "text-[10.5px]", "font-semibold", "border", "transition-all",
                        if is_reacting {
                            "bg-pink-600 text-white border-pink-500 shadow-sm"
                        } else {
                            "bg-[var(--chip)] text-[var(--ink)] border-[var(--line)] hover:border-pink-500/50"
                        }
                    )}
                >
                    { "2. Reaccionar" }
                </button>
                <button
                    onclick={on_drain}
                    class={classes!(
                        "py-1.5", "px-2", "rounded-lg", "text-[10.5px]", "font-semibold", "border", "transition-all",
                        if is_draining {
                            "bg-indigo-600 text-white border-indigo-500 shadow-sm"
                        } else {
                            "bg-[var(--chip)] text-[var(--ink)] border-[var(--line)] hover:border-indigo-500/50"
                        }
                    )}
                >
                    { "3. Vaciar" }
                </button>
            </div>
        </div>
    }
}
