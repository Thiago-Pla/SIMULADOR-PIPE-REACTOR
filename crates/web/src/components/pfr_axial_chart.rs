use yew::prelude::*;

#[derive(Properties, PartialEq, Clone)]
pub struct PfrAxialChartProps {
    #[prop_or_default]
    pub axial_ca: Vec<f64>,
    #[prop_or_default]
    pub axial_t: Vec<f64>,
}

#[function_component(PfrAxialChart)]
pub fn pfr_axial_chart(props: &PfrAxialChartProps) -> Html {
    let width = 600.0_f64;
    let height = 100.0_f64;
    let pad_top = 12.0_f64;
    let pad_right = 20.0_f64;
    let pad_bottom = 18.0_f64;
    let pad_left = 35.0_f64;
    let plot_w = width - pad_left - pad_right;
    let plot_h = height - pad_top - pad_bottom;

    let default_t = vec![310.0; 20];
    let axial_t = if props.axial_t.is_empty() {
        &default_t
    } else {
        &props.axial_t
    };

    let n = axial_t.len().max(2);
    let denom = (n - 1) as f64;

    let mut max_t = f64::NEG_INFINITY;
    let mut hot_spot_idx = 0_usize;
    for (i, &t) in axial_t.iter().enumerate() {
        if t > max_t {
            max_t = t;
            hot_spot_idx = i;
        }
    }

    let get_x = |i: usize| -> f64 { pad_left + (i as f64 / denom) * plot_w };
    let get_y_t = |t: f64| -> f64 { pad_top + plot_h - ((t - 290.0) / 75.0) * plot_h };

    let mut path_t = String::with_capacity(n * 24);
    for (i, &t) in axial_t.iter().enumerate() {
        let cmd = if i == 0 { 'M' } else { 'L' };
        path_t.push_str(&format!("{} {:.2} {:.2} ", cmd, get_x(i), get_y_t(t)));
    }

    let z_hot_spot = hot_spot_idx as f64 / denom;
    let raw_ca_out = props.axial_ca.last().copied().unwrap_or(0.0);
    let ca_out_molar = if raw_ca_out > 10.0 {
        raw_ca_out / 1000.0
    } else {
        raw_ca_out
    };

    let hot_x = get_x(hot_spot_idx);
    let hot_y = get_y_t(max_t) - 8.0;

    html! {
        <div class="bg-[var(--chip)] border border-[var(--line)] rounded-lg p-2 mx-2.5 mb-2 select-none">
            <div class="flex items-center justify-between text-xs mb-1 px-1">
                <span class="font-semibold text-[var(--ink)]">
                    { format!("Perfil Axial PFR (20 Celdas) · Hot Spot en z = {:.2} L", z_hot_spot) }
                </span>
                <div class="flex gap-3 text-[10.5px]">
                    <span class="text-rose-400 font-semibold">
                        { format!("T(z) Pico: {:.1} K", max_t) }
                    </span>
                    <span class="text-pink-400 font-medium">
                        { format!("C_A(Salida): {:.3} M", ca_out_molar) }
                    </span>
                </div>
            </div>

            <svg viewBox={format!("0 0 {} {}", width, height)} class="w-full h-15 overflow-visible">
                { for axial_t.iter().enumerate().map(|(i, &t)| {
                    let is_hot = i == hot_spot_idx;
                    html! {
                        <circle
                            key={i}
                            cx={format!("{:.2}", get_x(i))}
                            cy={format!("{:.2}", get_y_t(t))}
                            r={if is_hot { "4.5" } else { "2" }}
                            fill={if is_hot { "#f43f5e" } else { "#f59e0b" }}
                            stroke={if is_hot { "#ffffff" } else { "none" }}
                            stroke-width="1.5"
                        />
                    }
                }) }

                <path d={path_t} fill="none" stroke="#f59e0b" stroke-width="2.0" />

                <text
                    x={format!("{:.2}", hot_x)}
                    y={format!("{:.2}", hot_y)}
                    text-anchor="middle"
                    fill="#f43f5e"
                    font-size="9.5"
                    font-weight="700"
                    font-family="system-ui"
                >
                    { format!("HOT SPOT ({:.1} K)", max_t) }
                </text>
            </svg>
        </div>
    }
}
