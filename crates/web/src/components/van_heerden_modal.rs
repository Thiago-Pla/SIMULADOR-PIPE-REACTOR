use pipe_core::model::{CstrModel, ReactorParams, find_steady_states};
use pipe_core::types::Inputs;
use yew::prelude::*;

#[derive(Debug, Clone, PartialEq)]
pub struct EquilibriumPoint {
    pub temp_k: f64,
    pub heat_kw: f64,
    pub is_stable: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VanHeerdenDiagramData {
    pub min_t: f64,
    pub max_t: f64,
    pub max_q_kw: f64,
    pub temps: Vec<f64>,
    pub qg_vals_kw: Vec<f64>,
    pub qr_vals_kw: Vec<f64>,
    pub equilibria: Vec<EquilibriumPoint>,
    pub current_temp_k: f64,
    pub current_q_gen_kw: f64,
    pub current_q_rem_kw: f64,
    pub has_flow: bool,
}

#[derive(Properties, PartialEq, Clone)]
pub struct VanHeerdenModalProps {
    #[prop_or(310.0)]
    pub current_temp: f64,
    #[prop_or(300.0)]
    pub coolant_temp: f64,
    #[prop_or_default]
    pub on_close: Callback<()>,
    #[prop_or(1.0)]
    pub volume: f64,
    #[prop_or(0.01)]
    pub feed_flow: f64,
    #[prop_or(0.005)]
    pub fj: f64,
    #[prop_or(2000.0)]
    pub ca0: f64,
    #[prop_or(2000.0)]
    pub cb0: f64,
    #[prop_or(300.0)]
    pub t0: f64,
    #[prop_or(290.0)]
    pub tj0: f64,
    #[prop_or(-200_000.0)]
    pub delta_h: f64,
    #[prop_or(1.0e8)]
    pub k0: f64,
    #[prop_or(10_000.0)]
    pub ea_over_r: f64,
    #[prop_or(4_184_000.0)]
    pub rho_cp: f64,
    #[prop_or(20_000.0)]
    pub ua: f64,
    #[prop_or_default]
    pub ca_live: Option<f64>,
    #[prop_or_default]
    pub cb_live: Option<f64>,
    #[prop_or_default]
    pub pid_sp: Option<f64>,
    #[prop_or(false)]
    pub is_batch: bool,
}

#[inline]
fn clean_finite(val: f64, fallback: f64) -> f64 {
    if val.is_finite() { val } else { fallback }
}

fn build_cstr_model_and_inputs(props: &VanHeerdenModalProps) -> (CstrModel, Inputs) {
    let mut params = ReactorParams::reference();
    params.volumen_reactor = clean_finite(props.volume, 1.0).max(1e-6);
    params.densidad_proceso = 1000.0;
    params.capacidad_calorifica_proceso =
        (clean_finite(props.rho_cp, 4_184_000.0) / 1000.0).max(1.0);
    params.coef_transferencia_ua = clean_finite(props.ua, 20_000.0).max(1.0);
    params.entalpia_reaccion = clean_finite(props.delta_h, -200_000.0);
    params.factor_preexponencial_k0 = clean_finite(props.k0, 1.0e8).max(1e-12);
    params.energia_activacion_sobre_r = clean_finite(props.ea_over_r, 10_000.0).max(1.0);

    let inputs = Inputs::new(
        clean_finite(props.feed_flow, 0.01).max(0.0),
        clean_finite(props.ca0, 2000.0).max(0.0),
        clean_finite(props.cb0, 2000.0).max(0.0),
        clean_finite(props.t0, 300.0).clamp(200.0, 600.0),
        clean_finite(props.fj, 0.005).max(0.0),
        clean_finite(props.tj0, 290.0).clamp(200.0, 600.0),
    );

    (CstrModel::new(params), inputs)
}

/// Calcula las curvas estacionarias de van Heerden, los equilibrios y el punto operativo actual.
#[must_use]
pub fn compute_van_heerden_diagram(props: &VanHeerdenModalProps) -> VanHeerdenDiagramData {
    let (model, inputs) = build_cstr_model_and_inputs(props);
    let has_flow = inputs.f > 1e-12;

    let current_temp_k = clean_finite(props.current_temp, 310.0).clamp(250.0, 600.0);
    let coolant_temp_k = clean_finite(props.coolant_temp, inputs.tj0).clamp(240.0, 600.0);

    let steady_states = find_steady_states(&model, &inputs);
    let equilibria: Vec<EquilibriumPoint> = steady_states
        .iter()
        .map(|ss| {
            let eps = 0.05_f64;
            let (qg_lo, qr_lo) = model.van_heerden_heat_kw(&inputs, (ss.t - eps).max(200.0));
            let (qg_hi, qr_hi) = model.van_heerden_heat_kw(&inputs, ss.t + eps);
            let dqg_dt = (qg_hi - qg_lo) / (2.0 * eps);
            let dqr_dt = (qr_hi - qr_lo) / (2.0 * eps);
            let (heat_kw, _) = model.van_heerden_heat_kw(&inputs, ss.t);
            EquilibriumPoint {
                temp_k: ss.t,
                heat_kw,
                is_stable: dqg_dt < dqr_dt,
            }
        })
        .collect();

    // Los ejes X e Y quedan fijos por los parámetros estacionarios del sistema (T0, Tj0, equilibrios y SP),
    // sin recalcularse con el estado transitorio (current_temp_k, current_q_gen_kw) para evitar vibración visual.
    let mut min_t = 280.0_f64.min(inputs.t0 - 15.0).min(inputs.tj0 - 15.0);
    let mut max_t = 400.0_f64.max(inputs.t0 + 20.0);
    for eq in &equilibria {
        min_t = min_t.min(eq.temp_k - 15.0);
        max_t = max_t.max(eq.temp_k + 20.0);
    }
    if let Some(sp) = props.pid_sp
        && sp.is_finite()
    {
        min_t = min_t.min(sp - 15.0);
        max_t = max_t.max(sp + 15.0);
    }
    min_t = ((min_t / 10.0).floor() * 10.0).clamp(180.0, 600.0);
    max_t = ((max_t / 10.0).ceil() * 10.0).clamp(min_t + 40.0, 1200.0);

    let n_steps = ((max_t - min_t).round() as usize).max(30);
    let mut temps = Vec::with_capacity(n_steps + 1);
    let mut qg_vals_kw = Vec::with_capacity(n_steps + 1);
    let mut qr_vals_kw = Vec::with_capacity(n_steps + 1);
    let mut max_q_kw = 50.0_f64;

    for i in 0..=n_steps {
        let t = min_t + (i as f64);
        let (qg, qr) = model.van_heerden_heat_kw(&inputs, t);
        if qg.is_finite() && qg > max_q_kw {
            max_q_kw = qg;
        }
        if qr.is_finite() && qr > max_q_kw {
            max_q_kw = qr;
        }
        temps.push(t);
        qg_vals_kw.push(if qg.is_finite() { qg } else { 0.0 });
        qr_vals_kw.push(if qr.is_finite() { qr } else { 0.0 });
    }
    for eq in &equilibria {
        if eq.heat_kw.is_finite() && eq.heat_kw > max_q_kw {
            max_q_kw = eq.heat_kw;
        }
    }

    let current_q_gen_kw = match (props.ca_live, props.cb_live) {
        (Some(ca), Some(cb)) if ca.is_finite() && cb.is_finite() => {
            let r = model.reaction_rate(ca.max(0.0), cb.max(0.0), current_temp_k);
            ((-model.params.entalpia_reaccion) * model.params.volumen_reactor * r) / 1000.0
        }
        _ => model.van_heerden_heat_kw(&inputs, current_temp_k).0,
    };

    let rho_cp = model.params.densidad_proceso * model.params.capacidad_calorifica_proceso;
    let current_q_rem_kw = (inputs.f * rho_cp * (current_temp_k - inputs.t0)
        + model.params.coef_transferencia_ua * (current_temp_k - coolant_temp_k))
        / 1000.0;

    max_q_kw *= 1.12;

    VanHeerdenDiagramData {
        min_t,
        max_t,
        max_q_kw,
        temps,
        qg_vals_kw,
        qr_vals_kw,
        equilibria,
        current_temp_k,
        current_q_gen_kw: if current_q_gen_kw.is_finite() {
            current_q_gen_kw
        } else {
            0.0
        },
        current_q_rem_kw: if current_q_rem_kw.is_finite() {
            current_q_rem_kw
        } else {
            0.0
        },
        has_flow,
    }
}

fn build_clipped_svg_path(
    vals: &[f64],
    temps: &[f64],
    get_x: &dyn Fn(f64) -> f64,
    get_y: &dyn Fn(f64) -> f64,
) -> String {
    let mut path = String::with_capacity(vals.len() * 14);
    let mut pen_down = false;

    for win in temps.windows(2).zip(vals.windows(2)) {
        let (t_pair, q_pair) = win;
        let (t0, t1) = (t_pair[0], t_pair[1]);
        let (q0, q1) = (q_pair[0], q_pair[1]);

        if q0 < 0.0 && q1 < 0.0 {
            pen_down = false;
            continue;
        }

        let (start_t, start_q, end_t, end_q) = if q0 < 0.0 && q1 >= 0.0 {
            let frac = (0.0 - q0) / (q1 - q0).max(1e-12);
            (t0 + frac * (t1 - t0), 0.0, t1, q1)
        } else if q0 >= 0.0 && q1 < 0.0 {
            let frac = q0 / (q0 - q1).max(1e-12);
            (t0, q0, t0 + frac * (t1 - t0), 0.0)
        } else {
            (t0, q0, t1, q1)
        };

        if !pen_down {
            path.push_str(&format!("M {:.2} {:.2} ", get_x(start_t), get_y(start_q)));
            pen_down = true;
        }
        path.push_str(&format!("L {:.2} {:.2} ", get_x(end_t), get_y(end_q)));

        if end_q <= 0.0 && q1 < 0.0 {
            pen_down = false;
        }
    }
    path
}

fn nice_y_scale(raw_max: f64) -> (f64, Vec<f64>) {
    let target = raw_max.max(50.0);
    let rough_step = target / 5.0;
    let mag = 10.0_f64.powf(rough_step.log10().floor());
    let norm = rough_step / mag;
    let nice_norm = if norm <= 1.0 {
        1.0
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 2.5 {
        2.5
    } else if norm <= 5.0 {
        5.0
    } else {
        10.0
    };
    let step = nice_norm * mag;
    let nice_max = (target / step).ceil() * step;
    let count = ((nice_max / step).round() as usize).max(2);
    let ticks = (0..=count).map(|i| i as f64 * step).collect();
    (nice_max, ticks)
}

#[function_component(VanHeerdenModal)]
pub fn van_heerden_modal(props: &VanHeerdenModalProps) -> Html {
    let diagram = compute_van_heerden_diagram(props);

    let width = 760.0_f64;
    let height = 350.0_f64;
    let pad_top = 24.0_f64;
    let pad_right = 28.0_f64;
    let pad_bottom = 46.0_f64;
    let pad_left = 68.0_f64;
    let plot_w = width - pad_left - pad_right;
    let plot_h = height - pad_top - pad_bottom;

    let min_t = diagram.min_t;
    let max_t = diagram.max_t;
    let (max_q, y_ticks_vals) = nice_y_scale(diagram.max_q_kw);

    let get_x = move |t: f64| -> f64 { pad_left + ((t - min_t) / (max_t - min_t)) * plot_w };
    let get_x_clamped = move |t: f64| -> f64 { get_x(t.clamp(min_t, max_t)) };
    let get_y = move |q: f64| -> f64 { pad_top + plot_h - (q / max_q) * plot_h };
    let get_y_clamped = move |q: f64| -> f64 { get_y(q.clamp(0.0, max_q)) };

    let path_qg = build_clipped_svg_path(&diagram.qg_vals_kw, &diagram.temps, &get_x, &get_y);
    let path_qr = build_clipped_svg_path(&diagram.qr_vals_kw, &diagram.temps, &get_x, &get_y);

    let cur_x = get_x_clamped(diagram.current_temp_k);
    let cur_y = get_y_clamped(diagram.current_q_gen_kw);
    let delta_q_kw = diagram.current_q_gen_kw - diagram.current_q_rem_kw;
    let (net_label, net_color_class) = if delta_q_kw > 25.0 {
        (
            format!("Calentando (+{delta_q_kw:.0} kW)"),
            "text-[var(--coral)]",
        )
    } else if delta_q_kw < -25.0 {
        (
            format!("Enfriando ({delta_q_kw:.0} kW)"),
            "text-[var(--ink)]",
        )
    } else {
        (
            format!("Cuasi-equilibrio ({delta_q_kw:+.0} kW)"),
            "text-[var(--teal)]",
        )
    };

    let on_close_click = {
        let on_close = props.on_close.clone();
        Callback::from(move |_: MouseEvent| on_close.emit(()))
    };

    let x_tick_step = if (max_t - min_t) > 130.0 { 25.0 } else { 20.0 };
    let first_tick = (min_t / x_tick_step).ceil() * x_tick_step;
    let mut x_ticks = Vec::new();
    let mut tk = first_tick;
    while tk <= max_t {
        x_ticks.push(tk);
        tk += x_tick_step;
    }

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
                    <span>{ "DIAGRAMA DE ESTABILIDAD DE VAN HEERDEN" }</span>
                    <small>{ "ANÁLISIS TÉRMICO" }</small>
                </div>
                <div class="flex items-start justify-between gap-3 mb-3 border-b border-[var(--line)] pb-2.5">
                    <div>
                        <h2 class="font-display text-lg sm:text-xl font-bold tracking-tight text-[var(--ink)]">
                            { "Diagrama de van Heerden (Estabilidad CSTR)" }
                        </h2>
                        <p class="font-mono text-[10.5px] sm:text-[11px] text-[var(--mid)] mt-0.5">
                            { format!(
                                "Caudal alimentación (F): {:.1} L/s · Refrigerante (Fj): {:.1} L/s · Entrada [A] = {:.2} M · [B] = {:.2} M",
                                props.feed_flow * 1000.0,
                                props.fj * 1000.0,
                                props.ca0 / 1000.0,
                                props.cb0 / 1000.0
                            ) }
                        </p>
                    </div>
                    <button
                        onclick={on_close_click}
                        class="jf-btn !w-8 !h-8 !p-0 !rounded-full flex items-center justify-center text-sm flex-shrink-0"
                        title="Cerrar diagrama"
                    >
                        { "✕" }
                    </button>
                </div>

                {
                    if props.is_batch || !diagram.has_flow {
                        html! {
                            <div class="mb-2.5 px-3 py-1.5 rounded-lg bg-[#0c1e35]/90 border border-[var(--coral)]/50 text-[var(--coral)] text-[11px] font-medium">
                                { "El diagrama estacionario aplica a operación continua (CSTR con caudal de alimentación > 0). Se muestra solo el calor instantáneo actual." }
                            </div>
                        }
                    } else {
                        html! {}
                    }
                }

                // Leyenda limpia fuera del área de curvas para evitar superposiciones
                <div class="flex flex-wrap items-center gap-x-4 gap-y-1.5 mb-2.5 px-1 font-mono text-[10.5px] text-[var(--mid)]">
                    <span class="inline-flex items-center gap-1.5 font-semibold text-[var(--coral)]">
                        <span class="w-4 h-0.5 bg-[#38bdf8] rounded-full inline-block" />
                        { "Calor generado (Qg)" }
                    </span>
                    <span class="inline-flex items-center gap-1.5 font-semibold text-[var(--teal)]">
                        <span class="w-4 h-0.5 bg-[#12b8a2] rounded-full inline-block" />
                        { "Calor removido (Qr)" }
                    </span>
                    <span class="inline-flex items-center gap-1.5 font-semibold text-[var(--ink)]">
                        <span class="w-2.5 h-2.5 rounded-full bg-[#e8f4f3] border-2 border-[#38bdf8] inline-block" />
                        { format!("Operación actual ({:.1} K)", diagram.current_temp_k) }
                    </span>
                    <span class="inline-flex items-center gap-1.5 font-semibold text-[var(--teal)]">
                        <span class="w-2.5 h-2.5 rounded-full bg-[#12b8a2] inline-block" />
                        { "Equilibrio estable" }
                    </span>
                    <span class="inline-flex items-center gap-1.5 font-semibold text-[var(--coral)]">
                        <span class="w-2.5 h-2.5 rounded-full border-2 border-[#38bdf8] border-dashed inline-block" />
                        { "Inestable / Consigna PID" }
                    </span>
                </div>

                <div class="relative bg-[#080d14]/90 rounded-xl border border-[var(--line)] p-2">
                    <div class="absolute top-3 right-3 z-20 group">
                        <button
                            type="button"
                            aria-label="Información sobre Operación actual"
                            class="w-5 h-5 rounded-full bg-[#12202f] hover:bg-[var(--coral)] hover:text-white border border-[var(--line)] text-[var(--ink)] text-[11px] font-serif italic font-bold flex items-center justify-center cursor-help transition-colors focus:outline-none focus:ring-2 focus:ring-[var(--coral)]/40"
                        >
                            { "i" }
                        </button>
                        <div class="pointer-events-none opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity duration-150 absolute right-0 top-7 w-[min(20rem,calc(100vw-3rem))] p-3 jf-card !bg-[#0c141d]/98 border border-[var(--line)] shadow-xl text-[11px] text-[var(--ink)] leading-relaxed z-30 space-y-1.5">
                            <p class="font-semibold text-[var(--ink)]">
                                { "Operación actual (marcador claro/azul)" }
                            </p>
                            <p class="text-[var(--mid)]">
                                { "Muestra la temperatura del reactor y el calor instantáneo que libera la reacción en este segundo." }
                            </p>
                            <ul class="list-disc pl-4 space-y-1 text-[var(--mid)]">
                                <li>
                                    <strong class="text-[var(--teal)]">{ "Sobre punto verde agua: " }</strong>
                                    { "ya alcanzó ese equilibrio estable." }
                                </li>
                                <li>
                                    <strong class="text-[var(--ink)]">{ "Fuera del equilibrio: " }</strong>
                                    { "está en transitorio calentando, enfriando o cruzando hacia ignición." }
                                </li>
                                <li>
                                    <strong class="text-[var(--coral)]">{ "Fuera de la curva azul: " }</strong>
                                    { "las concentraciones internas aún cambian tras un arranque o perturbación." }
                                </li>
                            </ul>
                        </div>
                    </div>

                    <svg viewBox={format!("0 0 {} {}", width, height)} class="w-full h-auto">
                    // Grilla horizontal (Q en kW)
                    {
                        for y_ticks_vals.iter().enumerate().map(|(idx, &q_val)| {
                            let y = get_y(q_val);
                            html! {
                                <g>
                                    <line
                                        x1={format!("{:.2}", pad_left)}
                                        y1={format!("{:.2}", y)}
                                        x2={format!("{:.2}", width - pad_right)}
                                        y2={format!("{:.2}", y)}
                                        stroke="#1c3038"
                                        stroke-width="1"
                                        stroke-dasharray={if idx == 0 { "" } else { "3 3" }}
                                    />
                                    <text
                                        x={format!("{:.2}", pad_left - 8.0)}
                                        y={format!("{:.2}", y + 3.5)}
                                        text-anchor="end"
                                        fill="#8ab0b3"
                                        font-size="10.5"
                                        font-family="monospace"
                                    >
                                        { format!("{:.0}", q_val) }
                                    </text>
                                </g>
                            }
                        })
                    }

                    // Grilla vertical (T en K)
                    {
                        for x_ticks.into_iter().map(|t_val| {
                            let x = get_x(t_val);
                            html! {
                                <g>
                                    <line
                                        x1={format!("{:.2}", x)}
                                        y1={format!("{:.2}", pad_top)}
                                        x2={format!("{:.2}", x)}
                                        y2={format!("{:.2}", pad_top + plot_h)}
                                        stroke="#1c3038"
                                        stroke-width="1"
                                        stroke-dasharray="3 3"
                                    />
                                    <text
                                        x={format!("{:.2}", x)}
                                        y={format!("{:.2}", pad_top + plot_h + 16.0)}
                                        text-anchor="middle"
                                        fill="#8ab0b3"
                                        font-size="10.5"
                                        font-family="monospace"
                                    >
                                        { format!("{:.0}", t_val) }
                                    </text>
                                </g>
                            }
                        })
                    }

                    // Ejes principales
                    <line
                        x1={format!("{}", pad_left)}
                        y1={format!("{}", pad_top + plot_h)}
                        x2={format!("{}", width - pad_right)}
                        y2={format!("{}", pad_top + plot_h)}
                        stroke="#2b4954"
                        stroke-width="1.4"
                    />
                    <line
                        x1={format!("{}", pad_left)}
                        y1={format!("{}", pad_top)}
                        x2={format!("{}", pad_left)}
                        y2={format!("{}", pad_top + plot_h)}
                        stroke="#2b4954"
                        stroke-width="1.4"
                    />

                    // Setpoint PID (si está definido)
                    {
                        if let Some(sp) = props.pid_sp.filter(|v| v.is_finite() && *v >= min_t && *v <= max_t) {
                            let sx = get_x(sp);
                            let align_left = sp > (min_t + max_t) * 0.55;
                            let label_x = if align_left { sx - 6.0 } else { sx + 6.0 };
                            let anchor = if align_left { "end" } else { "start" };
                            html! {
                                <g>
                                    <line
                                        x1={format!("{sx:.2}")}
                                        y1={format!("{pad_top:.2}")}
                                        x2={format!("{sx:.2}")}
                                        y2={format!("{:.2}", pad_top + plot_h)}
                                        stroke="#e8f4f3"
                                        stroke-width="1.4"
                                        stroke-dasharray="5 4"
                                        opacity="0.75"
                                    />
                                    <text
                                        x={format!("{label_x:.2}")}
                                        y={format!("{:.2}", pad_top + 14.0)}
                                        text-anchor={anchor}
                                        fill="#e8f4f3"
                                        font-size="10.5"
                                        font-weight="700"
                                        font-family="monospace"
                                    >
                                        { format!("Consigna PID: {:.1} K", sp) }
                                    </text>
                                </g>
                            }
                        } else {
                            html! {}
                        }
                    }

                    // Curvas Q_g(T) y Q_r(T) ya recortadas matemáticamente al eje Q >= 0
                    {
                        if diagram.has_flow {
                            html! {
                                <g>
                                    <path d={path_qg} fill="none" stroke="#38bdf8" stroke-width="2.75" stroke-linecap="round" />
                                    <path d={path_qr} fill="none" stroke="#12b8a2" stroke-width="2.25" stroke-linecap="round" />
                                </g>
                            }
                        } else {
                            html! {}
                        }
                    }

                    // Puntos estacionarios detectados (Estables vs Inestable)
                    {
                        diagram.equilibria.iter().map(|eq| {
                            let ex = get_x(eq.temp_k);
                            let ey = get_y_clamped(eq.heat_kw);
                            let near_right = ex > (width - pad_right - 42.0);
                            let anchor = if near_right { "end" } else { "middle" };
                            let lx = if near_right { ex - 6.0 } else { ex };
                            if eq.is_stable {
                                let ly = if ey < pad_top + 28.0 { ey + 17.0 } else { ey - 10.0 };
                                html! {
                                    <g>
                                        <circle cx={format!("{ex:.2}")} cy={format!("{ey:.2}")} r="5" fill="#12b8a2" stroke="#080d14" stroke-width="1.6" />
                                        <text x={format!("{lx:.2}")} y={format!("{ly:.2}")} text-anchor={anchor} fill="#12b8a2" font-size="10" font-weight="700" font-family="monospace">
                                            { format!("{:.1} K", eq.temp_k) }
                                        </text>
                                    </g>
                                }
                            } else {
                                html! {
                                    <g>
                                        <circle cx={format!("{ex:.2}")} cy={format!("{ey:.2}")} r="5.5" fill="#080d14" stroke="#38bdf8" stroke-width="2" stroke-dasharray="2 2" />
                                        <text x={format!("{lx:.2}")} y={format!("{:.2}", ey + 17.0)} text-anchor={anchor} fill="#38bdf8" font-size="10" font-weight="700" font-family="monospace">
                                            { format!("Inestable {:.1} K", eq.temp_k) }
                                        </text>
                                    </g>
                                }
                            }
                        }).collect::<Html>()
                    }

                    // Retícula y marcador del estado actual del reactor en vivo
                    <line
                        x1={format!("{cur_x:.2}")}
                        y1={format!("{pad_top:.2}")}
                        x2={format!("{cur_x:.2}")}
                        y2={format!("{:.2}", pad_top + plot_h)}
                        stroke="#e8f4f3"
                        stroke-width="1.2"
                        stroke-dasharray="2 3"
                        opacity="0.45"
                    />
                    <circle cx={format!("{cur_x:.2}")} cy={format!("{cur_y:.2}")} r="10" fill="#38bdf8" opacity="0.24" />
                    <circle
                        cx={format!("{cur_x:.2}")}
                        cy={format!("{cur_y:.2}")}
                        r="5.5"
                        fill="#e8f4f3"
                        stroke="#38bdf8"
                        stroke-width="2.2"
                    />

                    <text
                        x={format!("{}", pad_left + plot_w / 2.0)}
                        y={format!("{}", height - 10.0)}
                        text-anchor="middle"
                        fill="#8ab0b3"
                        font-size="11.5"
                        font-family="Inter, system-ui, sans-serif"
                    >
                        { "Temperatura del reactor (K)" }
                    </text>
                    <text
                        x="18"
                        y={format!("{}", pad_top + plot_h / 2.0)}
                        text-anchor="middle"
                        fill="#8ab0b3"
                        font-size="11.5"
                        transform={format!("rotate(-90 18 {})", pad_top + plot_h / 2.0)}
                        font-family="Inter, system-ui, sans-serif"
                    >
                        { "Potencia térmica (kW)" }
                    </text>
                    </svg>
                </div>

                <div class="mt-3 grid grid-cols-2 sm:grid-cols-4 gap-2 text-[11px]">
                    <div class="p-2.5 rounded-lg bg-[#091018]/90 border border-[var(--line)]">
                        <div class="jf-tiny">{ "Temp. Reactor / Camisa" }</div>
                        <div class="font-mono font-semibold text-[var(--ink)] mt-0.5">
                            { format!("{:.1} K / {:.1} K", diagram.current_temp_k, props.coolant_temp) }
                        </div>
                    </div>
                    <div class="p-2.5 rounded-lg bg-[#091018]/90 border border-[var(--line)]">
                        <div class="jf-tiny">{ "Calor Generado vs Removido" }</div>
                        <div class="font-mono font-semibold text-[var(--ink)] mt-0.5">
                            { format!("{:.0} vs {:.0} kW", diagram.current_q_gen_kw, diagram.current_q_rem_kw) }
                        </div>
                    </div>
                    <div class="p-2.5 rounded-lg bg-[#091018]/90 border border-[var(--line)]">
                        <div class="jf-tiny">{ "Balance Térmico Neto" }</div>
                        <div class={format!("font-mono font-semibold mt-0.5 {net_color_class}")}>{ net_label }</div>
                    </div>
                    <div class="p-2.5 rounded-lg bg-[#091018]/90 border border-[var(--line)]">
                        <div class="jf-tiny">{ "Puntos de Equilibrio" }</div>
                        <div class="font-mono font-semibold text-[var(--teal)] mt-0.5">
                            {
                                if !diagram.has_flow {
                                    "Sin equilibrio (caudal nulo)".to_string()
                                } else {
                                    match diagram.equilibria.len() {
                                        0 => "Fuera de rango".to_string(),
                                        1 => format!("1 estable ({:.1} K)", diagram.equilibria[0].temp_k),
                                        3 => "3 puntos (zona de histéresis)".to_string(),
                                        n => format!("{n} equilibrios"),
                                    }
                                }
                            }
                        </div>
                    </div>
                </div>

                <div class="mt-2.5 p-2.5 rounded-xl bg-[#091018]/80 border border-[var(--line)] text-[11px] text-[var(--mid)] leading-relaxed">
                    <strong class="text-[var(--ink)]">{ "Cómo leer el gráfico:" }</strong>
                    { " Cada cruce entre las curvas es un estado estacionario. Los puntos verde agua son estables (si sube la temperatura, se remueve más calor del que se genera). El punto coral punteado es inestable y marca el umbral entre extinción e ignición térmica." }
                </div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagram_finds_three_equilibria_for_reference_cstr() {
        let props = VanHeerdenModalProps {
            current_temp: 325.0,
            coolant_temp: 300.0,
            on_close: Callback::noop(),
            volume: 1.0,
            feed_flow: 0.01,
            fj: 0.005,
            ca0: 2000.0,
            cb0: 2000.0,
            t0: 300.0,
            tj0: 290.0,
            delta_h: -200_000.0,
            k0: 1.0e8,
            ea_over_r: 10_000.0,
            rho_cp: 4_184_000.0,
            ua: 20_000.0,
            ca_live: None,
            cb_live: None,
            pid_sp: Some(320.0),
            is_batch: false,
        };

        let diagram = compute_van_heerden_diagram(&props);
        assert!(diagram.has_flow);
        assert_eq!(diagram.equilibria.len(), 3);
        assert!(diagram.equilibria[0].is_stable);
        assert!(!diagram.equilibria[1].is_stable);
        assert!(diagram.equilibria[2].is_stable);
        assert!((diagram.equilibria[0].temp_k - 305.9).abs() < 1.5);
        assert!((diagram.equilibria[1].temp_k - 322.7).abs() < 1.5);
        assert!((diagram.equilibria[2].temp_k - 356.3).abs() < 1.5);
    }

    #[test]
    fn diagram_collapses_to_cold_extinction_at_high_coolant_flow() {
        let props = VanHeerdenModalProps {
            current_temp: 310.0,
            coolant_temp: 292.0,
            on_close: Callback::noop(),
            volume: 1.0,
            feed_flow: 0.01,
            fj: 0.01, // Válvula al 100 %: 10 L/s
            ca0: 2000.0,
            cb0: 2000.0,
            t0: 300.0,
            tj0: 290.0,
            delta_h: -200_000.0,
            k0: 1.0e8,
            ea_over_r: 10_000.0,
            rho_cp: 4_184_000.0,
            ua: 20_000.0,
            ca_live: Some(1800.0),
            cb_live: Some(1800.0),
            pid_sp: None,
            is_batch: false,
        };

        let diagram = compute_van_heerden_diagram(&props);
        assert_eq!(diagram.equilibria.len(), 1);
        assert!(diagram.equilibria[0].is_stable);
        assert!(diagram.equilibria[0].temp_k < 312.0);
        assert!(diagram.current_q_gen_kw.is_finite() && diagram.current_q_gen_kw > 0.0);
        assert!(diagram.current_q_rem_kw.is_finite() && diagram.current_q_rem_kw > 0.0);
    }

    #[test]
    fn diagram_handles_zero_flow_without_nan() {
        let props = VanHeerdenModalProps {
            current_temp: 320.0,
            coolant_temp: 300.0,
            on_close: Callback::noop(),
            volume: 1.0,
            feed_flow: 0.0,
            fj: 0.0,
            ca0: 1000.0,
            cb0: 1000.0,
            t0: 300.0,
            tj0: 290.0,
            delta_h: -200_000.0,
            k0: 1.0e8,
            ea_over_r: 10_000.0,
            rho_cp: 4_184_000.0,
            ua: 20_000.0,
            ca_live: Some(800.0),
            cb_live: Some(800.0),
            pid_sp: None,
            is_batch: true,
        };

        let diagram = compute_van_heerden_diagram(&props);
        assert!(!diagram.has_flow);
        assert!(diagram.equilibria.is_empty());
        assert!(diagram.current_q_gen_kw.is_finite() && diagram.current_q_gen_kw > 0.0);
        assert!(diagram.current_q_rem_kw.is_finite());
        assert!(diagram.qg_vals_kw.iter().all(|v| v.is_finite()));
        assert!(diagram.qr_vals_kw.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn diagram_keeps_extreme_perturbation_equilibrium_inside_bounds() {
        let props = VanHeerdenModalProps {
            current_temp: 439.0,
            coolant_temp: 427.8,
            on_close: Callback::noop(),
            volume: 1.0,
            feed_flow: 0.01,
            fj: 0.0,
            ca0: 2000.0,
            cb0: 2000.0,
            t0: 365.0,
            tj0: 290.0,
            delta_h: -200_000.0,
            k0: 1.0e8,
            ea_over_r: 10_000.0,
            rho_cp: 4_184_000.0,
            ua: 20_000.0,
            ca_live: None,
            cb_live: None,
            pid_sp: Some(310.0),
            is_batch: false,
        };

        let diagram = compute_van_heerden_diagram(&props);
        assert_eq!(diagram.equilibria.len(), 1);
        let eq = &diagram.equilibria[0];
        assert!(eq.is_stable);
        assert!(eq.temp_k > 445.0 && eq.temp_k < 470.0);
        // El equilibrio no debe escaparse del rango graficado
        assert!(eq.temp_k >= diagram.min_t && eq.temp_k <= diagram.max_t);
        assert!(eq.heat_kw <= diagram.max_q_kw);
    }

    #[test]
    fn diagram_reflects_calibrated_cstr_parameters() {
        let props = VanHeerdenModalProps {
            current_temp: 310.0,
            coolant_temp: 298.0,
            on_close: Callback::noop(),
            volume: 1.0,
            feed_flow: 0.01,
            fj: 0.005, // 50% de válvula nominal de referencia (F_j = 0.005 m³/s)
            ca0: 2000.0,
            cb0: 2000.0,
            t0: 300.0,
            tj0: 290.0,
            delta_h: -200_000.0,
            k0: 1.0e8,
            ea_over_r: 10_000.0,
            rho_cp: 4_184_000.0,
            ua: 20_000.0, // Parámetro físico de referencia del CSTR
            ca_live: Some(1800.0),
            cb_live: Some(1800.0),
            pid_sp: Some(310.0),
            is_batch: false,
        };

        let diagram = compute_van_heerden_diagram(&props);
        assert!(diagram.has_flow);
        assert!(diagram.current_q_gen_kw.is_finite() && diagram.current_q_gen_kw > 0.0);
        assert!(diagram.current_q_rem_kw.is_finite() && diagram.current_q_rem_kw > 0.0);
        // Con UA=20 kW/K y Fj=5 L/s, existe la multiplicidad térmica clásica de van Heerden (3 equilibrios)
        assert_eq!(diagram.equilibria.len(), 3);
        assert!(diagram.equilibria[0].is_stable);
        assert!((diagram.equilibria[0].temp_k - 305.9).abs() < 1.0);
        assert!(!diagram.equilibria[1].is_stable); // Estado intermedio inestable (saddle point)
        assert!((diagram.equilibria[1].temp_k - 322.7).abs() < 1.0);
        assert!(diagram.equilibria[2].is_stable); // Rama caliente estable
        assert!((diagram.equilibria[2].temp_k - 356.2).abs() < 1.0);
    }

    #[test]
    fn test_diagram_axes_remain_fixed_during_transients() {
        let base_props = VanHeerdenModalProps {
            current_temp: 300.0,
            coolant_temp: 290.0,
            on_close: Callback::noop(),
            volume: 1.0,
            feed_flow: 0.01,
            fj: 0.005,
            ca0: 2000.0,
            cb0: 2000.0,
            t0: 300.0,
            tj0: 290.0,
            delta_h: -200_000.0,
            k0: 1.0e8,
            ea_over_r: 10_000.0,
            rho_cp: 4_184_000.0,
            ua: 20_000.0,
            ca_live: Some(2000.0),
            cb_live: Some(2000.0),
            pid_sp: Some(330.0),
            is_batch: false,
        };

        let mut evolving_props = base_props.clone();
        evolving_props.current_temp = 365.0; // Reactor en plena ignición térmica
        evolving_props.ca_live = Some(400.0); // Alta conversión
        evolving_props.cb_live = Some(400.0);

        let d1 = compute_van_heerden_diagram(&base_props);
        let d2 = compute_van_heerden_diagram(&evolving_props);

        // Los ejes X (temperatura) e Y (calor) no deben alterarse durante el transitorio
        assert_eq!(d1.min_t, d2.min_t);
        assert_eq!(d1.max_t, d2.max_t);
        assert_eq!(d1.max_q_kw, d2.max_q_kw);
        // Las curvas estacionarias de fondo deben ser idénticas
        assert_eq!(d1.temps, d2.temps);
        assert_eq!(d1.qg_vals_kw, d2.qg_vals_kw);
        assert_eq!(d1.qr_vals_kw, d2.qr_vals_kw);

        // Solo cambian las variables de estado puntuales instantáneas (el punto móvil)
        assert_ne!(d1.current_temp_k, d2.current_temp_k);
        assert_ne!(d1.current_q_gen_kw, d2.current_q_gen_kw);
    }
}
