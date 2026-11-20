//! Componente de gráficos de telemetría en tiempo real (5 Hz).

use common::protocol::dto::TelemetrySample;
use std::fmt::Write as _;
use yew::prelude::*;

pub const WIDTH: f64 = 800.0;
pub const HEIGHT: f64 = 125.0;
pub const PADDING_TOP: f64 = 10.0;
pub const PADDING_RIGHT: f64 = 15.0;
pub const PADDING_BOTTOM: f64 = 18.0;
pub const PADDING_LEFT: f64 = 40.0;
pub const PLOT_W: f64 = WIDTH - PADDING_LEFT - PADDING_RIGHT; // 745.0
pub const PLOT_H: f64 = HEIGHT - PADDING_TOP - PADDING_BOTTOM; // 97.0

pub const MIN_TEMP: f64 = 280.0;
pub const MAX_TEMP: f64 = 365.0;

pub const MIN_CONC: f64 = 0.0;
pub const MAX_CONC: f64 = 1.2;

/// Mapea linealmente una coordenada temporal `t` al eje X del SVG.
#[inline]
pub fn get_x(t: f64, min_t: f64, time_span: f64) -> f64 {
    PADDING_LEFT + ((t - min_t) / time_span) * PLOT_W
}

/// Mapea linealmente una temperatura en Kelvin al eje Y del SVG (invertido).
#[inline]
pub fn get_y_temp(temp: f64) -> f64 {
    let clamped = temp.clamp(MIN_TEMP, MAX_TEMP);
    PADDING_TOP + PLOT_H - ((clamped - MIN_TEMP) / (MAX_TEMP - MIN_TEMP)) * PLOT_H
}

/// Mapea linealmente una concentración molar en mol/L al eje Y del SVG.
#[inline]
pub fn get_y_conc(c: f64) -> f64 {
    get_y_conc_with_max(c, MAX_CONC)
}

/// Mapea linealmente una concentración molar en mol/L al eje Y del SVG con límite superior dinámico.
#[inline]
pub fn get_y_conc_with_max(c: f64, max_conc: f64) -> f64 {
    let top = max_conc.max(MIN_CONC + 0.1);
    let clamped = c.clamp(MIN_CONC, top);
    PADDING_TOP + PLOT_H - ((clamped - MIN_CONC) / (top - MIN_CONC)) * PLOT_H
}

/// Mapea linealmente la apertura de válvula en porcentaje (0..100%) al eje Y del SVG.
#[inline]
pub fn get_y_valve(v: f64) -> f64 {
    let clamped = v.clamp(0.0, 100.0);
    PADDING_TOP + PLOT_H - (clamped / 100.0) * PLOT_H
}

/// Construye una cadena de comandos SVG path (`M x y L x y ...`) a partir de las muestras.
pub fn generate_svg_path<F>(
    samples: &[TelemetrySample],
    min_t: f64,
    time_span: f64,
    mut get_y: F,
) -> String
where
    F: FnMut(&TelemetrySample) -> f64,
{
    let mut path = String::with_capacity(samples.len() * 16);
    let flat_time = time_span < 1e-3;
    let n = samples.len();
    for (i, s) in samples.iter().enumerate() {
        let cmd = if i == 0 { 'M' } else { 'L' };
        let x = if flat_time {
            if n <= 1 {
                PADDING_LEFT
            } else {
                PADDING_LEFT + (i as f64 / (n - 1) as f64) * PLOT_W
            }
        } else {
            get_x(s.sim_time_s, min_t, time_span)
        };
        let y = get_y(s);
        let _ = write!(path, "{cmd} {x:.1} {y:.1} ");
    }
    path
}

/// Helper para normalizar concentraciones a mol/L si vienen en mol/m³ del motor.
#[inline]
pub fn normalize_conc(val: f64) -> f64 {
    if val > 10.0 { val / 1000.0 } else { val }
}

#[derive(Properties, PartialEq, Clone, Default)]
pub struct TelemetryChartsProps {
    #[prop_or_default]
    pub history: Vec<TelemetrySample>,
    #[prop_or_default]
    pub current: Option<TelemetrySample>,
}

#[function_component(TelemetryCharts)]
pub fn telemetry_charts(props: &TelemetryChartsProps) -> Html {
    if props.history.is_empty() {
        return html! {
            <div class="h-24 sm:h-28 flex items-center justify-center text-xs font-mono text-[var(--mid)] font-semibold border-t border-[var(--line)]">
                <span class="animate-pulse">{ "Recopilando telemetría en tiempo real (5 Hz)..." }</span>
            </div>
        };
    }

    // Ventana deslizante de las últimas 80 muestras (~16 segundos a 5 Hz)
    let start_idx = props.history.len().saturating_sub(80);
    let raw_samples = &props.history[start_idx..];
    let single_holder;
    let window_samples: &[TelemetrySample] = if raw_samples.len() == 1 {
        single_holder = [raw_samples[0].clone(), raw_samples[0].clone()];
        &single_holder
    } else {
        raw_samples
    };

    let min_t = window_samples[0].sim_time_s;
    let max_t = window_samples[window_samples.len() - 1].sim_time_s;
    let time_span = (max_t - min_t).max(1.0);

    let path_tj = generate_svg_path(window_samples, min_t, time_span, |s| get_y_temp(s.tj));
    let path_tsp = generate_svg_path(window_samples, min_t, time_span, |s| get_y_temp(s.pid_sp));
    let path_tmed = generate_svg_path(window_samples, min_t, time_span, |s| {
        get_y_temp(s.t_measured)
    });
    let path_treal = generate_svg_path(window_samples, min_t, time_span, |s| get_y_temp(s.t_real));

    let raw_max = window_samples.iter().fold(2.5_f64, |acc, s| {
        acc.max(normalize_conc(s.ca)).max(normalize_conc(s.cb))
    });
    let dynamic_max_conc = if raw_max <= 2.5 {
        2.5
    } else {
        (raw_max * 1.1 * 2.0).ceil() / 2.0
    };

    let path_ca = generate_svg_path(window_samples, min_t, time_span, |s| {
        get_y_conc_with_max(normalize_conc(s.ca), dynamic_max_conc)
    });
    let path_cb = generate_svg_path(window_samples, min_t, time_span, |s| {
        get_y_conc_with_max(normalize_conc(s.cb), dynamic_max_conc)
    });

    let path_valve = generate_svg_path(window_samples, min_t, time_span, |s| {
        get_y_valve(s.valve_cmd_pct)
    });

    let flat_time = time_span < 1e-3;
    let first_sample = &window_samples[0];
    let last_sample = &window_samples[window_samples.len() - 1];
    let start_x = if flat_time {
        PADDING_LEFT
    } else {
        get_x(first_sample.sim_time_s, min_t, time_span)
    };
    let last_x = if flat_time {
        PADDING_LEFT + PLOT_W
    } else {
        get_x(last_sample.sim_time_s, min_t, time_span)
    };
    let last_y_treal = get_y_temp(last_sample.t_real);
    let last_y_ca = get_y_conc_with_max(normalize_conc(last_sample.ca), dynamic_max_conc);
    let last_y_cb = get_y_conc_with_max(normalize_conc(last_sample.cb), dynamic_max_conc);
    let last_y_valve = get_y_valve(last_sample.valve_cmd_pct);
    let baseline_y = PADDING_TOP + PLOT_H;
    let path_valve_area =
        format!("{path_valve} L {last_x:.1} {baseline_y:.1} L {start_x:.1} {baseline_y:.1} Z");

    let current_ref = props.current.as_ref();
    let t_real_val = current_ref.map_or(330.0, |s| s.t_real);
    let t_c_val = t_real_val - 273.15;
    let ca_val = current_ref.map_or(0.25, |s| normalize_conc(s.ca));
    let cb_val = current_ref.map_or(0.75, |s| normalize_conc(s.cb));
    let valve_val = current_ref.map_or(45.0, |s| s.valve_cmd_pct);
    let sp_val = current_ref.map_or(330.0, |s| s.pid_sp);
    let ring_border_cls = if t_real_val > 345.0 {
        "border-[var(--coral)]"
    } else {
        "border-[var(--teal)]"
    };

    html! {
        <div class="w-full p-1.5 sm:p-2 select-none text-xs">
            <div class="flex overflow-x-auto snap-x snap-mandatory gap-2 no-scrollbar sm:grid sm:grid-cols-3 sm:gap-2 lg:gap-3 sm:overflow-visible">
                <div class="jf-card p-2 sm:p-2.5 xl:p-3 flex flex-col justify-between min-w-[82vw] sm:min-w-0 snap-center">
                    <div class="jf-ct !mb-1.5 !text-[10px] xl:!text-xs gap-1">
                        <span class="truncate">{ "EVOLUCIÓN TÉRMICA" }</span>
                        <div class="flex items-center gap-1 flex-shrink-0">
                            <span class="jf-tag !text-[9px] xl:!text-[9.5px] !px-1 xl:!px-1.5 tabular-nums whitespace-nowrap">{ format!("SP: {:.1} K", sp_val) }</span>
                            <small>{ "08" }</small>
                        </div>
                    </div>

                    <div class="flex items-center gap-1.5 sm:gap-2 xl:gap-3 my-0.5 sm:my-1">
                        <div class={classes!(
                            "relative", "w-11", "h-11", "xl:w-16", "xl:h-16",
                            "rounded-full", "border-2", ring_border_cls,
                            "flex", "flex-col", "items-center", "justify-center",
                            "bg-[#091018]/90", "shadow-xs", "flex-shrink-0"
                        )}>
                            <span class="font-display text-[11px] xl:text-base font-bold text-[var(--ink)] tabular-nums leading-none tracking-tight">
                                { format!("{:.1}", t_real_val) }
                            </span>
                            <span class="font-mono text-[8px] xl:text-[9px] text-[var(--teal)] font-semibold tracking-wider mt-0.5">{ "K" }</span>
                            <span class="hidden xl:block font-mono text-[9px] text-[var(--mid)] font-medium tabular-nums">{ format!("{:.1} °C", t_c_val) }</span>
                        </div>

                        <div class="flex-1 min-w-0 overflow-hidden">
                            <svg viewBox={format!("0 0 {WIDTH} {HEIGHT}")} class="w-full h-14 sm:h-16 xl:h-18 overflow-visible">
                                <line x1={PADDING_LEFT.to_string()} y1={get_y_temp(300.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_temp(300.0).to_string()} stroke="#1c3038" stroke-dasharray="3 3" />
                                <line x1={PADDING_LEFT.to_string()} y1={get_y_temp(325.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_temp(325.0).to_string()} stroke="#1c3038" stroke-dasharray="3 3" />
                                <line x1={PADDING_LEFT.to_string()} y1={get_y_temp(350.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_temp(350.0).to_string()} stroke="#1c3038" stroke-dasharray="3 3" />

                                <path d={path_tj} fill="none" stroke="#46c9bf" stroke-width="1.8" opacity="0.95" />
                                <path d={path_tsp} fill="none" stroke="#e8f4f3" stroke-width="1.6" stroke-dasharray="4 3" opacity="0.7" />
                                <path d={path_tmed} fill="none" stroke="#8ab0b3" stroke-width="1.3" stroke-dasharray="2 2" opacity="0.85" />
                                <path d={path_treal} fill="none" stroke="#38bdf8" stroke-width="2.5" />
                                <circle cx={format!("{last_x:.1}")} cy={format!("{last_y_treal:.1}")} r="4.5" fill="#38bdf8" stroke="#080d14" stroke-width="1.5" />
                            </svg>
                        </div>
                    </div>

                    <div class="flex items-center justify-between gap-1 text-[9.5px] sm:text-[10px] font-mono font-semibold text-[var(--ink)] pt-1 sm:pt-1.5 border-t border-[var(--line)] tabular-nums">
                        <span class="flex items-center gap-1 truncate">
                            <span class="w-2 h-2 rounded-full bg-[#38bdf8] flex-shrink-0" />
                            <span class="xl:hidden">{ format!("T: {:.1} K", t_real_val) }</span>
                            <span class="hidden xl:inline">{ format!("Temp. Reactor: {:.1} K", t_real_val) }</span>
                        </span>
                        <span class="flex items-center gap-1 truncate text-[var(--mid)]">
                            <span class="w-2 h-2 rounded-full bg-[#46c9bf] flex-shrink-0" />
                            <span class="xl:hidden">{ format!("Tj: {:.1} K", current_ref.map_or(295.0, |s| s.tj)) }</span>
                            <span class="hidden xl:inline">{ format!("Temp. Camisa: {:.1} K", current_ref.map_or(295.0, |s| s.tj)) }</span>
                        </span>
                    </div>
                </div>

                <div class="jf-card p-2 sm:p-2.5 xl:p-3 flex flex-col justify-between min-w-[82vw] sm:min-w-0 snap-center">
                    <div class="jf-ct !mb-1.5 !text-[10px] xl:!text-xs gap-1">
                        <span class="truncate">{ "CONCENTRACIÓN DE ESPECIES" }</span>
                        <div class="flex items-center gap-1 flex-shrink-0">
                            <span class="jf-tag hot !text-[9px] xl:!text-[9.5px] !px-1 xl:!px-1.5 tabular-nums whitespace-nowrap">
                                { format!("CA: {:.2} M", ca_val) }
                            </span>
                            <small>{ "09" }</small>
                        </div>
                    </div>

                    <div class="my-0.5 sm:my-1">
                        <svg viewBox={format!("0 0 {WIDTH} {HEIGHT}")} class="w-full h-14 sm:h-16 xl:h-20 overflow-visible">
                            <line x1={PADDING_LEFT.to_string()} y1={get_y_conc_with_max(dynamic_max_conc * 0.5, dynamic_max_conc).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_conc_with_max(dynamic_max_conc * 0.5, dynamic_max_conc).to_string()} stroke="#1c3038" stroke-dasharray="3 3" />
                            <line x1={PADDING_LEFT.to_string()} y1={get_y_conc_with_max(dynamic_max_conc, dynamic_max_conc).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_conc_with_max(dynamic_max_conc, dynamic_max_conc).to_string()} stroke="#1c3038" stroke-dasharray="3 3" />
                            <text x={(PADDING_LEFT - 5.0).to_string()} y={(PADDING_TOP + 6.0).to_string()} text-anchor="end" fill="#8ab0b3" font-size="11.5" font-weight="600">{ format!("{dynamic_max_conc:.1}") }</text>
                            <text x={(PADDING_LEFT - 5.0).to_string()} y={(get_y_conc_with_max(dynamic_max_conc * 0.5, dynamic_max_conc) + 4.0).to_string()} text-anchor="end" fill="#8ab0b3" font-size="11.5" font-weight="600">{ format!("{:.1}", dynamic_max_conc * 0.5) }</text>
                            <text x={(PADDING_LEFT - 5.0).to_string()} y={(PADDING_TOP + PLOT_H).to_string()} text-anchor="end" fill="#8ab0b3" font-size="11.5" font-weight="600">{ "0.0" }</text>

                            <path d={path_ca} fill="none" stroke="#2dd4bf" stroke-width="2.4" />
                            <path d={path_cb} fill="none" stroke="#60a5fa" stroke-width="2.0" stroke-dasharray="4 2" />
                            <circle cx={format!("{last_x:.1}")} cy={format!("{last_y_ca:.1}")} r="4.2" fill="#2dd4bf" stroke="#080d14" stroke-width="1.5" />
                            <circle cx={format!("{last_x:.1}")} cy={format!("{last_y_cb:.1}")} r="4.0" fill="#60a5fa" stroke="#080d14" stroke-width="1.5" />
                        </svg>
                    </div>

                    <div class="flex items-center justify-between gap-1 text-[9.5px] sm:text-[10px] font-mono font-semibold text-[var(--ink)] pt-1 sm:pt-1.5 border-t border-[var(--line)] tabular-nums">
                        <span class="flex items-center gap-1 truncate">
                            <span class="w-2 h-2 rounded-full bg-[#2dd4bf] flex-shrink-0" />
                            <span class="xl:hidden">{ format!("CA: {:.2} M", ca_val) }</span>
                            <span class="hidden xl:inline">{ format!("Conc. A: {:.3} M", ca_val) }</span>
                        </span>
                        <span class="flex items-center gap-1 truncate text-[var(--mid)]">
                            <span class="w-2 h-2 rounded-full bg-[#60a5fa] flex-shrink-0" />
                            <span class="xl:hidden">{ format!("CB: {:.2} M", cb_val) }</span>
                            <span class="hidden xl:inline">{ format!("Conc. B: {:.3} M", cb_val) }</span>
                        </span>
                    </div>
                </div>

                <div class="jf-card p-2 sm:p-2.5 xl:p-3 flex flex-col justify-between min-w-[82vw] sm:min-w-0 snap-center">
                    <div class="jf-ct !mb-1.5 !text-[10px] xl:!text-xs gap-1">
                        <span class="truncate">{ "APERTURA DE VÁLVULA" }</span>
                        <div class="flex items-center gap-1 flex-shrink-0">
                            <span class="jf-dot" />
                            <small>{ "10" }</small>
                        </div>
                    </div>

                    <div class="flex items-center gap-1.5 sm:gap-2.5 xl:gap-4 my-0.5 sm:my-1">
                        <div class="flex flex-col justify-center flex-shrink-0">
                            <span class="font-display text-lg sm:text-xl xl:text-3xl font-bold text-[var(--ink)] tabular-nums leading-none tracking-tight">
                                { format!("{:.0}%", valve_val) }
                            </span>
                            <span class="jf-tiny !text-[8.5px] xl:!text-[9.5px] !text-[var(--teal)] mt-0.5 sm:mt-1 font-semibold">
                                { "APERTURA" }
                            </span>
                            <span class="hidden xl:inline jf-tiny mt-0.5">
                                { "LAZO EN VIVO" }
                            </span>
                        </div>

                        <div class="flex-1 min-w-0 overflow-hidden">
                            <svg viewBox={format!("0 0 {WIDTH} {HEIGHT}")} class="w-full h-14 sm:h-16 xl:h-18 overflow-visible">
                                <line x1={PADDING_LEFT.to_string()} y1={get_y_valve(25.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_valve(25.0).to_string()} stroke="#1c3038" stroke-dasharray="3 3" />
                                <line x1={PADDING_LEFT.to_string()} y1={get_y_valve(50.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_valve(50.0).to_string()} stroke="#1c3038" stroke-dasharray="3 3" />
                                <line x1={PADDING_LEFT.to_string()} y1={get_y_valve(75.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_valve(75.0).to_string()} stroke="#1c3038" stroke-dasharray="3 3" />

                                <path d={path_valve_area} fill="rgba(18, 184, 162, 0.16)" stroke="none" />
                                <path d={path_valve} fill="none" stroke="#46c9bf" stroke-width="2.2" />
                                <circle cx={format!("{last_x:.1}")} cy={format!("{last_y_valve:.1}")} r="4.2" fill="#12b8a2" stroke="#080d14" stroke-width="1.5" />
                            </svg>
                        </div>
                    </div>

                    <div class="flex items-center justify-between gap-1 text-[9.5px] sm:text-[10px] font-mono font-semibold pt-1 sm:pt-1.5 border-t border-[var(--line)] tabular-nums">
                        <span class="text-[var(--teal)] truncate">
                            { format!("Comando: {:.1}%", valve_val) }
                        </span>
                        <span class="jf-tiny whitespace-nowrap">
                            <span class="xl:hidden">{ "0-100%" }</span>
                            <span class="hidden xl:inline">{ "0 - 100% Escala" }</span>
                        </span>
                    </div>
                </div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(t: f64, t_real: f64, ca: f64, v: f64) -> TelemetrySample {
        TelemetrySample {
            seq_id: 1,
            epoch: 1,
            sim_time_s: t,
            ca,
            cb: 0.5,
            t_real,
            t_measured: t_real,
            tj: 295.0,
            valve_cmd_pct: v,
            pid_sp: 320.0,
            stiffness_warning: false,
            batch_phase: None,
            axial_ca: None,
            axial_t: None,
        }
    }

    #[test]
    fn test_scale_get_x_bounds() {
        let x_min = get_x(0.0, 0.0, 10.0);
        let x_max = get_x(10.0, 0.0, 10.0);
        assert!((x_min - PADDING_LEFT).abs() < 1e-6);
        assert!((x_max - (WIDTH - PADDING_RIGHT)).abs() < 1e-6);
    }

    #[test]
    fn test_scale_get_y_temp_clamping() {
        let y_280 = get_y_temp(280.0);
        let y_365 = get_y_temp(365.0);
        let y_low_clamp = get_y_temp(200.0); // clamped to 280
        let y_high_clamp = get_y_temp(500.0); // clamped to 365

        // Invertido: 280 K es abajo (y mayor), 365 K es arriba (y menor)
        assert!(y_280 > y_365);
        assert_eq!(y_low_clamp, y_280);
        assert_eq!(y_high_clamp, y_365);
    }

    #[test]
    fn test_generate_svg_path_format() {
        let samples = vec![sample(0.0, 310.0, 1.0, 50.0), sample(1.0, 320.0, 0.9, 60.0)];
        let path = generate_svg_path(&samples, 0.0, 1.0, |s| get_y_temp(s.t_real));

        assert!(path.starts_with("M "));
        assert!(path.contains(" L "));
    }
}
