//! Panel del controlador PID y sintonía térmica.

use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;
use yew::prelude::*;

/// Propiedades del componente PidPanel.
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

/// Parámetro del controlador PID que edita el usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PidField {
    Kp,
    Ti,
    Td,
}

/// Reemplaza un parámetro en la terna (kp, ti, td) y devuelve None si el valor
/// no es válido. Usa las mismas reglas que valida el backend:
/// `kp > 0`, `ti > 0`, `td >= 0` y todos finitos.
pub fn updated_params(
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

/// Panel interactivo de control PID.
#[function_component(PidPanel)]
pub fn pid_panel(props: &PidPanelProps) -> Html {
    let is_auto = props.auto;
    let temp_c = props.setpoint_k - 273.15;

    html! {
        <div class="pt-2 mb-2 flex-1 select-none text-xs flex flex-col gap-3">
            <div class="flex items-center justify-between px-0.5">
                <span class="text-[10.5px] tracking-[0.14em] uppercase font-bold text-white">
                    { "TEMP & CONTROL PID" }
                </span>
                <button
                    onclick={
                        let cb = props.on_toggle_mode.clone();
                        move |_| cb.emit(!is_auto)
                    }
                    class={classes!(
                        "px-3", "py-0.5", "rounded-full", "text-[10.5px]", "font-bold", "tracking-wider", "transition-all", "cursor-pointer", "shadow-sm",
                        if is_auto {
                            "bg-white text-[#0d0f14] ring-1 ring-white/60"
                        } else {
                            "bg-amber-500 text-white ring-1 ring-amber-400"
                        }
                    )}
                >
                    { if is_auto { "AUTO" } else { "MANUAL" } }
                </button>
            </div>

            <div class="bg-[var(--chip)]/75 p-2.5 rounded-xl border border-[var(--line)] flex flex-col gap-1.5">
                <div class="flex justify-between items-center text-[11px]">
                    <span class="font-semibold text-white">{ "Temperatura SP" }</span>
                    <span class="font-extrabold text-[13px] text-white tabular-nums tracking-tight">
                        { format!("{:.1} K ({:.1} °C)", props.setpoint_k, temp_c) }
                    </span>
                </div>

                <div class="opsmaster-slider-track">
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
                        class="w-full accent-white cursor-pointer h-2 bg-transparent"
                    />
                </div>
            </div>

            <div class={classes!(
                "p-2.5", "rounded-xl", "border", "flex", "flex-col", "gap-1.5", "transition-all",
                if is_auto {
                    "bg-[var(--chip)]/75 border-[var(--line)]"
                } else {
                    "bg-amber-950/20 border-amber-500/40"
                }
            )}>
                <div class="flex justify-between items-center text-[11px]">
                    <span class="font-semibold text-white">
                        { if is_auto { "Válvula Refrigerante (Auto)" } else { "Apertura Manual Válvula" } }
                    </span>
                    <span class={classes!(
                        "font-extrabold", "text-[13px]", "tabular-nums", "tracking-tight",
                        if is_auto { "text-sky-300" } else { "text-amber-300" }
                    )}>
                        { format!("{:.1}%", props.manual_valve_pct) }
                    </span>
                </div>

                <div class="opsmaster-slider-track">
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
                        class={classes!(
                            "w-full", "cursor-pointer", "h-2", "bg-transparent",
                            if is_auto { "accent-sky-400" } else { "accent-amber-400" }
                        )}
                    />
                </div>
            </div>

            <div class="flex flex-col gap-1.5">
                <span class="text-[10px] uppercase tracking-[0.14em] font-bold text-white px-0.5">
                    { "Sintonía PID (Kp · Ti · Td)" }
                </span>
                <div class="grid grid-cols-3 gap-2">
                    <div class="bg-[var(--chip)]/80 p-2 rounded-xl border border-[var(--line)] flex flex-col">
                        <span class="text-[9.5px] text-white font-semibold">{ "Kp (Ganancia)" }</span>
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
                            class="w-full font-extrabold text-sm tabular-nums bg-transparent border-b border-[var(--line)] focus:outline-none focus:border-white text-white pt-1"
                        />
                    </div>

                    <div class="bg-[var(--chip)]/80 p-2 rounded-xl border border-[var(--line)] flex flex-col">
                        <span class="text-[9.5px] text-white font-semibold">{ "Ti (Integral, s)" }</span>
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
                            class="w-full font-extrabold text-sm tabular-nums bg-transparent border-b border-[var(--line)] focus:outline-none focus:border-white text-white pt-1"
                        />
                    </div>

                    <div class="bg-[var(--chip)]/80 p-2 rounded-xl border border-[var(--line)] flex flex-col">
                        <span class="text-[9.5px] text-white font-semibold">{ "Td (Deriv., s)" }</span>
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
                            class="w-full font-extrabold text-sm tabular-nums bg-transparent border-b border-[var(--line)] focus:outline-none focus:border-white text-white pt-1"
                        />
                    </div>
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
