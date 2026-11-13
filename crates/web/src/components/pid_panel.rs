//! Panel del controlador PID, sintonía térmica e instrumentación de caudal bicomponente.

use pipe_core::model::TwoStreamFeed;
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;
use yew::prelude::*;

/// Convierte caudal volumétrico de m³/s a L/s.
#[inline]
#[must_use]
pub fn m3_s_to_l_s(flow_m3_s: f64) -> f64 {
    flow_m3_s * 1000.0
}

/// Convierte caudal volumétrico de L/s a m³/s.
#[inline]
#[must_use]
pub fn l_s_to_m3_s(flow_l_s: f64) -> f64 {
    flow_l_s / 1000.0
}

/// Calcula las concentraciones diluidas efectivas a la entrada tras mezclarse los dos tubos de alimentación:
/// `C_A0 = F_A * C_A,tanque / (F_A + F_B)`
/// `C_B0 = F_B * C_B,tanque / (F_A + F_B)`
/// Reutiliza directamente el balance físico de mezcla de `pipe_core::model::TwoStreamFeed::mix_into_inputs`.
#[must_use]
pub fn diluted_concentrations(fa: f64, fb: f64, ca_tank: f64, cb_tank: f64) -> (f64, f64) {
    let feed = TwoStreamFeed::new(fa, fb, ca_tank, cb_tank, 300.0, 300.0);
    let inputs = feed.mix_into_inputs(0.0, 290.0);
    (inputs.ca0, inputs.cb0)
}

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

    // Caudales bicomponente Tubo A y Tubo B [m^3/s]
    #[prop_or(0.005)]
    pub flow_a: f64,
    #[prop_or(0.005)]
    pub flow_b: f64,
    #[prop_or(2000.0)]
    pub ca_tank: f64,
    #[prop_or(2000.0)]
    pub cb_tank: f64,

    #[prop_or_default]
    pub on_toggle_mode: Callback<bool>,
    #[prop_or_default]
    pub on_setpoint_change: Callback<f64>,
    #[prop_or_default]
    pub on_manual_valve_change: Callback<f64>,
    #[prop_or_default]
    pub on_params_change: Callback<(f64, f64, f64)>,
    #[prop_or_default]
    pub on_feed_change: Callback<(f64, f64)>,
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

/// Panel interactivo de control PID y alimentación bicomponente.
#[function_component(PidPanel)]
pub fn pid_panel(props: &PidPanelProps) -> Html {
    let is_auto = props.auto;
    let temp_c = props.setpoint_k - 273.15;

    let fa_ls = m3_s_to_l_s(props.flow_a);
    let fb_ls = m3_s_to_l_s(props.flow_b);
    let f_total_ls = fa_ls + fb_ls;
    let (ca0, cb0) =
        diluted_concentrations(props.flow_a, props.flow_b, props.ca_tank, props.cb_tank);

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
                    <div class="flex items-center gap-1.5">
                        <span class="font-semibold text-white">
                            { "Apertura Válvula" }
                        </span>
                        <span class={if is_auto {
                            "px-1.5 py-0.5 rounded text-[9px] font-bold bg-sky-500/20 text-sky-300 border border-sky-500/40"
                        } else {
                            "px-1.5 py-0.5 rounded text-[9px] font-bold bg-amber-500/20 text-amber-300 border border-amber-500/40"
                        }}>
                            { if is_auto { "AUTO (PID)" } else { "MANUAL" } }
                        </span>
                    </div>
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
                        disabled={is_auto}
                        value={format!("{:.1}", props.manual_valve_pct)}
                        oninput={
                            let cb = props.on_manual_valve_change.clone();
                            move |e: InputEvent| {
                                if !is_auto {
                                    let Some(target) = e.target() else { return };
                                    let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                    if let Ok(val) = input.value().parse::<f64>() {
                                        cb.emit(val);
                                    }
                                }
                            }
                        }
                        class={classes!(
                            "w-full", "h-2", "bg-transparent",
                            if is_auto {
                                "accent-sky-400 cursor-not-allowed opacity-85"
                            } else {
                                "accent-amber-400 cursor-pointer"
                            }
                        )}
                    />
                </div>
            </div>

            <div class="bg-[var(--chip)]/75 p-2.5 rounded-xl border border-[var(--line)] flex flex-col gap-1.5">
                <div class="flex justify-between items-center text-[10px] uppercase tracking-wider font-bold text-white">
                    <span>{ "Alimentación (Caudal A / B)" }</span>
                    <span class="tabular-nums text-sky-300 font-extrabold">
                        { format!("Total: {:.1} L/s", f_total_ls) }
                    </span>
                </div>

                <div>
                    <div class="flex justify-between text-[10.5px] mb-0.5">
                        <span class="font-semibold text-emerald-400">{ "Caudal Tubo A:" }</span>
                        <span class="font-bold text-white tabular-nums">{ format!("{:.1} L/s", fa_ls) }</span>
                    </div>
                    <input
                        type="range"
                        min="0"
                        max="20"
                        step="0.1"
                        value={format!("{:.1}", fa_ls)}
                        oninput={
                            let cb = props.on_feed_change.clone();
                            let current_fb = props.flow_b;
                            move |e: InputEvent| {
                                let Some(target) = e.target() else { return };
                                let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                if let Ok(val_ls) = input.value().parse::<f64>() {
                                    let val_m3 = l_s_to_m3_s(val_ls);
                                    cb.emit((val_m3, current_fb));
                                }
                            }
                        }
                        class="w-full accent-emerald-400 cursor-pointer h-1.5"
                    />
                </div>

                <div>
                    <div class="flex justify-between text-[10.5px] mb-0.5">
                        <span class="font-semibold text-indigo-300">{ "Caudal Tubo B:" }</span>
                        <span class="font-bold text-white tabular-nums">{ format!("{:.1} L/s", fb_ls) }</span>
                    </div>
                    <input
                        type="range"
                        min="0"
                        max="20"
                        step="0.1"
                        value={format!("{:.1}", fb_ls)}
                        oninput={
                            let cb = props.on_feed_change.clone();
                            let current_fa = props.flow_a;
                            move |e: InputEvent| {
                                let Some(target) = e.target() else { return };
                                let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                if let Ok(val_ls) = input.value().parse::<f64>() {
                                    let val_m3 = l_s_to_m3_s(val_ls);
                                    cb.emit((current_fa, val_m3));
                                }
                            }
                        }
                        class="w-full accent-indigo-400 cursor-pointer h-1.5"
                    />
                </div>

                <div class="grid grid-cols-2 gap-1.5 text-[9.5px] pt-1.5 border-t border-[var(--line)]">
                    <div class="flex flex-col">
                        <span class="text-white font-medium">{ "Conc. Entrada A diluida:" }</span>
                        <span class="font-bold text-emerald-400 tabular-nums">{ format!("{:.0} mol/m³", ca0) }</span>
                    </div>
                    <div class="flex flex-col">
                        <span class="text-white font-medium">{ "Conc. Entrada B diluida:" }</span>
                        <span class="font-bold text-indigo-300 tabular-nums">{ format!("{:.0} mol/m³", cb0) }</span>
                    </div>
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

    #[test]
    fn test_flow_unit_conversions() {
        assert!((m3_s_to_l_s(0.005) - 5.0).abs() < 1e-12);
        assert!((l_s_to_m3_s(5.0) - 0.005).abs() < 1e-12);
        assert!((m3_s_to_l_s(0.01) - 10.0).abs() < 1e-12);
    }

    #[test]
    fn test_diluted_concentrations_equal_flows() {
        let (ca0, cb0) = diluted_concentrations(0.005, 0.005, 2000.0, 2000.0);
        assert!((ca0 - 1000.0).abs() < 1e-9);
        assert!((cb0 - 1000.0).abs() < 1e-9);
    }

    #[test]
    fn test_diluted_concentrations_unequal_flows() {
        let (ca0, cb0) = diluted_concentrations(0.003, 0.001, 2000.0, 2000.0);
        assert!((ca0 - 1500.0).abs() < 1e-9);
        assert!((cb0 - 500.0).abs() < 1e-9);
    }

    #[test]
    fn test_diluted_concentrations_zero_total_flow_safe() {
        let (ca0, cb0) = diluted_concentrations(0.0, 0.0, 2000.0, 1500.0);
        assert_eq!(ca0, 2000.0);
        assert_eq!(cb0, 1500.0);
    }
}
