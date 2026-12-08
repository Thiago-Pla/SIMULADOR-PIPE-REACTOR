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

    let t_min_display = if min_t < DEFAULT_T_MIN {
        ((min_t - 5.0) / 10.0).floor() * 10.0
    } else {
        DEFAULT_T_MIN
    };

    let target_max = (max_t + HOT_SPOT_HEADROOM_K).max(DEFAULT_T_MAX);
    let t_max_display = ((target_max / 10.0).ceil() * 10.0).max(t_min_display + 20.0);

    (t_min_display, t_max_display)
}

#[inline]
pub fn get_x(i: usize, n: usize) -> f64 {
    if n <= 1 {
        PAD_LEFT
    } else {
        PAD_LEFT + (i as f64 / (n - 1) as f64) * PLOT_W
    }
}

#[inline]
pub fn get_y_t(t: f64, t_min: f64, t_max: f64) -> f64 {
    let span = (t_max - t_min).max(1.0);
    let clamped = t.clamp(t_min, t_max);
    PAD_TOP + PLOT_H - ((clamped - t_min) / span) * PLOT_H
}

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
    #[prop_or(false)]
    pub in_modal: bool,
}

#[derive(Properties, PartialEq, Clone)]
pub struct PfrAxialModalProps {
    pub on_close: Callback<()>,
    #[prop_or_default]
    pub axial_ca: Vec<f64>,
    #[prop_or_default]
    pub axial_t: Vec<f64>,
}

#[function_component(PfrAxialModal)]
pub fn pfr_axial_modal(props: &PfrAxialModalProps) -> Html {
    let on_close_click = {
        let cb = props.on_close.clone();
        Callback::from(move |_| cb.emit(()))
    };

    html! {
        <div
            onclick={on_close_click.clone()}
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-xs p-2 sm:p-4 select-none"
        >
            <div
                onclick={Callback::from(|e: MouseEvent| e.stop_propagation())}
                class="jf-card !bg-[#0c141d]/95 border border-[var(--line)] rounded-2xl shadow-2xl max-w-3xl w-full p-3 sm:p-6 text-xs text-[var(--ink)] max-h-[92dvh] overflow-y-auto"
            >
                <div class="jf-ct !mb-2">
                    <span>{ "PERFIL AXIAL PFR (20 CELDAS)" }</span>
                </div>
                <div class="flex items-start justify-between gap-3 mb-3 border-b border-[var(--line)] pb-2.5">
                    <div>
                        <h2 class="font-display text-lg sm:text-xl font-bold tracking-tight text-[var(--ink)]">
                            { "Perfil Axial de Temperatura y Punto Caliente (Hot Spot)" }
                        </h2>
                        <p class="font-mono text-[10.5px] sm:text-[11px] text-[var(--mid)] mt-0.5">
                            { "Distribución espacial de temperatura a lo largo del reactor tubular PFR (z = 0.0 L a 1.0 L)." }
                        </p>
                    </div>
                    <button
                        onclick={on_close_click}
                        class="jf-btn !w-8 !h-8 !p-0 !rounded-full flex items-center justify-center text-sm flex-shrink-0"
                        title="Cerrar perfil axial"
                    >
                        { "✕" }
                    </button>
                </div>

                <PfrAxialChart
                    axial_ca={props.axial_ca.clone()}
                    axial_t={props.axial_t.clone()}
                    in_modal={true}
                />
            </div>
        </div>
    }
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

    let hot_x = get_x(hot_spot_idx, n);
    let hot_y_pt = get_y_t(max_t, t_min_scale, t_max_scale);
    let hot_x_pct = (hot_spot_idx as f64 / denom) * 100.0;
    let hot_y_pct = ((hot_y_pt - PAD_TOP) / PLOT_H) * 100.0;

    let hot_label_v_cls = if hot_y_pct < 28.0 {
        "mt-2.5"
    } else {
        "-translate-y-full -mt-2"
    };

    let hot_label_h_cls = if hot_x_pct < 18.0 {
        "ml-2"
    } else if hot_x_pct > 82.0 {
        "-translate-x-full -ml-2"
    } else {
        "-translate-x-1/2"
    };

    let is_scale_expanded = t_max_scale > DEFAULT_T_MAX + 5.0;
    let container_cls = if props.in_modal {
        "select-none flex flex-col"
    } else {
        "jf-card p-2 sm:p-3 mx-1.5 sm:mx-2 mb-1.5 sm:mb-2 select-none flex flex-col"
    };
    let plot_height_cls = if props.in_modal {
        "h-48 sm:h-56"
    } else {
        "h-24 sm:h-28 xl:h-32"
    };

    html! {
        <div class={container_cls}>
            {
                if !props.in_modal {
                    html! {
                        <div class="jf-ct !mb-1.5">
                            <span>{ "PERFIL AXIAL PFR (20 CELDAS)" }</span>
                            <small>{ "AXIAL" }</small>
                        </div>
                    }
                } else {
                    html! {}
                }
            }
            <div class="flex flex-wrap items-center justify-between gap-1 text-xs mb-1.5 sm:mb-2 px-0.5 sm:px-1">
                <div class="flex flex-wrap items-center gap-1.5 sm:gap-2.5 min-w-0">
                    <span class="font-mono font-semibold text-[11px] sm:text-[11.5px] text-[var(--ink)] tracking-wide truncate">
                        { format!("Punto Caliente en z = {:.2} L", z_hot_spot) }
                    </span>
                    {
                        if is_scale_expanded {
                            html! {
                                <span class="jf-tag hot tabular-nums">
                                    { format!("Escala adaptada: {:.0} K", t_max_scale) }
                                </span>
                            }
                        } else {
                            html! {}
                        }
                    }
                </div>
                <div class="flex flex-wrap gap-2 sm:gap-4 font-mono text-[10.5px] sm:text-[11px] tabular-nums">
                    <span class="text-[var(--coral)] font-bold flex items-center gap-1.5">
                        <span class="jf-dot hot animate-pulse" />
                        { format!("T(z) Pico: {:.1} K", max_t) }
                    </span>
                    <span class="text-[var(--teal)] font-semibold">
                        { format!("Conc. A (Salida): {:.3} M", ca_out_molar) }
                    </span>
                </div>
            </div>

            <div class="w-full flex flex-col">
                <div class="flex items-stretch w-full">
                    <div class="w-10 sm:w-11 shrink-0 flex flex-col justify-between items-end pr-2 py-0.5 text-[10px] sm:text-[11px] font-mono font-semibold text-[#8ab0b3] leading-none tabular-nums">
                        <span>{ format!("{:.0} K", t_max_scale) }</span>
                        <span>{ format!("{:.0} K", t_mid_scale) }</span>
                        <span>{ format!("{:.0} K", t_min_scale) }</span>
                    </div>

                    <div class={classes!("relative", "flex-1", "min-w-0", plot_height_cls, "rounded-md", "border", "border-[#1c3038]", "bg-[#080d14]/80")}>
                        <svg
                            viewBox={format!("{PAD_LEFT} {PAD_TOP} {PLOT_W} {PLOT_H}")}
                            preserveAspectRatio="none"
                            class="absolute inset-0 w-full h-full block rounded-md overflow-hidden"
                        >
                            <defs>
                                <linearGradient id="pfr-temp-grad" x1="0" y1="0" x2="0" y2="1">
                                    <stop offset="0%" stop-color="#38bdf8" stop-opacity="0.22" />
                                    <stop offset="100%" stop-color="#38bdf8" stop-opacity="0.02" />
                                </linearGradient>
                            </defs>

                            <line
                                x1={format!("{:.1}", PAD_LEFT)}
                                y1={format!("{:.1}", get_y_t(t_mid_scale, t_min_scale, t_max_scale))}
                                x2={format!("{:.1}", PAD_LEFT + PLOT_W)}
                                y2={format!("{:.1}", get_y_t(t_mid_scale, t_min_scale, t_max_scale))}
                                stroke="#1c3038"
                                stroke-dasharray="4 4"
                                stroke-width="1.1"
                                vector-effect="non-scaling-stroke"
                            />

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

                            <path
                                d={path_t}
                                fill="none"
                                stroke="#38bdf8"
                                stroke-width="2.2"
                                vector-effect="non-scaling-stroke"
                            />

                            <line
                                x1={format!("{:.2}", hot_x)}
                                y1={format!("{:.2}", hot_y_pt)}
                                x2={format!("{:.2}", hot_x)}
                                y2={format!("{:.2}", PAD_TOP + PLOT_H)}
                                stroke="#38bdf8"
                                stroke-dasharray="3 3"
                                stroke-width="1.4"
                                opacity="0.85"
                                vector-effect="non-scaling-stroke"
                            />
                        </svg>

                        <span
                            class="absolute -translate-x-1/2 -translate-y-1/2 w-5 h-5 rounded-full bg-[#38bdf8]/25 pointer-events-none"
                            style={format!("left: {hot_x_pct:.2}%; top: {hot_y_pct:.2}%;")}
                        />

                        { for axial_t.iter().enumerate().map(|(i, &t)| {
                            let is_hot = i == hot_spot_idx;
                            let x_pct = (i as f64 / denom) * 100.0;
                            let y_pct = ((get_y_t(t, t_min_scale, t_max_scale) - PAD_TOP) / PLOT_H) * 100.0;
                            html! {
                                <span
                                    key={i}
                                    class={classes!(
                                        "absolute", "-translate-x-1/2", "-translate-y-1/2", "rounded-full", "pointer-events-none",
                                        if is_hot {
                                            "w-2.5 h-2.5 bg-[#38bdf8] ring-2 ring-[#080d14] z-10"
                                        } else {
                                            "w-1.5 h-1.5 bg-[#0284c7]"
                                        }
                                    )}
                                    style={format!("left: {x_pct:.2}%; top: {y_pct:.2}%;")}
                                />
                            }
                        }) }

                        <span
                            class={classes!(
                                "absolute", "z-20", "text-[10px]", "sm:text-[11px]", "font-mono", "font-bold",
                                "text-[#e8f4f3]", "whitespace-nowrap", "pointer-events-none",
                                hot_label_h_cls, hot_label_v_cls
                            )}
                            style={format!("left: {hot_x_pct:.2}%; top: {hot_y_pct:.2}%;")}
                        >
                            { format!("PUNTO CALIENTE ({:.1} K)", max_t) }
                        </span>
                    </div>
                </div>

                <div class="pl-10 sm:pl-11 flex items-center justify-between text-[10px] sm:text-[11px] font-mono font-semibold text-[#8ab0b3] mt-1.5">
                    <span>{ "z = 0.0 L (Entrada)" }</span>
                    <span>{ "z = 0.5 L (Centro)" }</span>
                    <span>{ "z = 1.0 L (Salida)" }</span>
                </div>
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
        assert_eq!(t_max, 370.0);
    }

    #[test]
    fn test_calculate_temp_scale_dynamic_elevation_hot_spot() {
        let hot_profile = vec![310.0, 350.0, 400.0, 380.0];
        let (t_min, t_max) = calculate_temp_scale(&hot_profile);
        assert_eq!(t_min, DEFAULT_T_MIN);
        assert_eq!(t_max, 420.0);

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
