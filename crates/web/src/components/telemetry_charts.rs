//! Componente de gráficos de telemetría en tiempo real (5 Hz).

use common::protocol::dto::TelemetrySample;
use std::fmt::Write as _;
use yew::prelude::*;

const WIDTH: f64 = 800.0;
const HEIGHT: f64 = 125.0;
const PADDING_TOP: f64 = 10.0;
const PADDING_RIGHT: f64 = 15.0;
const PADDING_BOTTOM: f64 = 18.0;
const PADDING_LEFT: f64 = 40.0;
const PLOT_W: f64 = WIDTH - PADDING_LEFT - PADDING_RIGHT; // 745.0
const PLOT_H: f64 = HEIGHT - PADDING_TOP - PADDING_BOTTOM; // 97.0

const MIN_TEMP: f64 = 280.0;
const MAX_TEMP: f64 = 365.0;

const MIN_CONC: f64 = 0.0;
const MAX_CONC: f64 = 1.2;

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
fn normalize_conc(val: f64) -> f64 {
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
            <div class="h-44 flex items-center justify-center text-xs text-[var(--muted)] border-t border-[var(--line)]">
                { "Recopilando telemetría en tiempo real (5 Hz)..." }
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

    // Trazados Pista 1: Temperatura
    let path_tj = generate_svg_path(window_samples, min_t, time_span, |s| get_y_temp(s.tj));
    let path_tsp = generate_svg_path(window_samples, min_t, time_span, |s| get_y_temp(s.pid_sp));
    let path_tmed = generate_svg_path(window_samples, min_t, time_span, |s| {
        get_y_temp(s.t_measured)
    });
    let path_treal = generate_svg_path(window_samples, min_t, time_span, |s| get_y_temp(s.t_real));

    // Trazados Pista 2: Concentración
    let path_ca = generate_svg_path(window_samples, min_t, time_span, |s| {
        get_y_conc(normalize_conc(s.ca))
    });
    let path_cb = generate_svg_path(window_samples, min_t, time_span, |s| {
        get_y_conc(normalize_conc(s.cb))
    });

    // Trazados Pista 3: Válvula PID
    let path_valve = generate_svg_path(window_samples, min_t, time_span, |s| {
        get_y_valve(s.valve_cmd_pct)
    });

    let current_ref = props.current.as_ref();

    html! {
        <div class="w-full bg-[var(--panel)] p-2.5 flex flex-col gap-1.5 select-none text-xs">
            <div class="flex items-center justify-between text-[11px] font-semibold px-1">
                <span class="text-[var(--ink)] tracking-wider uppercase">
                    { "Telemetría en Vivo (5 Hz)" }
                </span>
                <div class="flex items-center gap-3 text-[10.5px] text-[var(--muted)]">
                    <span class="flex items-center gap-1.5">
                        <span class="w-2.5 h-0.5 bg-[#10b981] inline-block" />
                        { format!("T_real ({:.1} K)", current_ref.map_or(0.0, |s| s.t_real)) }
                    </span>
                    <span class="flex items-center gap-1.5">
                        <span class="w-2.5 h-0.5 bg-[#f59e0b] border-t border-dashed inline-block" />
                        { format!("SP ({:.1} K)", current_ref.map_or(0.0, |s| s.pid_sp)) }
                    </span>
                    <span class="flex items-center gap-1.5">
                        <span class="w-2.5 h-0.5 bg-[#38bdf8] inline-block" />
                        { format!("T_j ({:.1} K)", current_ref.map_or(0.0, |s| s.tj)) }
                    </span>
                    <span class="flex items-center gap-1.5">
                        <span class="w-2.5 h-0.5 bg-[#ec4899] inline-block" />
                        { format!("C_A ({:.2} M)", current_ref.map_or(0.0, |s| normalize_conc(s.ca))) }
                    </span>
                    <span class="flex items-center gap-1.5">
                        <span class="w-2.5 h-0.5 bg-[#a855f7] inline-block" />
                        { format!("Válvula ({:.1}%)", current_ref.map_or(0.0, |s| s.valve_cmd_pct)) }
                    </span>
                </div>
            </div>

            <div class="grid grid-cols-1 md:grid-cols-3 gap-2">
                <div class="bg-[var(--chip)] border border-[var(--line)] rounded-lg p-1.5">
                    <div class="text-[9.5px] font-medium text-[var(--muted)] px-1 mb-0.5 flex justify-between">
                        <span>{ "Pista 1: Temperatura (K)" }</span>
                        <span>{ "280 - 365 K" }</span>
                    </div>
                    <svg viewBox={format!("0 0 {WIDTH} {HEIGHT}")} class="w-full h-20 overflow-visible" style="height: 75px; min-height: 75px;">
                        <line x1={PADDING_LEFT.to_string()} y1={get_y_temp(300.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_temp(300.0).to_string()} stroke="#2b3140" stroke-dasharray="3 3" />
                        <line x1={PADDING_LEFT.to_string()} y1={get_y_temp(325.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_temp(325.0).to_string()} stroke="#2b3140" stroke-dasharray="3 3" />
                        <line x1={PADDING_LEFT.to_string()} y1={get_y_temp(350.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_temp(350.0).to_string()} stroke="#2b3140" stroke-dasharray="3 3" />

                        <path d={path_tj} fill="none" stroke="#38bdf8" stroke-width="1.6" opacity="0.85" />
                        <path d={path_tsp} fill="none" stroke="#f59e0b" stroke-width="1.8" stroke-dasharray="4 3" />
                        <path d={path_tmed} fill="none" stroke="#94a3b8" stroke-width="1.2" stroke-dasharray="2 2" />
                        <path d={path_treal} fill="none" stroke="#10b981" stroke-width="2.2" />
                    </svg>
                </div>

                <div class="bg-[var(--chip)] border border-[var(--line)] rounded-lg p-1.5">
                    <div class="text-[9.5px] font-medium text-[var(--muted)] px-1 mb-0.5 flex justify-between">
                        <span>{ "Pista 2: Especies C_A & C_B" }</span>
                        <span>{ "0 - 1.2 mol/L" }</span>
                    </div>
                    <svg viewBox={format!("0 0 {WIDTH} {HEIGHT}")} class="w-full h-20 overflow-visible" style="height: 75px; min-height: 75px;">
                        <line x1={PADDING_LEFT.to_string()} y1={get_y_conc(0.5).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_conc(0.5).to_string()} stroke="#2b3140" stroke-dasharray="3 3" />
                        <line x1={PADDING_LEFT.to_string()} y1={get_y_conc(1.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_conc(1.0).to_string()} stroke="#2b3140" stroke-dasharray="3 3" />

                        <path d={path_ca} fill="none" stroke="#ec4899" stroke-width="2.0" />
                        <path d={path_cb} fill="none" stroke="#06b6d4" stroke-width="1.8" stroke-dasharray="3 2" />
                    </svg>
                </div>

                <div class="bg-[var(--chip)] border border-[var(--line)] rounded-lg p-1.5">
                    <div class="text-[9.5px] font-medium text-[var(--muted)] px-1 mb-0.5 flex justify-between">
                        <span>{ "Pista 3: Apertura Válvula PID" }</span>
                        <span>{ "0 - 100%" }</span>
                    </div>
                    <svg viewBox={format!("0 0 {WIDTH} {HEIGHT}")} class="w-full h-20 overflow-visible" style="height: 75px; min-height: 75px;">
                        <line x1={PADDING_LEFT.to_string()} y1={get_y_valve(25.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_valve(25.0).to_string()} stroke="#2b3140" stroke-dasharray="3 3" />
                        <line x1={PADDING_LEFT.to_string()} y1={get_y_valve(50.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_valve(50.0).to_string()} stroke="#2b3140" stroke-dasharray="3 3" />
                        <line x1={PADDING_LEFT.to_string()} y1={get_y_valve(75.0).to_string()} x2={(WIDTH - PADDING_RIGHT).to_string()} y2={get_y_valve(75.0).to_string()} stroke="#2b3140" stroke-dasharray="3 3" />

                        <path d={path_valve} fill="none" stroke="#a855f7" stroke-width="2.0" />
                    </svg>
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
