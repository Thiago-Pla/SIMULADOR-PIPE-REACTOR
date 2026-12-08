use pipe_core::model::TwoStreamFeed;
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;
use yew::prelude::*;

#[inline]
#[must_use]
pub fn m3_s_to_l_s(flow_m3_s: f64) -> f64 {
    flow_m3_s * 1000.0
}

#[inline]
#[must_use]
pub fn l_s_to_m3_s(flow_l_s: f64) -> f64 {
    flow_l_s / 1000.0
}

#[must_use]
pub fn diluted_concentrations(fa: f64, fb: f64, ca_tank: f64, cb_tank: f64) -> (f64, f64) {
    let feed = TwoStreamFeed::new(fa, fb, ca_tank, cb_tank, 300.0, 300.0);
    let inputs = feed.mix_into_inputs(0.0, 290.0);
    (inputs.ca0, inputs.cb0)
}

#[must_use]
pub fn flows_from_feed(f: f64, ca0: f64, cb0: f64) -> (f64, f64) {
    let f_clean = if f.is_finite() { f.max(0.0) } else { 0.0 };
    let ca_clean = if ca0.is_finite() { ca0.max(0.0) } else { 0.0 };
    let cb_clean = if cb0.is_finite() { cb0.max(0.0) } else { 0.0 };
    let c_sum = ca_clean + cb_clean;
    if c_sum > 1e-9 {
        let ratio_a = (ca_clean / c_sum).clamp(0.0, 1.0);
        let fa = f_clean * ratio_a;
        let fb = (f_clean - fa).max(0.0);
        (fa, fb)
    } else {
        let half = f_clean * 0.5;
        (half, half)
    }
}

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

    #[prop_or(0.005)]
    pub flow_a: f64,
    #[prop_or(0.005)]
    pub flow_b: f64,
    #[prop_or(4000.0)]
    pub ca_tank: f64,
    #[prop_or(4000.0)]
    pub cb_tank: f64,
    #[prop_or(false)]
    pub read_only: bool,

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PidField {
    Kp,
    Ti,
    Td,
}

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

#[function_component(PidPanel)]
pub fn pid_panel(props: &PidPanelProps) -> Html {
    let kp_text = use_state(|| format!("{:.2}", props.kp));
    let ti_text = use_state(|| format!("{:.1}", props.ti));
    let td_text = use_state(|| format!("{:.1}", props.td));
    let focused_field = use_state(|| None::<PidField>);

    let is_auto = props.auto;
    let is_read_only = props.read_only;
    let temp_c = props.setpoint_k - 273.15;
    let valve_pct = props.manual_valve_pct.clamp(0.0, 100.0);

    let fa_ls = m3_s_to_l_s(props.flow_a);
    let fb_ls = m3_s_to_l_s(props.flow_b);
    let f_total_ls = fa_ls + fb_ls;
    let fa_pct = ((fa_ls / 20.0) * 100.0).clamp(0.0, 100.0);
    let fb_pct = ((fb_ls / 20.0) * 100.0).clamp(0.0, 100.0);
    let (ca0, cb0) =
        diluted_concentrations(props.flow_a, props.flow_b, props.ca_tank, props.cb_tank);

    html! {
        <div class="select-none text-xs flex flex-col gap-2.5">
            <section class="jf-card p-3 flex flex-col gap-2.5">
                <div class="jf-ct">
                    <span>{ "CONTROLADOR PID" }</span>
                </div>

                <div class="flex items-center justify-between">
                    <span class="jf-tiny">{ "Modo de Control Térmico" }</span>
                    <button
                        disabled={is_read_only}
                        onclick={
                            let cb = props.on_toggle_mode.clone();
                            move |_| {
                                if !is_read_only {
                                    cb.emit(!is_auto);
                                }
                            }
                        }
                        class={classes!(
                            "jf-btn", "!px-2.5", "!py-1", "!text-[10px]",
                            if is_auto { Some("teal-on") } else { Some("on") }
                        )}
                    >
                        { if is_auto { "AUTO" } else { "MANUAL" } }
                    </button>
                </div>

                <div class="bg-[#091018]/80 p-2 rounded-xl border border-[var(--line)] flex flex-col gap-1.5">
                    <div class="flex justify-between items-center text-[11px]">
                        <span class="jf-tiny !text-[9.5px]">{ "Temperatura SP" }</span>
                        <span class="font-bold text-[12px] text-[var(--ink)] tabular-nums">
                            { format!("{:.1} K ({:.1} °C)", props.setpoint_k, temp_c) }
                        </span>
                    </div>
                    <input
                        type="range"
                        min="300"
                        max="360"
                        step="0.5"
                        disabled={is_read_only}
                        value={format!("{:.1}", props.setpoint_k)}
                        oninput={
                            let cb = props.on_setpoint_change.clone();
                            move |e: InputEvent| {
                                if is_read_only {
                                    return;
                                }
                                let Some(target) = e.target() else { return };
                                let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                if let Ok(val) = input.value().parse::<f64>() {
                                    cb.emit(val);
                                }
                            }
                        }
                        class="jf-range w-full"
                    />
                </div>

                <div class={classes!(
                    "p-2", "rounded-xl", "border", "flex", "flex-col", "gap-1.5", "transition-all",
                    if is_auto {
                        "bg-[#091018]/80 border-[var(--line)]"
                    } else {
                        "bg-[#121e2b]/95 border-[var(--coral)]"
                    }
                )}>
                    <div class="flex justify-between items-center">
                        <div class="flex items-center gap-1.5">
                            <span class="jf-tiny !text-[9.5px]">{ "Apertura Válvula" }</span>
                            <span class={if is_auto { "jf-tag" } else { "jf-tag hot" }}>
                                { if is_auto { "AUTO (PID)" } else { "MANUAL" } }
                            </span>
                        </div>
                        <span class={classes!(
                            "font-bold", "text-[12px]", "tabular-nums",
                            if is_auto { "text-[var(--teal)]" } else { "text-[var(--coral)]" }
                        )}>
                            { format!("{:.1}%", props.manual_valve_pct) }
                        </span>
                    </div>

                    <div class="jf-armrow">
                        <span class="text-[9.5px] text-[var(--mid)] w-10">{ "VÁLV." }</span>
                        <div class="jf-armbar">
                            <div
                                class="jf-armfill"
                                style={format!("width: {:.1}%;", valve_pct)}
                            />
                        </div>
                        <span class="text-[10px] font-semibold tabular-nums w-10 text-right">
                            { format!("{:.0}%", valve_pct) }
                        </span>
                    </div>

                    <input
                        type="range"
                        min="0"
                        max="100"
                        step="1"
                        disabled={is_auto || is_read_only}
                        value={format!("{:.1}", props.manual_valve_pct)}
                        oninput={
                            let cb = props.on_manual_valve_change.clone();
                            move |e: InputEvent| {
                                if !is_auto && !is_read_only {
                                    let Some(target) = e.target() else { return };
                                    let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                    if let Ok(val) = input.value().parse::<f64>() {
                                        cb.emit(val);
                                    }
                                }
                            }
                        }
                        class="jf-range w-full"
                    />
                </div>

                <div class="flex flex-col gap-1.5">
                    <span class="jf-tiny !text-[9.5px]">
                        { "Sintonía PID (Kp · Ti · Td)" }
                    </span>
                    <div class="grid grid-cols-3 gap-1.5">
                        <div class="bg-[#091018]/85 p-1.5 rounded-lg border border-[var(--line)] flex flex-col">
                            <span class="jf-tiny !text-[8.5px]">{ "Kp" }</span>
                            <input
                                type="number"
                                step="0.1"
                                min="0.1"
                                max="30"
                                disabled={is_read_only}
                                value={
                                    if *focused_field == Some(PidField::Kp) {
                                        (*kp_text).clone()
                                    } else {
                                        format!("{:.2}", props.kp)
                                    }
                                }
                                onfocus={
                                    let focused_field = focused_field.clone();
                                    let kp_text = kp_text.clone();
                                    let current_kp = props.kp;
                                    move |_| {
                                        kp_text.set(format!("{:.2}", current_kp));
                                        focused_field.set(Some(PidField::Kp));
                                    }
                                }
                                onblur={
                                    let focused_field = focused_field.clone();
                                    let kp_text = kp_text.clone();
                                    let current_kp = props.kp;
                                    move |_| {
                                        if *focused_field == Some(PidField::Kp) {
                                            focused_field.set(None);
                                        }
                                        kp_text.set(format!("{:.2}", current_kp));
                                    }
                                }
                                oninput={
                                    let cb = props.on_params_change.clone();
                                    let kp_text = kp_text.clone();
                                    let focused_field = focused_field.clone();
                                    let params = (props.kp, props.ti, props.td);
                                    move |e: InputEvent| {
                                        if is_read_only {
                                            return;
                                        }
                                        let Some(target) = e.target() else { return };
                                        let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                        let raw = input.value();
                                        focused_field.set(Some(PidField::Kp));
                                        kp_text.set(raw.clone());
                                        if let Ok(val) = raw.parse::<f64>()
                                            && let Some(new_params) = updated_params(params, PidField::Kp, val)
                                        {
                                            cb.emit(new_params);
                                        }
                                    }
                                }
                                class="w-full font-bold text-xs tabular-nums bg-transparent border-b border-[var(--line)] focus:outline-none focus:border-[var(--coral)] text-[var(--ink)] pt-0.5 disabled:opacity-50 disabled:cursor-not-allowed"
                            />
                        </div>

                        <div class="bg-[#091018]/85 p-1.5 rounded-lg border border-[var(--line)] flex flex-col">
                            <span class="jf-tiny !text-[8.5px]">{ "Ti (s)" }</span>
                            <input
                                type="number"
                                step="1"
                                min="1"
                                max="300"
                                disabled={is_read_only}
                                value={
                                    if *focused_field == Some(PidField::Ti) {
                                        (*ti_text).clone()
                                    } else {
                                        format!("{:.1}", props.ti)
                                    }
                                }
                                onfocus={
                                    let focused_field = focused_field.clone();
                                    let ti_text = ti_text.clone();
                                    let current_ti = props.ti;
                                    move |_| {
                                        ti_text.set(format!("{:.1}", current_ti));
                                        focused_field.set(Some(PidField::Ti));
                                    }
                                }
                                onblur={
                                    let focused_field = focused_field.clone();
                                    let ti_text = ti_text.clone();
                                    let current_ti = props.ti;
                                    move |_| {
                                        if *focused_field == Some(PidField::Ti) {
                                            focused_field.set(None);
                                        }
                                        ti_text.set(format!("{:.1}", current_ti));
                                    }
                                }
                                oninput={
                                    let cb = props.on_params_change.clone();
                                    let ti_text = ti_text.clone();
                                    let focused_field = focused_field.clone();
                                    let params = (props.kp, props.ti, props.td);
                                    move |e: InputEvent| {
                                        if is_read_only {
                                            return;
                                        }
                                        let Some(target) = e.target() else { return };
                                        let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                        let raw = input.value();
                                        focused_field.set(Some(PidField::Ti));
                                        ti_text.set(raw.clone());
                                        if let Ok(val) = raw.parse::<f64>()
                                            && let Some(new_params) = updated_params(params, PidField::Ti, val)
                                        {
                                            cb.emit(new_params);
                                        }
                                    }
                                }
                                class="w-full font-bold text-xs tabular-nums bg-transparent border-b border-[var(--line)] focus:outline-none focus:border-[var(--coral)] text-[var(--ink)] pt-0.5 disabled:opacity-50 disabled:cursor-not-allowed"
                            />
                        </div>

                        <div class="bg-[#091018]/85 p-1.5 rounded-lg border border-[var(--line)] flex flex-col">
                            <span class="jf-tiny !text-[8.5px]">{ "Td (s)" }</span>
                            <input
                                type="number"
                                step="0.5"
                                min="0"
                                max="60"
                                disabled={is_read_only}
                                value={
                                    if *focused_field == Some(PidField::Td) {
                                        (*td_text).clone()
                                    } else {
                                        format!("{:.1}", props.td)
                                    }
                                }
                                onfocus={
                                    let focused_field = focused_field.clone();
                                    let td_text = td_text.clone();
                                    let current_td = props.td;
                                    move |_| {
                                        td_text.set(format!("{:.1}", current_td));
                                        focused_field.set(Some(PidField::Td));
                                    }
                                }
                                onblur={
                                    let focused_field = focused_field.clone();
                                    let td_text = td_text.clone();
                                    let current_td = props.td;
                                    move |_| {
                                        if *focused_field == Some(PidField::Td) {
                                            focused_field.set(None);
                                        }
                                        td_text.set(format!("{:.1}", current_td));
                                    }
                                }
                                oninput={
                                    let cb = props.on_params_change.clone();
                                    let td_text = td_text.clone();
                                    let focused_field = focused_field.clone();
                                    let params = (props.kp, props.ti, props.td);
                                    move |e: InputEvent| {
                                        if is_read_only {
                                            return;
                                        }
                                        let Some(target) = e.target() else { return };
                                        let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                        let raw = input.value();
                                        focused_field.set(Some(PidField::Td));
                                        td_text.set(raw.clone());
                                        if let Ok(val) = raw.parse::<f64>()
                                            && let Some(new_params) = updated_params(params, PidField::Td, val)
                                        {
                                            cb.emit(new_params);
                                        }
                                    }
                                }
                                class="w-full font-bold text-xs tabular-nums bg-transparent border-b border-[var(--line)] focus:outline-none focus:border-[var(--coral)] text-[var(--ink)] pt-0.5 disabled:opacity-50 disabled:cursor-not-allowed"
                            />
                        </div>
                    </div>
                </div>
            </section>

            <section class="jf-card p-3 flex flex-col gap-2">
                <div class="jf-ct">
                    <span>{ "CORRIENTES DE ENTRADA A/B" }</span>
                </div>

                <div class="flex flex-col gap-1">
                    <div class="jf-armrow">
                        <span class="font-semibold text-[var(--teal)] w-20">{ "FLUJO A" }</span>
                        <div class="jf-armbar">
                            <div
                                class="jf-armfill teal"
                                style={format!("width: {:.1}%;", fa_pct)}
                            />
                        </div>
                        <span class="font-bold tabular-nums w-14 text-right">{ format!("{:.1} L/s", fa_ls) }</span>
                    </div>
                    <input
                        type="range"
                        min="0"
                        max="20"
                        step="0.1"
                        disabled={is_read_only}
                        value={format!("{:.1}", fa_ls)}
                        oninput={
                            let cb = props.on_feed_change.clone();
                            let current_fb = props.flow_b;
                            move |e: InputEvent| {
                                if is_read_only {
                                    return;
                                }
                                let Some(target) = e.target() else { return };
                                let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                if let Ok(val_ls) = input.value().parse::<f64>() {
                                    let val_m3 = l_s_to_m3_s(val_ls);
                                    cb.emit((val_m3, current_fb));
                                }
                            }
                        }
                        class="jf-range w-full"
                    />
                </div>

                <div class="flex flex-col gap-1">
                    <div class="jf-armrow">
                        <span class="font-semibold text-[var(--coral)] w-20">{ "FLUJO B" }</span>
                        <div class="jf-armbar">
                            <div
                                class="jf-armfill"
                                style={format!("width: {:.1}%;", fb_pct)}
                            />
                        </div>
                        <span class="font-bold tabular-nums w-14 text-right">{ format!("{:.1} L/s", fb_ls) }</span>
                    </div>
                    <input
                        type="range"
                        min="0"
                        max="20"
                        step="0.1"
                        disabled={is_read_only}
                        value={format!("{:.1}", fb_ls)}
                        oninput={
                            let cb = props.on_feed_change.clone();
                            let current_fa = props.flow_a;
                            move |e: InputEvent| {
                                if is_read_only {
                                    return;
                                }
                                let Some(target) = e.target() else { return };
                                let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                if let Ok(val_ls) = input.value().parse::<f64>() {
                                    let val_m3 = l_s_to_m3_s(val_ls);
                                    cb.emit((current_fa, val_m3));
                                }
                            }
                        }
                        class="jf-range w-full"
                    />
                </div>

                <div class="jf-tri">
                    <div class="flex flex-col">
                        <span class="jf-tiny !text-[8.5px]">{ "F TOTAL" }</span>
                        <span class="font-bold text-[11px] text-[var(--ink)] tabular-nums mt-0.5">
                            { format!("{:.1} L/s", f_total_ls) }
                        </span>
                    </div>
                    <div class="flex flex-col">
                        <span class="jf-tiny !text-[8.5px]">{ "CA0 (MEZCLA)" }</span>
                        <span class="font-bold text-[11px] text-[var(--teal)] tabular-nums mt-0.5">
                            { format!("{:.0} mol/m³", ca0) }
                        </span>
                    </div>
                    <div class="flex flex-col">
                        <span class="jf-tiny !text-[8.5px]">{ "CB0 (MEZCLA)" }</span>
                        <span class="font-bold text-[11px] text-[var(--coral)] tabular-nums mt-0.5">
                            { format!("{:.0} mol/m³", cb0) }
                        </span>
                    </div>
                </div>
            </section>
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
        let (ca0, cb0) = diluted_concentrations(0.005, 0.005, 4000.0, 4000.0);
        assert!((ca0 - 2000.0).abs() < 1e-9);
        assert!((cb0 - 2000.0).abs() < 1e-9);
        let (ca0_low, cb0_low) = diluted_concentrations(0.005, 0.005, 2000.0, 2000.0);
        assert!((ca0_low - 1000.0).abs() < 1e-9);
        assert!((cb0_low - 1000.0).abs() < 1e-9);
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

    #[test]
    fn test_flows_from_feed_reconstructs_symmetric_and_asymmetric_streams() {
        let (fa_eq, fb_eq) = flows_from_feed(0.010, 2000.0, 2000.0);
        assert!((fa_eq - 0.005).abs() < 1e-12);
        assert!((fb_eq - 0.005).abs() < 1e-12);

        let (ca0, cb0) = diluted_concentrations(0.015, 0.005, 4000.0, 4000.0);
        let (fa_asym, fb_asym) = flows_from_feed(0.020, ca0, cb0);
        assert!((fa_asym - 0.015).abs() < 1e-12);
        assert!((fb_asym - 0.005).abs() < 1e-12);

        let (fa_only_a, fb_only_a) = flows_from_feed(0.008, 4000.0, 0.0);
        assert!((fa_only_a - 0.008).abs() < 1e-12);
        assert!((fb_only_a - 0.0).abs() < 1e-12);

        let (fa_zero, fb_zero) = flows_from_feed(0.0, 0.0, 0.0);
        assert_eq!((fa_zero, fb_zero), (0.0, 0.0));

        let (fa_nan, fb_nan) = flows_from_feed(f64::NAN, f64::NAN, -10.0);
        assert_eq!((fa_nan, fb_nan), (0.0, 0.0));
    }
}
