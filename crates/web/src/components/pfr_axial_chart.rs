use std::fmt::Write as _;
use yew::prelude::*;

pub const CHART_WIDTH: f64 = 1200.0;
pub const CHART_HEIGHT: f64 = 135.0;
pub const PAD_TOP: f64 = 20.0;
pub const PAD_RIGHT: f64 = 28.0;
pub const PAD_BOTTOM: f64 = 24.0;
pub const PAD_LEFT: f64 = 52.0;
pub const PLOT_W: f64 = CHART_WIDTH - PAD_LEFT - PAD_RIGHT;
pub const PLOT_H: f64 = CHART_HEIGHT - PAD_TOP - PAD_BOTTOM;

pub const DEFAULT_T_MIN: f64 = 290.0;
pub const DEFAULT_T_MAX: f64 = 365.0;
pub const HOT_SPOT_HEADROOM_K: f64 = 15.0;

/// Calcula un rango de escala vertical dinámico, estable y redondeado a múltiplos de 10 K.
/// Garantiza un margen superior (headroom) de al menos 15 K sobre el pico térmico
/// para que el punto caliente (hot spot) y su indicador nunca desborden el cuadrante.
pub fn calculate_temp_scale(axial_t: &[f64]) -> (f64, f64) {
    let mut min_t = f64::INFINITY;
    let mut max_t = f64::NEG_INFINITY;
    for &t in axial_t {
        if t.is_finite() {
            if t < min_t {
                min_t = t;
            }
            if t > max_t {
                max_t = t;
            }
        }
    }

    if min_t.is_infinite() || max_t.is_infinite() {
        return (DEFAULT_T_MIN, DEFAULT_T_MAX);
    }

    // Límite inferior: por defecto 290 K, expandible hacia abajo si desciende.
    let t_min_display = if min_t < DEFAULT_T_MIN {
        ((min_t - 5.0) / 10.0).floor() * 10.0
    } else {
        DEFAULT_T_MIN
    };

    // Límite superior: por defecto al menos 365 K (redondeado a 370 K).
    // Si la temperatura máxima se eleva, expande dinámicamente con margen de seguridad.
    let target_max = (max_t + HOT_SPOT_HEADROOM_K).max(DEFAULT_T_MAX);
    let t_max_display = ((target_max / 10.0).ceil() * 10.0).max(t_min_display + 20.0);

    (t_min_display, t_max_display)
}

/// Mapea linealmente el índice axial $i$ al eje X del cuadrante del SVG.
#[inline]
pub fn get_x(i: usize, n: usize) -> f64 {
    if n <= 1 {
        PAD_LEFT
    } else {
        PAD_LEFT + (i as f64 / (n - 1) as f64) * PLOT_W
    }
}

/// Mapea linealmente una temperatura $T$ en Kelvin al eje Y del cuadrante del SVG.
/// Aplica clamping estricto entre $[t_{\min}, t_{\max}]$ garantizando que ningún punto
/// ni vértice de trazado se salga de $[PAD\_TOP, PAD\_TOP + PLOT\_H]$.
#[inline]
pub fn get_y_t(t: f64, t_min: f64, t_max: f64) -> f64 {
    let span = (t_max - t_min).max(1.0);
    let clamped = t.clamp(t_min, t_max);
    PAD_TOP + PLOT_H - ((clamped - t_min) / span) * PLOT_H
}

/// Construye la cadena SVG de comandos para el perfil axial de temperatura.
pub fn generate_axial_path(axial_t: &[f64], t_min: f64, t_max: f64) -> String {
    let n = axial_t.len();
    if n == 0 {
        return String::new();
    }
    let mut path = String::with_capacity(n * 24);
    for (i, &t) in axial_t.iter().enumerate() {
        let cmd = if i == 0 { 'M' } else { 'L' };
        let x = get_x(i, n);
        let y = get_y_t(t, t_min, t_max);
        let _ = write!(path, "{cmd} {x:.2} {y:.2} ");
    }
    path
}

#[derive(Properties, PartialEq, Clone)]
pub struct PfrAxialChartProps {
    #[prop_or_default]
    pub axial_ca: Vec<f64>,
    #[prop_or_default]
    pub axial_t: Vec<f64>,
}

#[function_component(PfrAxialChart)]
pub fn pfr_axial_chart(props: &PfrAxialChartProps) -> Html {
    let default_t = vec![310.0; 20];
    let axial_t = if props.axial_t.is_empty() {
        &default_t
    } else {
        &props.axial_t
    };

    let n = axial_t.len().max(2);
    let denom = (n - 1) as f64;

    let (t_min_scale, t_max_scale) = calculate_temp_scale(axial_t);
    let t_mid_scale = (t_min_scale + t_max_scale) / 2.0;

    let mut max_t = f64::NEG_INFINITY;
    let mut hot_spot_idx = 0_usize;
    for (i, &t) in axial_t.iter().enumerate() {
        if t > max_t {
            max_t = t;
            hot_spot_idx = i;
        }
    }

    let path_t = generate_axial_path(axial_t, t_min_scale, t_max_scale);

    let z_hot_spot = hot_spot_idx as f64 / denom;
    let raw_ca_out = props.axial_ca.last().copied().unwrap_or(0.0);
    let ca_out_molar = if raw_ca_out > 10.0 {
        raw_ca_out / 1000.0
    } else {
        raw_ca_out
    };

    // Coordenadas seguras del Hot Spot dentro del cuadrante
    let hot_x = get_x(hot_spot_idx, n);
    let hot_y_pt = get_y_t(max_t, t_min_scale, t_max_scale);

    // Si el punto está muy próximo al techo del cuadrante, colocamos el texto abajo del punto
    let hot_label_y = if hot_y_pt - 8.0 < PAD_TOP + 4.0 {
        (hot_y_pt + 14.0).min(PAD_TOP + PLOT_H - 4.0)
    } else {
        hot_y_pt - 8.0
    };

    // Ajuste horizontal del texto para no cortar los bordes izquierdo o derecho del cuadrante
    let (text_anchor, hot_label_x) = if hot_x < PAD_LEFT + 55.0 {
        ("start", (hot_x + 6.0).max(PAD_LEFT + 4.0))
    } else if hot_x > PAD_LEFT + PLOT_W - 55.0 {
        ("end", (hot_x - 6.0).min(PAD_LEFT + PLOT_W - 4.0))
    } else {
        ("middle", hot_x)
    };

    // Indicador si la escala debió auto-expandirse por elevación térmica
    let is_scale_expanded = t_max_scale > DEFAULT_T_MAX + 5.0;

    html! {
        <div class="opsmaster-card rounded-xl sm:rounded-2xl p-2 sm:p-3 mx-1.5 sm:mx-2 mb-1.5 sm:mb-2 select-none flex flex-col">
            <div class="flex flex-wrap items-center justify-between gap-1 text-xs mb-1 sm:mb-2 px-0.5 sm:px-1">
                <div class="flex flex-wrap items-center gap-1.5 sm:gap-2.5 min-w-0">
                    <span class="font-extrabold text-[11px] sm:text-[12px] text-white tracking-wide truncate">
                        { format!("Perfil Axial PFR (20 Celdas) · Hot Spot en z = {:.2} L", z_hot_spot) }
                    </span>
                    {
                        if is_scale_expanded {
                            html! {
                                <span class="text-[9.5px] sm:text-[10px] px-2 sm:px-2.5 py-0.5 rounded-full bg-amber-500/20 text-amber-300 border border-amber-500/40 font-bold tabular-nums">
                                    { format!("Escala adaptada: {:.0} K", t_max_scale) }
                                </span>
                            }
                        } else {
                            html! {}
                        }
                    }
                </div>
                <div class="flex flex-wrap gap-2 sm:gap-4 text-[10.5px] sm:text-[11.5px] tabular-nums">
                    <span class="text-rose-400 font-extrabold flex items-center gap-1.5">
                        <span class="inline-block w-2 h-2 rounded-full bg-rose-500 animate-pulse" />
                        { format!("T(z) Pico: {:.1} K", max_t) }
                    </span>
                    <span class="text-white font-extrabold">
                        { format!("Conc. A (Salida): {:.3} M", ca_out_molar) }
                    </span>
                </div>
            </div>

            <div class="w-full">
                <svg
                    viewBox={format!("0 0 {CHART_WIDTH} {CHART_HEIGHT}")}
                    preserveAspectRatio="none"
                    class="w-full h-20 sm:h-24 xl:h-28 block overflow-visible"
                >
                    <defs>
                        <linearGradient id="pfr-temp-grad" x1="0" y1="0" x2="0" y2="1">
                            <stop offset="0%" stop-color="#f59e0b" stop-opacity="0.32" />
                            <stop offset="100%" stop-color="#f59e0b" stop-opacity="0.03" />
                        </linearGradient>
                    </defs>

                    <rect
                        x={format!("{:.1}", PAD_LEFT)}
                        y={format!("{:.1}", PAD_TOP)}
                        width={format!("{:.1}", PLOT_W)}
                        height={format!("{:.1}", PLOT_H)}
                        fill="#0b0f19"
                        fill-opacity="0.65"
                        stroke="rgba(255,255,255,0.20)"
                        stroke-width="1.2"
                        rx="4"
                    />

                    <line
                        x1={format!("{:.1}", PAD_LEFT)}
                        y1={format!("{:.1}", get_y_t(t_mid_scale, t_min_scale, t_max_scale))}
                        x2={format!("{:.1}", PAD_LEFT + PLOT_W)}
                        y2={format!("{:.1}", get_y_t(t_mid_scale, t_min_scale, t_max_scale))}
                        stroke="rgba(255,255,255,0.16)"
                        stroke-dasharray="4 4"
                        stroke-width="1.0"
                    />

                    <text
                        x={format!("{:.1}", PAD_LEFT - 8.0)}
                        y={format!("{:.1}", PAD_TOP + 6.0)}
                        text-anchor="end"
                        fill="#ffffff"
                        font-size="11.5"
                        font-weight="700"
                    >
                        { format!("{:.0} K", t_max_scale) }
                    </text>
                    <text
                        x={format!("{:.1}", PAD_LEFT - 8.0)}
                        y={format!("{:.1}", get_y_t(t_mid_scale, t_min_scale, t_max_scale) + 4.0)}
                        text-anchor="end"
                        fill="#ffffff"
                        font-size="11.5"
                        font-weight="700"
                    >
                        { format!("{:.0} K", t_mid_scale) }
                    </text>
                    <text
                        x={format!("{:.1}", PAD_LEFT - 8.0)}
                        y={format!("{:.1}", PAD_TOP + PLOT_H)}
                        text-anchor="end"
                        fill="#ffffff"
                        font-size="11.5"
                        font-weight="700"
                    >
                        { format!("{:.0} K", t_min_scale) }
                    </text>

                    <text
                        x={format!("{:.1}", PAD_LEFT)}
                        y={format!("{:.1}", PAD_TOP + PLOT_H + 17.0)}
                        text-anchor="start"
                        fill="#ffffff"
                        font-size="11.5"
                        font-weight="700"
                    >
                        { "z = 0.0 L (Entrada)" }
                    </text>
                    <text
                        x={format!("{:.1}", PAD_LEFT + PLOT_W / 2.0)}
                        y={format!("{:.1}", PAD_TOP + PLOT_H + 17.0)}
                        text-anchor="middle"
                        fill="#ffffff"
                        font-size="11.5"
                        font-weight="700"
                    >
                        { "z = 0.5 L (Centro)" }
                    </text>
                    <text
                        x={format!("{:.1}", PAD_LEFT + PLOT_W)}
                        y={format!("{:.1}", PAD_TOP + PLOT_H + 17.0)}
                        text-anchor="end"
                        fill="#ffffff"
                        font-size="11.5"
                        font-weight="700"
                    >
                        { "z = 1.0 L (Salida)" }
                    </text>

                    {
                        if !axial_t.is_empty() {
                            let area_path = format!(
                                "{} L {:.2} {:.2} L {:.2} {:.2} Z",
                                path_t,
                                PAD_LEFT + PLOT_W,
                                PAD_TOP + PLOT_H,
                                PAD_LEFT,
                                PAD_TOP + PLOT_H
                            );
                            html! {
                                <path d={area_path} fill="url(#pfr-temp-grad)" />
                            }
                        } else {
                            html! {}
                        }
                    }

                    <path d={path_t} fill="none" stroke="#f59e0b" stroke-width="2.6" />

                    <line
                        x1={format!("{:.2}", hot_x)}
                        y1={format!("{:.2}", hot_y_pt)}
                        x2={format!("{:.2}", hot_x)}
                        y2={format!("{:.2}", PAD_TOP + PLOT_H)}
                        stroke="#f43f5e"
                        stroke-dasharray="3 3"
                        stroke-width="1.5"
                        opacity="0.85"
                    />

                    { for axial_t.iter().enumerate().map(|(i, &t)| {
                        let is_hot = i == hot_spot_idx;
                        html! {
                            <circle
                                key={i}
                                cx={format!("{:.2}", get_x(i, n))}
                                cy={format!("{:.2}", get_y_t(t, t_min_scale, t_max_scale))}
                                r={if is_hot { "5.5" } else { "2.8" }}
                                fill={if is_hot { "#f43f5e" } else { "#f59e0b" }}
                                stroke={if is_hot { "#ffffff" } else { "none" }}
                                stroke-width="1.8"
                            />
                        }
                    }) }

                    <circle
                        cx={format!("{:.2}", hot_x)}
                        cy={format!("{:.2}", hot_y_pt)}
                        r="10.0"
                        fill="#f43f5e"
                        fill-opacity="0.28"
                    />

                    <text
                        x={format!("{:.2}", hot_label_x)}
                        y={format!("{:.2}", hot_label_y)}
                        text-anchor={text_anchor}
                        fill="#ffffff"
                        font-size="12"
                        font-weight="800"
                    >
                        { format!("HOT SPOT ({:.1} K)", max_t) }
                    </text>
                </svg>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_temp_scale_default_range() {
        let normal_profile = vec![300.0, 310.0, 320.0, 315.0];
        let (t_min, t_max) = calculate_temp_scale(&normal_profile);
        assert_eq!(t_min, DEFAULT_T_MIN);
        // max_t = 320, 320 + 15 = 335 <= 365 -> redondeado a múltiplo de 10 = 370 K
        assert_eq!(t_max, 370.0);
    }

    #[test]
    fn test_calculate_temp_scale_dynamic_elevation_hot_spot() {
        // Hot spot elevado a 400 K (muy por encima del cuadrante anterior de 365 K)
        let hot_profile = vec![310.0, 350.0, 400.0, 380.0];
        let (t_min, t_max) = calculate_temp_scale(&hot_profile);
        assert_eq!(t_min, DEFAULT_T_MIN);
        // target = 400 + 15 = 415 -> redondeado a 420 K
        assert_eq!(t_max, 420.0);

        // Verificamos que el hot spot a 400 K quede con headroom debajo de t_max
        let y_hot = get_y_t(400.0, t_min, t_max);
        assert!(
            y_hot > PAD_TOP,
            "y_hot ({y_hot}) debe ser mayor que PAD_TOP ({PAD_TOP})"
        );
        assert!(
            y_hot < PAD_TOP + PLOT_H,
            "y_hot ({y_hot}) debe estar dentro de la altura del cuadrante"
        );
    }

    #[test]
    fn test_calculate_temp_scale_extreme_runaway() {
        // Hot spot extremo a 500 K
        let extreme_profile = vec![300.0, 400.0, 500.0, 450.0];
        let (t_min, t_max) = calculate_temp_scale(&extreme_profile);
        assert_eq!(t_min, DEFAULT_T_MIN);
        assert_eq!(t_max, 520.0);

        let y_hot = get_y_t(500.0, t_min, t_max);
        assert!(y_hot >= PAD_TOP);
        assert!(y_hot <= PAD_TOP + PLOT_H);
    }

    #[test]
    fn test_calculate_temp_scale_low_temperature() {
        // Enfriamiento por debajo de 290 K (ej. 270 K)
        let cold_profile = vec![270.0, 275.0, 280.0];
        let (t_min, t_max) = calculate_temp_scale(&cold_profile);
        assert!(t_min <= 265.0);
        assert!(t_max >= DEFAULT_T_MAX);
    }

    #[test]
    fn test_get_y_t_strict_bounds_clamping() {
        let t_min = 290.0;
        let t_max = 370.0;

        let y_bottom = get_y_t(290.0, t_min, t_max);
        assert!((y_bottom - (PAD_TOP + PLOT_H)).abs() < 1e-6);

        let y_top = get_y_t(370.0, t_min, t_max);
        assert!((y_top - PAD_TOP).abs() < 1e-6);

        // Clamping estricto en casos anómalos o fuera de escala
        let y_overflow = get_y_t(999.0, t_min, t_max);
        assert_eq!(y_overflow, PAD_TOP);

        let y_underflow = get_y_t(-50.0, t_min, t_max);
        assert_eq!(y_underflow, PAD_TOP + PLOT_H);
    }

    #[test]
    fn test_get_x_bounds() {
        let x_0 = get_x(0, 20);
        let x_last = get_x(19, 20);
        assert!((x_0 - PAD_LEFT).abs() < 1e-6);
        assert!((x_last - (PAD_LEFT + PLOT_W)).abs() < 1e-6);

        // Caso degenerado con n = 1
        let x_single = get_x(0, 1);
        assert_eq!(x_single, PAD_LEFT);
    }

    #[test]
    fn test_generate_axial_path_format() {
        let profile = vec![300.0, 320.0, 310.0];
        let path = generate_axial_path(&profile, 290.0, 370.0);
        assert!(path.starts_with("M "));
        assert!(path.contains(" L "));
    }
}
