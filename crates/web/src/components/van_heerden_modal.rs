use yew::prelude::*;

#[derive(Properties, PartialEq, Clone)]
pub struct VanHeerdenModalProps {
    #[prop_or(325.0)]
    pub current_temp: f64,
    #[prop_or(295.0)]
    pub coolant_temp: f64,
    #[prop_or_default]
    pub on_close: Callback<()>,
    #[prop_or(1.0)]
    pub volume: f64,
    #[prop_or(0.05)]
    pub feed_flow: f64,
    #[prop_or(1.0)]
    pub ca0: f64,
    #[prop_or(300.0)]
    pub t0: f64,
    #[prop_or(-85000.0)]
    pub delta_h: f64,
    #[prop_or(4.2e6)]
    pub k0: f64,
    #[prop_or(5200.0)]
    pub ea_over_r: f64,
    #[prop_or(4184.0)]
    pub rho_cp: f64,
    #[prop_or(380.0)]
    pub ua: f64,
}

#[function_component(VanHeerdenModal)]
pub fn van_heerden_modal(props: &VanHeerdenModalProps) -> Html {
    let width = 580.0_f64;
    let height = 300.0_f64;
    let pad_top = 30.0_f64;
    let pad_right = 30.0_f64;
    let pad_bottom = 40.0_f64;
    let pad_left = 55.0_f64;
    let plot_w = width - pad_left - pad_right;
    let plot_h = height - pad_top - pad_bottom;

    let min_t = 290.0_f64;
    let max_t = 390.0_f64;

    let tau = props.volume / props.feed_flow.max(1e-6);
    let delta_h_pos = -props.delta_h;
    let rho_cp_f = props.rho_cp * props.feed_flow;
    let ua = props.ua;

    let compute_qg = |t: f64| -> f64 {
        let k = props.k0 * (-props.ea_over_r / t.max(1.0)).exp();
        let ca = props.ca0 / (1.0 + k * tau);
        let r = k * ca;
        (delta_h_pos * props.volume * r) / 1000.0
    };

    let compute_qr = |t: f64| -> f64 {
        let q_feed = rho_cp_f * (t - props.t0);
        let q_cool = ua * (t - props.coolant_temp);
        (q_feed + q_cool) / 1000.0
    };

    let mut temps = Vec::with_capacity(51);
    let mut qg_vals = Vec::with_capacity(51);
    let mut qr_vals = Vec::with_capacity(51);
    let mut max_q = 60.0_f64;

    let mut t_iter = 290_i32;
    while t_iter <= 390 {
        let t = f64::from(t_iter);
        let qg = compute_qg(t);
        let qr = compute_qr(t);
        if qg > max_q {
            max_q = qg;
        }
        if qr > max_q {
            max_q = qr;
        }
        temps.push(t);
        qg_vals.push(qg);
        qr_vals.push(qr);
        t_iter += 2;
    }

    let get_x = |t: f64| -> f64 { pad_left + ((t - min_t) / (max_t - min_t)) * plot_w };
    let get_y = |q: f64| -> f64 { pad_top + plot_h - (q.max(0.0) / max_q) * plot_h };

    let mut path_qg = String::new();
    let mut path_qr = String::new();
    for (i, &t) in temps.iter().enumerate() {
        let cmd = if i == 0 { 'M' } else { 'L' };
        path_qg.push_str(&format!(
            "{} {:.2} {:.2} ",
            cmd,
            get_x(t),
            get_y(qg_vals[i])
        ));
        path_qr.push_str(&format!(
            "{} {:.2} {:.2} ",
            cmd,
            get_x(t),
            get_y(qr_vals[i])
        ));
    }

    let current_qg = compute_qg(props.current_temp);
    let on_close_click = {
        let on_close = props.on_close.clone();
        Callback::from(move |_: MouseEvent| on_close.emit(()))
    };

    html! {
        <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-xs p-4 select-none">
            <div class="bg-[var(--panel)] border border-[var(--line)] rounded-2xl shadow-2xl max-w-xl w-full p-5 text-xs text-white">
                <div class="flex items-center justify-between mb-3 border-b border-[var(--line)] pb-2.5">
                    <div>
                        <h2 class="text-xl font-bold tracking-tight text-white">
                            { "Diagrama de van Heerden (Estabilidad CSTR)" }
                        </h2>
                        <p class="text-[11px] text-white mt-0.5 font-medium">
                            { "Criterio de bifurcación térmica: Calor Generado Q_g(T) vs Calor Retirado Q_r(T)" }
                        </p>
                    </div>
                    <button
                        onclick={on_close_click}
                        class="w-7 h-7 rounded-full flex items-center justify-center hover:bg-[var(--chip)] text-white transition-colors cursor-pointer"
                    >
                        <svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
                            <line x1="18" y1="6" x2="6" y2="18" />
                            <line x1="6" y1="6" x2="18" y2="18" />
                        </svg>
                    </button>
                </div>

                <svg viewBox={format!("0 0 {} {}", width, height)} class="w-full h-64 bg-[var(--bg)] rounded-xl border border-[var(--line)] p-2">
                    <line
                        x1={format!("{}", pad_left)}
                        y1={format!("{}", pad_top + plot_h)}
                        x2={format!("{}", width - pad_right)}
                        y2={format!("{}", pad_top + plot_h)}
                        stroke="rgba(255,255,255,0.28)"
                        stroke-width="1.2"
                    />
                    <line
                        x1={format!("{}", pad_left)}
                        y1={format!("{}", pad_top)}
                        x2={format!("{}", pad_left)}
                        y2={format!("{}", pad_top + plot_h)}
                        stroke="rgba(255,255,255,0.28)"
                        stroke-width="1.2"
                    />

                    <path d={path_qg} fill="none" stroke="#f43f5e" stroke-width="2.5" />
                    <path d={path_qr} fill="none" stroke="#38bdf8" stroke-width="2.0" />

                    <circle
                        cx={format!("{:.2}", get_x(props.current_temp))}
                        cy={format!("{:.2}", get_y(current_qg))}
                        r="5"
                        fill="#10b981"
                        stroke="#ffffff"
                        stroke-width="2"
                    />

                    <text
                        x={format!("{:.2}", get_x(365.0))}
                        y={format!("{:.2}", get_y(compute_qg(365.0)) - 10.0)}
                        fill="#f43f5e"
                        font-weight="700"
                        font-size="11"
                    >
                        { "Q_g(T) (Cinética Arrhenius)" }
                    </text>
                    <text
                        x={format!("{:.2}", get_x(350.0))}
                        y={format!("{:.2}", get_y(compute_qr(350.0)) + 18.0)}
                        fill="#38bdf8"
                        font-weight="700"
                        font-size="11"
                    >
                        { "Q_r(T) (Remoción Térmica)" }
                    </text>
                    <text
                        x={format!("{:.2}", get_x(props.current_temp))}
                        y={format!("{:.2}", get_y(current_qg) - 10.0)}
                        fill="#10b981"
                        font-weight="700"
                        font-size="11"
                        text-anchor="middle"
                    >
                        { format!("Estado Actual ({:.1} K)", props.current_temp) }
                    </text>

                    <text
                        x={format!("{}", width / 2.0)}
                        y={format!("{}", height - 10.0)}
                        text-anchor="middle"
                        fill="#ffffff"
                        font-size="11"
                        font-weight="600"
                    >
                        { "Temperatura del Reactor T (K)" }
                    </text>
                    <text
                        x="16"
                        y={format!("{}", height / 2.0)}
                        text-anchor="middle"
                        fill="#ffffff"
                        font-size="11"
                        font-weight="600"
                        transform={format!("rotate(-90 16 {})", height / 2.0)}
                    >
                        { "Flujo de Calor Q (kW)" }
                    </text>
                </svg>

                <div class="scada-text-justify mt-3 p-3 rounded-xl bg-[var(--chip)] text-[11px] text-white leading-relaxed">
                    <strong class="text-white">{ "Criterio de Estabilidad:" }</strong>
                    { " Las intersecciones donde la pendiente dQ_g/dT < dQ_r/dT son estados estacionarios auto-estables. Si dQ_g/dT > dQ_r/dT, el estado es inestable y el reactor se embalará térmicamente sin control PID activo." }
                </div>
            </div>
        </div>
    }
}
