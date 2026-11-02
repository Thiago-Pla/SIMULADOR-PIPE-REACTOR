//! Panel del controlador PID.

use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;
use yew::prelude::*;

/// propiedades del componente PidPanel.
#[derive(Properties, PartialEq, Clone)]
pub struct PidPanelProps {
    #[prop_or(true)]
    pub auto: bool,
    #[prop_or(330.0)]
    pub setpoint_k: f64,
    #[prop_or(0.0)]
    pub manual_valve_pct: f64,
    #[prop_or(1.0)]
    pub kp: f64,
    #[prop_or(10.0)]
    pub ti: f64,
    #[prop_or(0.0)]
    pub td: f64,

    #[prop_or_default]
    pub on_toggle_mode: Callback<bool>,
    #[prop_or_default]
    pub on_setpoint_change: Callback<f64>,
    #[prop_or_default]
    pub on_manual_valve_change: Callback<f64>,
    #[prop_or_default]
    pub on_params_change: Callback<(f64, f64, f64)>,
}

/// Parametro del controlador PID que edita el usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PidField {
    Kp,
    Ti,
    Td,
}

/// Reemplaza un parametro en la terna (kp, ti, td) y devuelve "None" si el valor
/// no es valido. Usa las mismas reglas que valida el backend (Sala::apply_command):
/// `kp > 0`, `ti > 0`, `td >= 0` y todos finitos; asi no se envian comandos que
/// el servidor rechazaria.
fn updated_params(
    current: (f64, f64, f64),
    field: PidField,
    value: f64,
) -> Option<(f64, f64, f64)> {
    if !value.is_finite() {
        return None;
    }
    let (kp, ti, td) = current;
    match field {
        PidField::Kp if value > 0.0 => Some((value, ti, td)),
        PidField::Ti if value > 0.0 => Some((kp, value, td)),
        PidField::Td if value >= 0.0 => Some((kp, ti, value)),
        _ => None,
    }
}

/// Panel interactivo de PID
#[function_component(PidPanel)]
pub fn pid_panel(props: &PidPanelProps) -> Html {
    let is_auto = props.auto;

    html! {
        <div class="border-t border-[var(--line)] pt-3 mb-3 flex-1 select-none text-xs">
            <div class="flex items-center justify-between mb-2">
                <span class="text-[10px] tracking-wider uppercase font-semibold text-[var(--muted)]">
                    { "PID" }
                </span>
                <button
                    onclick={
                        let cb = props.on_toggle_mode.clone();
                        move |_| cb.emit(!is_auto)
                    }
                    class={if is_auto {
                        "px-2.5 py-0.5 rounded-full text-[10.5px] font-bold transition-all shadow-xs bg-sky-500 text-white hover:bg-sky-400"
                    } else {
                        "px-2.5 py-0.5 rounded-full text-[10.5px] font-bold transition-all shadow-xs bg-amber-600 text-white hover:bg-amber-500"
                    }}
                >
                    { if is_auto { "AUTO" } else { "MANUAL" } }
                </button>
            </div>

            <div class="mb-2 bg-[var(--chip)] p-2 rounded-lg border border-[var(--line)]">
                <div class="flex justify-between text-[11px] mb-1">
                    <span class="font-medium text-[var(--muted)]">{ "T_sp:" }</span>
                    <span class="font-bold text-[var(--ink)]">{ format!("{:.1} K", props.setpoint_k) }</span>
                </div>
                <input
                    type="range"
                    min="300"
                    max="360"
                    step="0.5"
                    value={format!("{:.1}", props.setpoint_k)}
                    oninput={
                        let cb = props.on_setpoint_change.clone();
                        move |e: InputEvent| {
                            let Some(target) = e.target() else { return };
                            let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                            if let Ok(val) = input.value().parse::<f64>() {
                                cb.emit(val);
                            }
                        }
                    }
                    class="w-full accent-sky-400 cursor-pointer"
                />
            </div>

            {
                if !is_auto {
                    html! {
                        <div class="mb-2 bg-amber-950/30 p-2 rounded-lg border border-amber-600/40">
                            <div class="flex justify-between text-[11px] mb-1">
                                <span class="font-medium text-amber-200">
                                    { "Apertura Manual Válvula:" }
                                </span>
                                <span class="font-bold text-amber-300">
                                    { format!("{:.1}%", props.manual_valve_pct) }
                                </span>
                            </div>
                            <input
                                type="range"
                                min="0"
                                max="100"
                                step="1"
                                value={format!("{:.1}", props.manual_valve_pct)}
                                oninput={
                                    let cb = props.on_manual_valve_change.clone();
                                    move |e: InputEvent| {
                                        let Some(target) = e.target() else { return };
                                        let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                        if let Ok(val) = input.value().parse::<f64>() {
                                            cb.emit(val);
                                        }
                                    }
                                }
                                class="w-full accent-amber-500 cursor-pointer"
                            />
                        </div>
                    }
                } else {
                    html! {}
                }
            }

            <div class="grid grid-cols-3 gap-1.5">
                <div class="bg-[var(--chip)] p-1.5 rounded-lg border border-[var(--line)]">
                    <span class="text-[9.5px] text-[var(--muted)] block font-medium">{ "Kp" }</span>
                    <input
                        type="number"
                        step="0.1"
                        min="0.1"
                        max="30"
                        value={format!("{:.2}", props.kp)}
                        oninput={
                            let cb = props.on_params_change.clone();
                            let params = (props.kp, props.ti, props.td);
                            move |e: InputEvent| {
                                let Some(target) = e.target() else { return };
                                let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                if let Ok(val) = input.value().parse::<f64>()
                                    && let Some(new_params) = updated_params(params, PidField::Kp, val)
                                {
                                    cb.emit(new_params);
                                }
                            }
                        }
                        class="w-full font-bold text-xs bg-transparent border-b border-[var(--line)] focus:outline-none focus:border-sky-400 text-[var(--ink)] pt-0.5"
                    />
                </div>

                <div class="bg-[var(--chip)] p-1.5 rounded-lg border border-[var(--line)]">
                    <span class="text-[9.5px] text-[var(--muted)] block font-medium">{ "Ti" }</span>
                    <input
                        type="number"
                        step="1"
                        min="1"
                        max="300"
                        value={format!("{:.1}", props.ti)}
                        oninput={
                            let cb = props.on_params_change.clone();
                            let params = (props.kp, props.ti, props.td);
                            move |e: InputEvent| {
                                let Some(target) = e.target() else { return };
                                let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                if let Ok(val) = input.value().parse::<f64>()
                                    && let Some(new_params) = updated_params(params, PidField::Ti, val)
                                {
                                    cb.emit(new_params);
                                }
                            }
                        }
                        class="w-full font-bold text-xs bg-transparent border-b border-[var(--line)] focus:outline-none focus:border-sky-400 text-[var(--ink)] pt-0.5"
                    />
                </div>

                <div class="bg-[var(--chip)] p-1.5 rounded-lg border border-[var(--line)]">
                    <span class="text-[9.5px] text-[var(--muted)] block font-medium">{ "Td" }</span>
                    <input
                        type="number"
                        step="0.5"
                        min="0"
                        max="60"
                        value={format!("{:.1}", props.td)}
                        oninput={
                            let cb = props.on_params_change.clone();
                            let params = (props.kp, props.ti, props.td);
                            move |e: InputEvent| {
                                let Some(target) = e.target() else { return };
                                let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                if let Ok(val) = input.value().parse::<f64>()
                                    && let Some(new_params) = updated_params(params, PidField::Td, val)
                                {
                                    cb.emit(new_params);
                                }
                            }
                        }
                        class="w-full font-bold text-xs bg-transparent border-b border-[var(--line)] focus:outline-none focus:border-sky-400 text-[var(--ink)] pt-0.5"
                    />
                </div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: (f64, f64, f64) = (1.0, 10.0, 2.0);

    #[test]
    fn test_updated_params_replaces_only_edited_field() {
        assert_eq!(
            updated_params(BASE, PidField::Kp, 3.5),
            Some((3.5, 10.0, 2.0))
        );
        assert_eq!(
            updated_params(BASE, PidField::Ti, 30.0),
            Some((1.0, 30.0, 2.0))
        );
        assert_eq!(
            updated_params(BASE, PidField::Td, 0.0),
            Some((1.0, 10.0, 0.0))
        );
    }

    #[test]
    fn test_updated_params_rejects_values_the_backend_would_reject() {
        assert_eq!(updated_params(BASE, PidField::Kp, 0.0), None);
        assert_eq!(updated_params(BASE, PidField::Kp, -1.0), None);
        assert_eq!(updated_params(BASE, PidField::Ti, 0.0), None);
        assert_eq!(updated_params(BASE, PidField::Td, -0.1), None);
    }

    #[test]
    fn test_updated_params_rejects_non_finite_values() {
        assert_eq!(updated_params(BASE, PidField::Kp, f64::NAN), None);
        assert_eq!(updated_params(BASE, PidField::Ti, f64::INFINITY), None);
        assert_eq!(updated_params(BASE, PidField::Td, f64::NEG_INFINITY), None);
    }
}
