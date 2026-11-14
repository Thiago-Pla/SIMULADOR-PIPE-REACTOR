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
    let clamped = c.clamp(MIN_CONC, MAX_CONC);
    PADDING_TOP + PLOT_H - ((clamped - MIN_CONC) / (MAX_CONC - MIN_CONC)) * PLOT_H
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
            <div class="h-24 sm:h-28 flex items-center justify-center text-xs text-white font-semibold border-t border-[var(--line)]">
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

    let path_ca = generate_svg_path(window_samples, min_t, time_span, |s| {
        get_y_conc(normalize_conc(s.ca))
    });
    let path_cb = generate_svg_path(window_samples, min_t, time_span, |s| {
        get_y_conc(normalize_conc(s.cb))
    });

    let path_valve = generate_svg_path(window_samples, min_t, time_span, |s| {
        get_y_valve(s.valve_cmd_pct)
    });

    let current_ref = props.current.as_ref();
    let t_real_val = current_ref.map_or(330.0, |s| s.t_real);
    let t_c_val = t_real_val - 273.15;
    let ca_val = current_ref.map_or(0.25, |s| normalize_conc(s.ca));
    let cb_val = current_ref.map_or(0.75, |s| normalize_conc(s.cb));
    let valve_val = current_ref.map_or(45.0, |s| s.valve_cmd_pct);
    let sp_val = current_ref.map_or(330.0, |s| s.pid_sp);

    html! {
        <div class="w-full p-1.5 sm:p-2 select-none text-xs">
            <div class="flex overflow-x-auto snap-x snap-mandatory gap-2 no-scrollbar sm:grid sm:grid-cols-3 sm:gap-2 lg:gap-3 sm:overflow-visible">
                <div class="opsmaster-card rounded-xl sm:rounded-2xl p-2 sm:p-3 flex flex-col justify-between min-w-[82vw] sm:min-w-0 snap-center">
                    <div class="flex items-center justify-between gap-1 text-[9.5px] sm:text-[10.5px] tracking-[0.1em] sm:tracking-[0.14em] uppercase font-bold text-white mb-1 sm:mb-2">
                        <span class="truncate">{ "EVOLUCIÓN TÉRMICA" }</span>
                        <span class="text-amber-300 font-extrabold tabular-nums whitespace-nowrap">{ format!("SP: {:.1} K", sp_val) }</span>
                    </div>

                    <div class="flex items-center gap-2 sm:gap-3 my-0.5 sm:my-1">
                        <div class="relative w-12 h-12 lg:w-16 lg:h-16 xl:w-20 xl:h-20 rounded-full border-2 border-emerald-400/60 flex flex-col items-center justify-center bg-[var(--bg)] shadow-[0_0_20px_rgba(16,185,129,0.2)] flex-shrink-0">
                            <span class="text-xs lg:text-base xl:text-lg font-black text-white tabular-nums leading-none tracking-tight">
                                { format!("{:.1}", t_real_val) }
                            </span>
                            <span class="text-[8px] xl:text-[9px] text-emerald-400 font-extrabold tracking-wider mt-0.5">{ "K" }</span>
                            <span class="hidden lg:block text-[8.5px] xl:text-[9.5px] text-white font-bold tabular-nums">{ format!("{:.1} °C", t_c_val) }</span>
                        </div>

                        <div class="flex-1 min-w-0 overflow-hidden">
                            <svg viewBox={format!("0 0 {WIDTH} {HEIGHT}")} class="w-full h-14 sm:h-16 xl:h-18 overflow-visible">
                                <line x1={PADDING_LEFT.to_string()} y1={get_y_temp(300.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_temp(300.0).to_string()} stroke="rgba(255,255,255,0.12)" stroke-dasharray="3 3" />
                                <line x1={PADDING_LEFT.to_string()} y1={get_y_temp(325.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_temp(325.0).to_string()} stroke="rgba(255,255,255,0.12)" stroke-dasharray="3 3" />
                                <line x1={PADDING_LEFT.to_string()} y1={get_y_temp(350.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_temp(350.0).to_string()} stroke="rgba(255,255,255,0.12)" stroke-dasharray="3 3" />

                                <path d={path_tj} fill="none" stroke="#38bdf8" stroke-width="1.8" opacity="0.9" />
                                <path d={path_tsp} fill="none" stroke="#f59e0b" stroke-width="2.0" stroke-dasharray="4 3" />
                                <path d={path_tmed} fill="none" stroke="#ffffff" stroke-width="1.3" stroke-dasharray="2 2" opacity="0.7" />
                                <path d={path_treal} fill="none" stroke="#10b981" stroke-width="2.6" />
                            </svg>
                        </div>
                    </div>

                    <div class="flex items-center justify-between gap-1 text-[9.5px] sm:text-[10.5px] font-bold text-white pt-1 sm:pt-1.5 border-t border-[var(--line)] tabular-nums">
                        <span class="flex items-center gap-1 truncate">
                            <span class="w-2 h-2 rounded-full bg-emerald-400 flex-shrink-0" />
                            <span class="xl:hidden">{ format!("T: {:.1} K", t_real_val) }</span>
                            <span class="hidden xl:inline">{ format!("Temp. Reactor: {:.1} K", t_real_val) }</span>
                        </span>
                        <span class="flex items-center gap-1 truncate">
                            <span class="w-2 h-2 rounded-full bg-sky-400 flex-shrink-0" />
                            <span class="xl:hidden">{ format!("Tj: {:.1} K", current_ref.map_or(295.0, |s| s.tj)) }</span>
                            <span class="hidden xl:inline">{ format!("Temp. Camisa: {:.1} K", current_ref.map_or(295.0, |s| s.tj)) }</span>
                        </span>
                    </div>
                </div>

                <div class="opsmaster-card rounded-xl sm:rounded-2xl p-2 sm:p-3 flex flex-col justify-between min-w-[82vw] sm:min-w-0 snap-center">
                    <div class="flex items-center justify-between gap-1 text-[9.5px] sm:text-[10.5px] tracking-[0.1em] sm:tracking-[0.14em] uppercase font-bold text-white mb-1 sm:mb-2">
                        <span class="truncate">{ "ESTABILIDAD DE ESPECIES" }</span>
                        <span class="px-2 py-0.5 rounded-full bg-pink-500/20 text-white border border-pink-400/50 font-extrabold text-[9.5px] sm:text-[10px] tabular-nums whitespace-nowrap">
                            { format!("Conc. A: {:.2} M", ca_val) }
                        </span>
                    </div>

                    <div class="my-0.5 sm:my-1">
                        <svg viewBox={format!("0 0 {WIDTH} {HEIGHT}")} class="w-full h-14 sm:h-16 xl:h-20 overflow-visible">
                            <line x1={PADDING_LEFT.to_string()} y1={get_y_conc(0.5).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_conc(0.5).to_string()} stroke="rgba(255,255,255,0.12)" stroke-dasharray="3 3" />
                            <line x1={PADDING_LEFT.to_string()} y1={get_y_conc(1.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_conc(1.0).to_string()} stroke="rgba(255,255,255,0.12)" stroke-dasharray="3 3" />

                            <path d={path_ca} fill="none" stroke="#ec4899" stroke-width="2.4" />
                            <path d={path_cb} fill="none" stroke="#06b6d4" stroke-width="2.0" stroke-dasharray="4 2" />
                        </svg>
                    </div>

                    <div class="flex items-center justify-between gap-1 text-[9.5px] sm:text-[10.5px] font-bold text-white pt-1 sm:pt-1.5 border-t border-[var(--line)] tabular-nums">
                        <span class="flex items-center gap-1 truncate">
                            <span class="w-2 h-2 rounded-full bg-pink-500 flex-shrink-0" />
                            <span class="xl:hidden">{ format!("CA: {:.2} M", ca_val) }</span>
                            <span class="hidden xl:inline">{ format!("Conc. A: {:.3} M", ca_val) }</span>
                        </span>
                        <span class="flex items-center gap-1 truncate">
                            <span class="w-2 h-2 rounded-full bg-cyan-400 flex-shrink-0" />
                            <span class="xl:hidden">{ format!("CB: {:.2} M", cb_val) }</span>
                            <span class="hidden xl:inline">{ format!("Conc. B: {:.3} M", cb_val) }</span>
                        </span>
                    </div>
                </div>

                <div class="opsmaster-card rounded-xl sm:rounded-2xl p-2 sm:p-3 flex flex-col justify-between min-w-[82vw] sm:min-w-0 snap-center">
                    <div class="flex items-center justify-between gap-1 text-[9.5px] sm:text-[10.5px] tracking-[0.1em] sm:tracking-[0.14em] uppercase font-bold text-white mb-1 sm:mb-2">
                        <span class="truncate">{ "CONTROL VÁLVULA PID" }</span>
                        <span class="w-2.5 h-2.5 rounded-full bg-purple-400 animate-pulse flex-shrink-0" />
                    </div>

                    <div class="flex items-center gap-2 sm:gap-4 my-0.5 sm:my-1">
                        <div class="flex flex-col justify-center flex-shrink-0">
                            <span class="text-xl sm:text-2xl xl:text-3xl font-black text-white tabular-nums leading-none tracking-tight">
                                { format!("{:.0}%", valve_val) }
                            </span>
                            <span class="text-[9px] sm:text-[10px] text-purple-300 font-bold tracking-wider uppercase mt-0.5 sm:mt-1">
                                { "Apertura" }
                            </span>
                            <span class="hidden lg:inline text-[9.5px] text-white font-medium mt-0.5">
                                { "Lazo en vivo" }
                            </span>
                        </div>

                        <div class="flex-1 min-w-0 overflow-hidden">
                            <svg viewBox={format!("0 0 {WIDTH} {HEIGHT}")} class="w-full h-14 sm:h-16 xl:h-18 overflow-visible">
                                <line x1={PADDING_LEFT.to_string()} y1={get_y_valve(25.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_valve(25.0).to_string()} stroke="rgba(255,255,255,0.12)" stroke-dasharray="3 3" />
                                <line x1={PADDING_LEFT.to_string()} y1={get_y_valve(50.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_valve(50.0).to_string()} stroke="rgba(255,255,255,0.12)" stroke-dasharray="3 3" />
                                <line x1={PADDING_LEFT.to_string()} y1={get_y_valve(75.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_valve(75.0).to_string()} stroke="rgba(255,255,255,0.12)" stroke-dasharray="3 3" />

                                <path d={path_valve} fill="none" stroke="#a855f7" stroke-width="2.4" />
                            </svg>
                        </div>
                    </div>

                    <div class="flex items-center justify-between gap-1 text-[9.5px] sm:text-[10.5px] font-bold text-white pt-1 sm:pt-1.5 border-t border-[var(--line)] tabular-nums">
                        <span class="text-purple-300 font-extrabold truncate">
                            { format!("Comando: {:.1}%", valve_val) }
                        </span>
                        <span class="text-[9.5px] sm:text-[10px] text-white font-semibold whitespace-nowrap">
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
