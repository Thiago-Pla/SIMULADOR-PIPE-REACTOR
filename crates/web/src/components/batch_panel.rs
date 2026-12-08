use common::protocol::dto::{BatchOpDto, BatchPhaseDto};
use yew::prelude::*;

#[derive(Properties, PartialEq, Clone)]
pub struct BatchPanelProps {
    #[prop_or_default]
    pub current_phase: Option<BatchPhaseDto>,
    #[prop_or(false)]
    pub read_only: bool,
    #[prop_or_default]
    pub on_batch_op: Callback<BatchOpDto>,
}

#[function_component(BatchPanel)]
pub fn batch_panel(props: &BatchPanelProps) -> Html {
    let is_charging = props.current_phase == Some(BatchPhaseDto::Charging);
    let is_reacting = props.current_phase == Some(BatchPhaseDto::Reacting);
    let is_draining = props.current_phase == Some(BatchPhaseDto::Draining);
    let is_idle = props.current_phase.is_none() || props.current_phase == Some(BatchPhaseDto::Idle);
    let is_read_only = props.read_only;

    let on_charge = {
        let cb = props.on_batch_op.clone();
        Callback::from(move |_: MouseEvent| {
            if !is_read_only {
                cb.emit(BatchOpDto::Charge);
            }
        })
    };

    let on_react = {
        let cb = props.on_batch_op.clone();
        Callback::from(move |_: MouseEvent| {
            if !is_read_only {
                cb.emit(BatchOpDto::StartReaction);
            }
        })
    };

    let on_drain = {
        let cb = props.on_batch_op.clone();
        Callback::from(move |_: MouseEvent| {
            if !is_read_only {
                cb.emit(BatchOpDto::Drain);
            }
        })
    };

    let hint_text = if is_idle {
        "El reactor discontinuo se encuentra en reposo y vacío. Haga clic en '1. Cargar' para ingresar los reactivos y preparar el volumen de operación."
    } else if is_charging {
        "El tanque está siendo llenado con reactivo A y catalizador. Al finalizar la carga, presione '2. Reaccionar' para activar la agitación y la cinética térmica."
    } else if is_reacting {
        "Reacción exotérmica en curso. El controlador PID regula la apertura de la camisa de refrigeración para sostener la temperatura de consigna."
    } else if is_draining {
        "Descarga por gravedad del producto B obtenido en el lote. Al vaciarse, la unidad retornará a estado inactivo."
    } else {
        ""
    };

    let phases = [
        ("01 REPOSO", is_idle),
        ("02 CARGANDO", is_charging),
        ("03 REACCIONANDO", is_reacting),
        ("04 DESCARGANDO", is_draining),
    ];

    html! {
        <section class="jf-card p-3 flex flex-col gap-2.5">
            <div class="jf-ct">
                <span>{ "SECUENCIADOR POR LOTES" }</span>
            </div>

            <div class="flex flex-col">
                {
                    for phases.iter().map(|&(label, active)| html! {
                        <div class={classes!("jf-sub", "gap-1.5", if active { Some("active") } else { None })}>
                            <span class="truncate min-w-0">{ label }</span>
                            <span class={if active { "jf-tag hot flex-shrink-0" } else { "jf-tag idle flex-shrink-0" }}>
                                { if active { "ACTIVO" } else { "EN ESPERA" } }
                            </span>
                        </div>
                    })
                }
            </div>

            <div class="flex flex-col gap-1.5">
                <button
                    disabled={is_read_only}
                    onclick={on_charge}
                    class={classes!(
                        "jf-btn", "w-full", "!px-2.5", "!py-1.5", "!text-[10.5px]", "!normal-case", "!tracking-normal", "text-center",
                        if is_charging { Some("on") } else if is_idle { Some("teal-on") } else { None }
                    )}
                >
                    { "1. Cargar" }
                </button>
                <button
                    disabled={is_read_only}
                    onclick={on_react}
                    class={classes!(
                        "jf-btn", "w-full", "!px-2.5", "!py-1.5", "!text-[10.5px]", "!normal-case", "!tracking-normal", "text-center",
                        if is_reacting { Some("on") } else if is_charging { Some("teal-on") } else { None }
                    )}
                >
                    { "2. Reaccionar" }
                </button>
                <button
                    disabled={is_read_only}
                    onclick={on_drain}
                    class={classes!(
                        "jf-btn", "w-full", "!px-2.5", "!py-1.5", "!text-[10.5px]", "!normal-case", "!tracking-normal", "text-center",
                        if is_draining { Some("on") } else { None }
                    )}
                >
                    { "3. Vaciar" }
                </button>
            </div>

            <p class="scada-text-justify text-[10px] leading-relaxed m-0">
                { hint_text }
            </p>
        </section>
    }
}
