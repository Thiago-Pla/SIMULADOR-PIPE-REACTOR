//! Componente interactivo WebGL para el escenario 3D de reactores químicos (Three.js r160).
//!
//! Integra la simulación física de Rust con el motor gráfico 3D mediante WebAssembly,
//! garantizando interpolación a 60 fps, corte de inspección, selección interactiva de piezas
//! con telemetría en vivo y liberación determinista de recursos (RAII).

use common::protocol::dto::{BatchPhaseDto, ReactorType, RoomSnapshot, SimSpeed, TelemetrySample};
use pipe_core::model::ReactorParams;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlCanvasElement, WheelEvent};
use yew::prelude::*;

use crate::scene_frame::SceneFrame;

#[wasm_bindgen(module = "/js/reactor_scene.js")]
extern "C" {
    pub type ReactorScene;

    #[wasm_bindgen(constructor, catch)]
    pub fn new(
        canvas: &HtmlCanvasElement,
        container: &Element,
        on_select: &js_sys::Function,
        on_select_part: &js_sys::Function,
    ) -> Result<ReactorScene, JsValue>;

    #[wasm_bindgen(method, js_name = setView)]
    pub fn set_view(this: &ReactorScene, mode: &str, selected: &str, braked: bool, zoom: f64);

    #[wasm_bindgen(method, js_name = setTheme)]
    pub fn set_theme(this: &ReactorScene, m: &str);

    #[wasm_bindgen(method, js_name = setCutaway)]
    pub fn set_cutaway(this: &ReactorScene, on: bool);

    #[wasm_bindgen(method, js_name = setHighlightPart)]
    pub fn set_highlight_part(this: &ReactorScene, part: &str);

    #[wasm_bindgen(method)]
    pub fn turn(this: &ReactorScene, deg: f64);

    #[wasm_bindgen(method, js_name = resetView)]
    pub fn reset_view(this: &ReactorScene);

    #[wasm_bindgen(method, js_name = applyFrame)]
    pub fn apply_frame(this: &ReactorScene, f: &JsValue);

    #[wasm_bindgen(method)]
    pub fn dispose(this: &ReactorScene);
}

/// Contenedor seguro RAII para la escena 3D y sus closures de interacción con JavaScript.
/// Al ejecutarse `drop`, invoca primero `self.scene.dispose()` para cancelar `requestAnimationFrame`
/// y remover listeners antes de liberar los `Closure` de Rust.
struct SceneHandle {
    scene: ReactorScene,
    _on_select: Closure<dyn FnMut(String)>,
    _on_select_part: Closure<dyn FnMut(String)>,
}

impl Drop for SceneHandle {
    fn drop(&mut self) {
        self.scene.dispose();
    }
}

#[derive(Properties, PartialEq, Clone)]
pub struct ReactorStage3DProps {
    #[prop_or(AttrValue::from("gallery"))]
    pub mode: AttrValue,
    #[prop_or(ReactorType::Cstr)]
    pub selected_reactor: ReactorType,
    #[prop_or_default]
    pub on_select_reactor: Callback<ReactorType>,
    #[prop_or(false)]
    pub carousel_braked: bool,
    #[prop_or_default]
    pub on_toggle_carousel_braked: Callback<bool>,
    #[prop_or_default]
    pub telemetry: Option<TelemetrySample>,
    #[prop_or_default]
    pub snapshot: Option<RoomSnapshot>,
    #[prop_or(SimSpeed::X1)]
    pub speed: SimSpeed,
    #[prop_or(AttrValue::from("dusk"))]
    pub light_mode: AttrValue,
    #[prop_or(1.0)]
    pub zoom_state: f64,
    #[prop_or_default]
    pub on_zoom_change: Callback<f64>,
    #[prop_or(false)]
    pub focus_mode: bool,
}

fn reactor_to_str(r: ReactorType) -> &'static str {
    match r {
        ReactorType::Cstr => "cstr",
        ReactorType::Batch => "batch",
        ReactorType::Pfr => "pfr",
    }
}

fn str_to_reactor(s: &str) -> Option<ReactorType> {
    match s {
        "cstr" => Some(ReactorType::Cstr),
        "batch" => Some(ReactorType::Batch),
        "pfr" => Some(ReactorType::Pfr),
        _ => None,
    }
}

fn phase_label(phase: Option<BatchPhaseDto>) -> &'static str {
    match phase {
        Some(BatchPhaseDto::Idle) => "INACTIVO (VACÍO)",
        Some(BatchPhaseDto::Charging) => "CARGANDO REACTIVOS",
        Some(BatchPhaseDto::Reacting) => "REACCIONANDO",
        Some(BatchPhaseDto::Draining) => "DESCARGANDO PRODUCTO",
        None => "CONTINUO",
    }
}

/// Renderiza la tarjeta de inspección interactiva cuando el usuario selecciona una pieza del modelo 3D.
fn render_part_inspector(part: &str, frame: &SceneFrame, on_close: Callback<MouseEvent>) -> Html {
    let (title, subtitle, equation, metrics): (&str, &str, &str, Vec<(&str, String, &str)>) =
        match part {
            "jacket" => (
                "Camisa / Carcasa de Refrigeración",
                "Transferencia de calor convectiva hacia el fluido refrigerante",
                "Q_r = U·A·(T - T_j) + F·ρ·Cp·(T - T_0)",
                vec![
                    (
                        "T_j Refrigerante",
                        format!("{:.1} K ({:.1} °C)", frame.tj_k, frame.tj_k - 273.15),
                        "text-sky-400",
                    ),
                    (
                        "Salto Térmico (T - T_j)",
                        format!("{:+.1} K", frame.t_real_k - frame.tj_k),
                        "text-amber-300",
                    ),
                    (
                        "Calor Removido Q_r",
                        format!("{:.2} kW", frame.q_rem_kw),
                        "text-emerald-400",
                    ),
                    (
                        "Caudal Refrigerante",
                        format!("{:.0}% apertura", frame.valve_pct),
                        "text-[var(--ink)]",
                    ),
                ],
            ),
            "valve" => (
                "Válvula de Control Neumática (PID)",
                "Elemento final de control que regula el caudal de enfriamiento F_j",
                "u(t) = u_bias + K_p · [ e(t) + (1/T_i)∫e dt + T_d·de/dt ]",
                vec![
                    (
                        "Apertura Válvula",
                        format!("{:.1}%", frame.valve_pct),
                        "text-sky-400",
                    ),
                    (
                        "Consigna (Setpoint)",
                        format!("{:.1} K", frame.t_sp_k),
                        "text-amber-300",
                    ),
                    (
                        "Error de Control (T_med - SP)",
                        format!("{:+.2} K", frame.t_meas_k - frame.t_sp_k),
                        if (frame.t_meas_k - frame.t_sp_k).abs() > 3.0 {
                            "text-rose-400"
                        } else {
                            "text-emerald-400"
                        },
                    ),
                    (
                        "Flujo Normalizado",
                        format!("{:.2} u.r.", frame.coolant_flow),
                        "text-[var(--ink)]",
                    ),
                ],
            ),
            "thermometer" => (
                "Termopozo y Sensor RTD Pt100",
                "Medición con retardo dinámico de primer orden y ruido gaussiano",
                "τ_s · dT_med/dt = T_real - T_med + η(t)",
                vec![
                    (
                        "T_medida (Sensor RTD)",
                        format!("{:.2} K", frame.t_meas_k),
                        "text-amber-300",
                    ),
                    (
                        "T_real (Fluido Interno)",
                        format!("{:.2} K", frame.t_real_k),
                        "text-rose-300",
                    ),
                    (
                        "Desfase Dinámico (Lag)",
                        format!("{:+.2} K", frame.t_real_k - frame.t_meas_k),
                        "text-sky-400",
                    ),
                    (
                        "Aguja Setpoint (Anillo)",
                        format!("{:.1} K", frame.t_sp_k),
                        "text-emerald-400",
                    ),
                ],
            ),
            "agitator" => (
                "Motorreductor e Impulsor de Mezcla",
                "Agitación mecánica axial/radial y diagnóstico numérico del solver",
                "ω = ω_nom · f_fase · f_speed",
                vec![
                    (
                        "Régimen de Giro",
                        format!(
                            "{:.0}% ({:.0} RPM)",
                            frame.agitator * 100.0,
                            frame.agitator * 150.0
                        ),
                        "text-sky-400",
                    ),
                    (
                        "Nivel de Llenado",
                        format!("{:.0}%", frame.fill_target * 100.0),
                        "text-emerald-400",
                    ),
                    (
                        "Estado de Fase",
                        phase_label(frame.phase).to_string(),
                        "text-amber-300",
                    ),
                    (
                        "Solver RK45",
                        if frame.stiffness {
                            "ALERTA RIGIDEZ".to_string()
                        } else {
                            "ESTABLE (OK)".to_string()
                        },
                        if frame.stiffness {
                            "text-rose-400"
                        } else {
                            "text-emerald-400"
                        },
                    ),
                ],
            ),
            "feed" => (
                "Tuberías de Alimentación y Descarga",
                "Corrientes de entrada de reactivos (A+B) y salida de producto (P)",
                "τ = V / F   |   F_in · C_A0 → F_out · C_A",
                vec![
                    (
                        "Caudal Alimentación F",
                        format!(
                            "{:.4} m³/s ({:.1} L/s)",
                            frame.f_m3_s,
                            frame.f_m3_s * 1000.0
                        ),
                        "text-sky-400",
                    ),
                    (
                        "Tiempo Residencia τ",
                        if frame.residence_s > 0.0 {
                            format!("{:.1} s", frame.residence_s)
                        } else {
                            "Lote Cerrado (Batch)".to_string()
                        },
                        "text-amber-300",
                    ),
                    (
                        "Conc. Entrada C_A0",
                        format!("{:.0} mol/m³", frame.ca0_mol_m3),
                        "text-emerald-400",
                    ),
                    (
                        "Temp. Entrada T_0",
                        format!("{:.1} K", frame.t0_k),
                        "text-[var(--ink)]",
                    ),
                ],
            ),
            "hotspot" => (
                "Anillo de Punto Caliente Axial (Hot-Spot)",
                "Zona de máxima generación exotérmica en el haz multitubular PFR",
                "∂T/∂t = -v·∂T/∂z + (-ΔH·r)/(ρ·Cp) - U·a·(T - T_j)/(ρ·Cp)",
                vec![
                    (
                        "Celda Axial Crítica",
                        frame.hot_spot.map_or("Sin pico (>8 K)".to_string(), |idx| {
                            format!(
                                "Celda #{} / 20 (z/L = {:.2})",
                                idx + 1,
                                (idx as f64 + 0.5) / 20.0
                            )
                        }),
                        "text-rose-400",
                    ),
                    (
                        "T_máx en Hot-Spot",
                        format!(
                            "{:.1} K ({:.1} °C)",
                            frame.hot_spot_temp_k,
                            frame.hot_spot_temp_k - 273.15
                        ),
                        "text-amber-300",
                    ),
                    (
                        "Sobretemperatura (T_máx - T_0)",
                        format!("{:+.1} K", frame.hot_spot_temp_k - frame.t0_k),
                        "text-rose-300",
                    ),
                    (
                        "Conversión Salida X_A",
                        format!("{:.1}%", frame.conversion * 100.0),
                        "text-emerald-400",
                    ),
                ],
            ),
            _ => (
                if frame.reactor == ReactorType::Pfr {
                    "Haz Multitubular Reactivo (19 Tubos × 20 Celdas)"
                } else {
                    "Cámara de Reacción Química (Mezcla A + B → P)"
                },
                "Cinética de Arrhenius de 2.º orden y balance energético acoplado",
                "r = k_0 · exp(-E_a / R·T) · C_A · C_B   |   Q_g = (-ΔH) · r · V",
                vec![
                    (
                        "Conversión Química X_A",
                        format!("{:.1}%", frame.conversion * 100.0),
                        "text-emerald-400",
                    ),
                    (
                        "Concentraciones C_A / C_B",
                        format!("{:.0} / {:.0} mol/m³", frame.ca_mol_m3, frame.cb_mol_m3),
                        "text-sky-400",
                    ),
                    (
                        "Velocidad Reacción r",
                        format!("{:.2} mol/(m³·s)", frame.reaction_rate),
                        "text-amber-300",
                    ),
                    (
                        "Calor Generado Q_g vs Q_r",
                        format!("{:.1} kW / {:.1} kW", frame.q_gen_kw, frame.q_rem_kw),
                        if frame.q_gen_kw > frame.q_rem_kw * 1.15 {
                            "text-rose-400"
                        } else {
                            "text-[var(--ink)]"
                        },
                    ),
                ],
            ),
        };

    html! {
        <div
            onclick={Callback::from(|e: MouseEvent| e.stop_propagation())}
            class="absolute bottom-14 left-3 z-20 w-80 bg-[var(--panel)]/95 backdrop-blur-md border border-sky-500/40 rounded-xl p-3 shadow-2xl text-xs"
        >
            <div class="flex items-start justify-between gap-2 mb-1.5">
                <div>
                    <div class="flex items-center gap-1.5">
                        <span class="w-2 h-2 rounded-full bg-sky-400 animate-pulse" />
                        <span class="text-[9.5px] uppercase tracking-wider font-bold text-sky-400">
                            { "Inspección Interactiva 3D" }
                        </span>
                    </div>
                    <h3 class="text-xs font-bold text-[var(--ink)] mt-0.5">{ title }</h3>
                    <p class="text-[10px] text-[var(--muted)] leading-snug">{ subtitle }</p>
                </div>
                <button
                    onclick={on_close}
                    class="px-1.5 py-0.5 rounded bg-[var(--chip)] hover:bg-rose-500/20 text-[var(--muted)] hover:text-rose-300 border border-[var(--line)] text-[10px] cursor-pointer"
                    title="Cerrar inspector"
                >
                    { "✕" }
                </button>
            </div>

            <div class="font-mono text-[9.5px] px-2 py-1 rounded bg-[var(--bg)] text-sky-300 border border-[var(--line)] mb-2 overflow-x-auto whitespace-nowrap">
                { equation }
            </div>

            <div class="grid grid-cols-2 gap-1.5">
                {
                    for metrics.into_iter().map(|(label, val, color_cls)| html! {
                        <div class="bg-[var(--chip)] px-2 py-1.5 rounded-lg border border-[var(--line)]">
                            <div class="text-[9px] text-[var(--muted)]">{ label }</div>
                            <div class={classes!("font-mono", "font-bold", "text-[11px]", "mt-0.5", color_cls)}>
                                { val }
                            </div>
                        </div>
                    })
                }
            </div>
        </div>
    }
}

#[function_component(ReactorStage3D)]
pub fn reactor_stage_3d(props: &ReactorStage3DProps) -> Html {
    let container_ref = use_node_ref();
    let canvas_ref = use_node_ref();
    let scene_ref = use_mut_ref(|| None::<SceneHandle>);
    let webgl_error = use_state(|| false);
    let cutaway_toggle = use_state(|| false);
    let inspected_part = use_state(|| Option::<String>::None);

    // Mantener callbacks frescos en referencias mutables para que los closures de JS nunca queden obsoletos
    let on_select_cb_ref = use_mut_ref(|| props.on_select_reactor.clone());
    *on_select_cb_ref.borrow_mut() = props.on_select_reactor.clone();

    let on_braked_cb_ref = use_mut_ref(|| props.on_toggle_carousel_braked.clone());
    *on_braked_cb_ref.borrow_mut() = props.on_toggle_carousel_braked.clone();

    let is_operating = props.mode.as_str() == "operating";
    let is_cutaway = is_operating && (*cutaway_toggle || props.zoom_state > 2.0);

    // Construir el cuadro físico-visual determinista a partir de la simulación actual
    let params = ReactorParams::reference();
    let frame = match &props.telemetry {
        Some(sample) => SceneFrame::from_live(
            props.selected_reactor,
            sample,
            props.snapshot.as_ref(),
            props.speed,
            &params,
        ),
        None => SceneFrame::demo(props.selected_reactor),
    };

    // Resetear visión interior e inspector al volver a la galería o cambiar de reactor
    {
        let cutaway_toggle = cutaway_toggle.clone();
        let inspected_part = inspected_part.clone();
        let scene_ref = scene_ref.clone();
        let mode = props.mode.clone();
        let reactor = props.selected_reactor;
        use_effect_with((mode, reactor), move |(m, _)| {
            if m.as_str() == "gallery" {
                cutaway_toggle.set(false);
            }
            inspected_part.set(None);
            if let Some(h) = scene_ref.borrow().as_ref() {
                h.scene.set_highlight_part("");
            }
            || ()
        });
    }

    // 1. Inicialización de Three.js y liberación RAII garantizada al desmontar
    {
        let container_ref = container_ref.clone();
        let canvas_ref = canvas_ref.clone();
        let scene_ref = scene_ref.clone();
        let on_select_cb_ref = on_select_cb_ref.clone();
        let on_braked_cb_ref = on_braked_cb_ref.clone();
        let inspected_part = inspected_part.clone();
        let webgl_error = webgl_error.clone();

        use_effect_with((), move |_| {
            if let (Some(canvas), Some(container)) = (
                canvas_ref.cast::<HtmlCanvasElement>(),
                container_ref.cast::<Element>(),
            ) {
                let cb_select = Closure::wrap(Box::new(move |name: String| {
                    if let Some(kind) = str_to_reactor(&name) {
                        on_select_cb_ref.borrow().emit(kind);
                        on_braked_cb_ref.borrow().emit(true);
                    }
                }) as Box<dyn FnMut(String)>);

                let cb_part = Closure::wrap(Box::new(move |part: String| {
                    if part.is_empty() {
                        inspected_part.set(None);
                    } else {
                        inspected_part.set(Some(part));
                    }
                }) as Box<dyn FnMut(String)>);

                match ReactorScene::new(
                    &canvas,
                    &container,
                    cb_select.as_ref().unchecked_ref(),
                    cb_part.as_ref().unchecked_ref(),
                ) {
                    Ok(scene) => {
                        *scene_ref.borrow_mut() = Some(SceneHandle {
                            scene,
                            _on_select: cb_select,
                            _on_select_part: cb_part,
                        });
                    }
                    Err(_) => {
                        webgl_error.set(true);
                    }
                }
            }

            move || {
                scene_ref.borrow_mut().take();
            }
        });
    }

    // 2. Modos de visualización (Galería vs Operando, Zoom y Corte de Inspección)
    {
        let scene_ref = scene_ref.clone();
        let mode = props.mode.clone();
        let selected_reactor = props.selected_reactor;
        let carousel_braked = props.carousel_braked;
        let zoom_state = props.zoom_state;

        use_effect_with(
            (
                mode,
                selected_reactor,
                carousel_braked,
                zoom_state,
                is_cutaway,
            ),
            move |(mode, selected_reactor, carousel_braked, zoom_state, is_cutaway)| {
                if let Some(h) = scene_ref.borrow().as_ref() {
                    h.scene.set_view(
                        mode.as_str(),
                        reactor_to_str(*selected_reactor),
                        *carousel_braked,
                        *zoom_state,
                    );
                    h.scene.set_cutaway(*is_cutaway);
                }
                || ()
            },
        );
    }

    // 3. Tema visual (Day / Dusk)
    {
        let scene_ref = scene_ref.clone();
        let light_mode = props.light_mode.clone();

        use_effect_with(light_mode, move |mode| {
            if let Some(h) = scene_ref.borrow().as_ref() {
                h.scene.set_theme(mode.as_str());
            }
            || ()
        });
    }

    // 4. Sincronización continua de física y telemetría (SceneFrame: PartialEq)
    {
        let scene_ref = scene_ref.clone();
        let frame_dep = frame.clone();

        use_effect_with(frame_dep, move |f| {
            if let Some(h) = scene_ref.borrow().as_ref() {
                h.scene.apply_frame(&f.to_js());
            }
            || ()
        });
    }

    // Callbacks de cámara e interacción
    let on_wheel = {
        let zoom_state = props.zoom_state;
        let on_zoom_change = props.on_zoom_change.clone();
        Callback::from(move |e: WheelEvent| {
            e.prevent_default();
            let factor = (-e.delta_y() * 0.0016).exp();
            let new_zoom = (zoom_state * factor).clamp(0.55, 3.4);
            let rounded = (new_zoom * 100.0).round() / 100.0;
            on_zoom_change.emit(rounded);
        })
    };

    let on_double_click = {
        let scene_ref = scene_ref.clone();
        let on_zoom_change = props.on_zoom_change.clone();
        Callback::from(move |_: MouseEvent| {
            if let Some(h) = scene_ref.borrow().as_ref() {
                h.scene.reset_view();
            }
            on_zoom_change.emit(1.0);
        })
    };

    let on_zoom_in = {
        let zoom_state = props.zoom_state;
        let on_zoom_change = props.on_zoom_change.clone();
        Callback::from(move |e: MouseEvent| {
            e.stop_propagation();
            on_zoom_change.emit((zoom_state * 1.35).min(3.4));
        })
    };

    let on_zoom_out = {
        let zoom_state = props.zoom_state;
        let on_zoom_change = props.on_zoom_change.clone();
        Callback::from(move |e: MouseEvent| {
            e.stop_propagation();
            on_zoom_change.emit((zoom_state / 1.35).max(0.55));
        })
    };

    let turn_minus_90 = {
        let scene_ref = scene_ref.clone();
        Callback::from(move |e: MouseEvent| {
            e.stop_propagation();
            if let Some(h) = scene_ref.borrow().as_ref() {
                h.scene.turn(-90.0);
            }
        })
    };

    let turn_360 = {
        let scene_ref = scene_ref.clone();
        Callback::from(move |e: MouseEvent| {
            e.stop_propagation();
            if let Some(h) = scene_ref.borrow().as_ref() {
                h.scene.turn(360.0);
            }
        })
    };

    let turn_plus_90 = {
        let scene_ref = scene_ref.clone();
        Callback::from(move |e: MouseEvent| {
            e.stop_propagation();
            if let Some(h) = scene_ref.borrow().as_ref() {
                h.scene.turn(90.0);
            }
        })
    };

    let toggle_cutaway = {
        let cutaway_toggle = cutaway_toggle.clone();
        Callback::from(move |e: MouseEvent| {
            e.stop_propagation();
            cutaway_toggle.set(!*cutaway_toggle);
        })
    };

    let select_part_btn = |part_key: &'static str| {
        let inspected_part = inspected_part.clone();
        let scene_ref = scene_ref.clone();
        Callback::from(move |e: MouseEvent| {
            e.stop_propagation();
            let next = if inspected_part.as_deref() == Some(part_key) {
                None
            } else {
                Some(part_key.to_string())
            };
            if let Some(h) = scene_ref.borrow().as_ref() {
                h.scene.set_highlight_part(next.as_deref().unwrap_or(""));
            }
            inspected_part.set(next);
        })
    };

    let on_close_inspector = {
        let inspected_part = inspected_part.clone();
        let scene_ref = scene_ref.clone();
        Callback::from(move |e: MouseEvent| {
            e.stop_propagation();
            if let Some(h) = scene_ref.borrow().as_ref() {
                h.scene.set_highlight_part("");
            }
            inspected_part.set(None);
        })
    };

    let zoom_in_active = props.zoom_state >= 1.05;
    let zoom_out_active = props.zoom_state < 0.95;
    let reaction_part_key = if props.selected_reactor == ReactorType::Pfr {
        "tubes"
    } else {
        "vessel"
    };

    html! {
        <div
            ref={container_ref}
            class="reactor-viewport relative w-full h-full overflow-hidden select-none cursor-grab active:cursor-grabbing touch-none"
            onwheel={on_wheel}
            ondblclick={on_double_click}
        >
            <canvas ref={canvas_ref} class="absolute inset-0 w-full h-full block" />

            if *webgl_error {
                <div class="absolute inset-0 flex items-center justify-center bg-black/70 text-white p-4 text-center text-sm z-30">
                    <div>
                        <p class="font-bold text-amber-400 mb-1">{ "WebGL no disponible o aceleración por hardware desactivada" }</p>
                        <p class="text-xs text-gray-300">{ "Verifique la configuración gráfica de su navegador para interactuar con el reactor en 3D." }</p>
                    </div>
                </div>
            }

            if is_operating {
                <>
                    // Barra superior HUD: chips interactivos vinculados a cada subsistema 3D y valores en vivo
                    <div class="absolute top-3 left-3 right-3 z-20 flex flex-wrap items-center justify-between gap-2 pointer-events-none">
                        <div class="flex flex-wrap items-center gap-1.5 pointer-events-auto">
                            <button
                                onclick={select_part_btn(reaction_part_key)}
                                class={classes!(
                                    "px-2.5", "py-1", "rounded-full", "text-[10.5px]", "font-mono", "border", "shadow-sm", "transition-all", "cursor-pointer", "flex", "items-center", "gap-1.5",
                                    if inspected_part.as_deref() == Some(reaction_part_key) {
                                        "bg-emerald-500/25 text-emerald-300 border-emerald-400 ring-1 ring-emerald-400/40"
                                    } else {
                                        "bg-[var(--panel)]/90 text-[var(--ink)] border-[var(--line)] hover:border-emerald-400/60"
                                    }
                                )}
                                title="Clic para inspeccionar la cámara de reacción y cinética en 3D"
                            >
                                <span class="w-2 h-2 rounded-full bg-emerald-400" />
                                <span>{ format!("X_A: {:.1}%", frame.conversion * 100.0) }</span>
                                <span class="text-[var(--muted)]">{ "|" }</span>
                                <span class="text-amber-300">{ format!("r: {:.1}", frame.reaction_rate) }</span>
                            </button>

                            <button
                                onclick={select_part_btn("thermometer")}
                                class={classes!(
                                    "px-2.5", "py-1", "rounded-full", "text-[10.5px]", "font-mono", "border", "shadow-sm", "transition-all", "cursor-pointer",
                                    if inspected_part.as_deref() == Some("thermometer") {
                                        "bg-amber-500/25 text-amber-200 border-amber-400 ring-1 ring-amber-400/40"
                                    } else {
                                        "bg-[var(--panel)]/90 text-[var(--ink)] border-[var(--line)] hover:border-amber-400/60"
                                    }
                                )}
                                title="Clic para inspeccionar el termómetro RTD y retardo del sensor en 3D"
                            >
                                { format!("T: {:.1} K (SP {:.0} K)", frame.t_real_k, frame.t_sp_k) }
                            </button>

                            <button
                                onclick={select_part_btn("jacket")}
                                class={classes!(
                                    "px-2.5", "py-1", "rounded-full", "text-[10.5px]", "font-mono", "border", "shadow-sm", "transition-all", "cursor-pointer",
                                    if inspected_part.as_deref() == Some("jacket") {
                                        "bg-sky-500/25 text-sky-200 border-sky-400 ring-1 ring-sky-400/40"
                                    } else {
                                        "bg-[var(--panel)]/90 text-[var(--ink)] border-[var(--line)] hover:border-sky-400/60"
                                    }
                                )}
                                title="Clic para inspeccionar la camisa de refrigeración y balance térmico Q_g/Q_r"
                            >
                                { format!("T_j: {:.1} K | Q_g/Q_r: {:.1}/{:.1} kW", frame.tj_k, frame.q_gen_kw, frame.q_rem_kw) }
                            </button>

                            <button
                                onclick={select_part_btn("valve")}
                                class={classes!(
                                    "px-2.5", "py-1", "rounded-full", "text-[10.5px]", "font-mono", "border", "shadow-sm", "transition-all", "cursor-pointer",
                                    if inspected_part.as_deref() == Some("valve") {
                                        "bg-sky-500/25 text-sky-200 border-sky-400 ring-1 ring-sky-400/40"
                                    } else {
                                        "bg-[var(--panel)]/90 text-[var(--ink)] border-[var(--line)] hover:border-sky-400/60"
                                    }
                                )}
                                title="Clic para inspeccionar la válvula de control PID en 3D"
                            >
                                { format!("Válvula PID: {:.0}%", frame.valve_pct) }
                            </button>

                            <button
                                onclick={select_part_btn("feed")}
                                class={classes!(
                                    "px-2.5", "py-1", "rounded-full", "text-[10.5px]", "font-mono", "border", "shadow-sm", "transition-all", "cursor-pointer",
                                    if inspected_part.as_deref() == Some("feed") {
                                        "bg-sky-500/25 text-sky-200 border-sky-400 ring-1 ring-sky-400/40"
                                    } else {
                                        "bg-[var(--panel)]/90 text-[var(--ink)] border-[var(--line)] hover:border-sky-400/60"
                                    }
                                )}
                                title="Clic para inspeccionar alimentación, descarga y tiempo de residencia τ"
                            >
                                {
                                    if props.selected_reactor == ReactorType::Batch {
                                        format!("Lote: {} ({:.0}%)", phase_label(frame.phase), frame.fill_target * 100.0)
                                    } else {
                                        format!("τ: {:.0} s | F: {:.1} L/s", frame.residence_s, frame.f_m3_s * 1000.0)
                                    }
                                }
                            </button>

                            if props.selected_reactor != ReactorType::Pfr {
                                <button
                                    onclick={select_part_btn("agitator")}
                                    class={classes!(
                                        "px-2.5", "py-1", "rounded-full", "text-[10.5px]", "font-mono", "border", "shadow-sm", "transition-all", "cursor-pointer",
                                        if inspected_part.as_deref() == Some("agitator") {
                                            "bg-amber-500/25 text-amber-200 border-amber-400 ring-1 ring-amber-400/40"
                                        } else if frame.stiffness {
                                            "bg-rose-500/25 text-rose-200 border-rose-400 animate-pulse"
                                        } else {
                                            "bg-[var(--panel)]/90 text-[var(--ink)] border-[var(--line)] hover:border-amber-400/60"
                                        }
                                    )}
                                    title="Clic para inspeccionar el agitador mecánico y el estado del solver RK45"
                                >
                                    {
                                        if frame.stiffness {
                                            "⚠ Solver RK45: Rigidez".to_string()
                                        } else {
                                            format!("Agitador: {:.0} RPM", frame.agitator * 150.0)
                                        }
                                    }
                                </button>
                            }

                            if props.selected_reactor == ReactorType::Pfr && frame.hot_spot.is_some() {
                                <button
                                    onclick={select_part_btn("hotspot")}
                                    class="px-2.5 py-1 rounded-full text-[10.5px] font-mono font-bold bg-rose-500/25 text-rose-200 border border-rose-400 animate-pulse cursor-pointer"
                                    title="Clic para inspeccionar el Hot-Spot axial en el haz tubular"
                                >
                                    { format!("🔥 Hot-Spot Celda #{} ({:.1} K)", frame.hot_spot.unwrap_or(0) + 1, frame.hot_spot_temp_k) }
                                </button>
                            }

                            if frame.runaway_risk > 0.45 {
                                <span class="px-2.5 py-1 rounded-full text-[10.5px] font-bold bg-rose-600/30 text-rose-200 border border-rose-500 animate-pulse">
                                    { "⚠ RIESGO RUNAWAY TÉRMICO" }
                                </span>
                            }

                            if frame.boiling > 0.15 {
                                <span class="px-2.5 py-1 rounded-full text-[10.5px] font-semibold bg-amber-500/25 text-amber-200 border border-amber-400">
                                    { "🫧 EBULLICIÓN ACTIVA" }
                                </span>
                            }
                        </div>

                        <div class="pointer-events-auto">
                            <button
                                onclick={toggle_cutaway.clone()}
                                class={if is_cutaway {
                                    "px-3 py-1 rounded-full text-[11px] font-semibold transition-all cursor-pointer flex items-center gap-1.5 border shadow-md bg-sky-500 text-white border-sky-400 ring-2 ring-sky-300/40"
                                } else {
                                    "px-3 py-1 rounded-full text-[11px] font-semibold transition-all cursor-pointer flex items-center gap-1.5 border shadow-md bg-[var(--panel)] text-[var(--ink)] border-[var(--line)] hover:border-sky-400 hover:text-sky-400"
                                }}
                                title="Alternar corte de visión interior para ver especies químicas (A + B → P)"
                            >
                                <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                    <path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
                                    <circle cx="12" cy="12" r="3" />
                                </svg>
                                <span>{ if is_cutaway { "Visión Interior: ON" } else { "Visión Interior" } }</span>
                            </button>
                        </div>
                    </div>

                    // Tarjeta flotante de inspección de pieza 3D (se abre al hacer clic en una parte del reactor 3D o chip HUD)
                    {
                        if let Some(part) = inspected_part.as_ref() {
                            render_part_inspector(part, &frame, on_close_inspector)
                        } else {
                            html! {
                                <div class="absolute bottom-14 left-3 z-10 pointer-events-none px-2.5 py-1 rounded-lg bg-[var(--panel)]/75 border border-[var(--line)] text-[10px] text-[var(--muted)]">
                                    { "💡 Hacé clic en cualquier pieza del reactor 3D (válvula, camisa, termómetro, cañerías, tanque) para inspeccionar sus valores en vivo." }
                                </div>
                            }
                        }
                    }

                    // Controles laterales de Zoom
                    <div class="absolute left-3 top-1/2 -translate-y-1/2 z-20 flex flex-col gap-2">
                        <button
                            onclick={on_zoom_in}
                            class={classes!(
                                "w-8.5", "h-8.5", "rounded-full", "flex", "items-center", "justify-center",
                                "border", "transition-all", "shadow-sm", "cursor-pointer",
                                if zoom_in_active {
                                    "bg-sky-500 text-white border-sky-400"
                                } else {
                                    "bg-[var(--panel)] text-[var(--ink)] border-[var(--line)] hover:border-sky-400"
                                }
                            )}
                            title="Acercar (Zoom In)"
                        >
                            <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                                <circle cx="11" cy="11" r="7" />
                                <line x1="21" y1="21" x2="16.65" y2="16.65" />
                                <line x1="11" y1="8" x2="11" y2="14" />
                                <line x1="8" y1="11" x2="14" y2="11" />
                            </svg>
                        </button>

                        <button
                            onclick={on_zoom_out}
                            class={classes!(
                                "w-8.5", "h-8.5", "rounded-full", "flex", "items-center", "justify-center",
                                "border", "transition-all", "shadow-sm", "cursor-pointer",
                                if zoom_out_active {
                                    "bg-sky-500 text-white border-sky-400"
                                } else {
                                    "bg-[var(--panel)] text-[var(--ink)] border-[var(--line)] hover:border-sky-400"
                                }
                            )}
                            title="Alejar (Zoom Out)"
                        >
                            <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                                <circle cx="11" cy="11" r="7" />
                                <line x1="21" y1="21" x2="16.65" y2="16.65" />
                                <line x1="8" y1="11" x2="14" y2="11" />
                            </svg>
                        </button>
                    </div>

                    // Barra inferior de rotación y corte
                    <div class="absolute bottom-3 left-1/2 -translate-x-1/2 z-20 flex items-center gap-1.5 px-3 py-1 bg-[var(--panel)] border border-[var(--line)] rounded-full shadow-lg text-[11px]">
                        <button
                            onclick={turn_minus_90}
                            class="px-2 py-0.5 rounded-md hover:bg-[var(--chip)] transition-colors text-[var(--ink)] font-medium cursor-pointer"
                            title="Girar -90°"
                        >
                            { "↺ -90°" }
                        </button>
                        <button
                            onclick={turn_360}
                            class="px-2.5 py-0.5 rounded-md font-bold hover:bg-[var(--chip)] text-sky-400 transition-colors cursor-pointer"
                            title="Giro 360°"
                        >
                            { "360°" }
                        </button>
                        <button
                            onclick={turn_plus_90}
                            class="px-2 py-0.5 rounded-md hover:bg-[var(--chip)] transition-colors text-[var(--ink)] font-medium cursor-pointer"
                            title="Girar +90°"
                        >
                            { "+90° ↻" }
                        </button>

                        <div class="h-3.5 w-px bg-[var(--line)] mx-0.5" />

                        <button
                            onclick={toggle_cutaway}
                            class={if is_cutaway {
                                "px-2.5 py-0.5 rounded-md font-semibold transition-all cursor-pointer flex items-center gap-1.5 shadow-sm bg-sky-500 text-white ring-1 ring-sky-300"
                            } else {
                                "px-2.5 py-0.5 rounded-md font-semibold transition-all cursor-pointer flex items-center gap-1.5 shadow-sm text-[var(--ink)] hover:bg-[var(--chip)] hover:text-sky-400"
                            }}
                            title="Alternar visión interior para ver la mezcla de componentes"
                        >
                            <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                <path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
                                <circle cx="12" cy="12" r="3" />
                            </svg>
                            <span>{ if is_cutaway { "Visión Interior: ON" } else { "Visión Interior" } }</span>
                        </button>
                    </div>
                </>
            }
        </div>
    }
}
