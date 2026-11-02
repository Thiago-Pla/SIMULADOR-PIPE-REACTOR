use common::protocol::dto::{BatchPhaseDto, ReactorType, TelemetrySample};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlCanvasElement, WheelEvent};
use yew::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "PipeSplash3D"], js_name = init)]
    fn pipe_splash_3d_init(
        canvas: &HtmlCanvasElement,
        container: &Element,
        on_select: &js_sys::Function,
    );

    #[wasm_bindgen(js_namespace = ["window", "PipeSplash3D"], js_name = updateState)]
    fn pipe_splash_3d_update_state(state: &JsValue);

    #[wasm_bindgen(js_namespace = ["window", "PipeSplash3D"], js_name = triggerTurn)]
    fn pipe_splash_3d_trigger_turn(deg: f64);

    #[wasm_bindgen(js_namespace = ["window", "PipeSplash3D"], js_name = resetView)]
    fn pipe_splash_3d_reset_view();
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

#[function_component(ReactorStage3D)]
pub fn reactor_stage_3d(props: &ReactorStage3DProps) -> Html {
    let container_ref = use_node_ref();
    let canvas_ref = use_node_ref();

    {
        let container_ref = container_ref.clone();
        let canvas_ref = canvas_ref.clone();
        let on_select_reactor = props.on_select_reactor.clone();
        let on_toggle_braked = props.on_toggle_carousel_braked.clone();

        use_effect_with((), move |_| {
            let mut closure_holder: Option<Closure<dyn FnMut(String)>> = None;

            if let (Some(canvas), Some(container)) = (
                canvas_ref.cast::<HtmlCanvasElement>(),
                container_ref.cast::<Element>(),
            ) {
                let cb = Closure::wrap(Box::new(move |name: String| {
                    if let Some(kind) = str_to_reactor(&name) {
                        on_select_reactor.emit(kind);
                        on_toggle_braked.emit(true);
                    }
                }) as Box<dyn FnMut(String)>);

                pipe_splash_3d_init(&canvas, &container, cb.as_ref().unchecked_ref());
                closure_holder = Some(cb);
            }

            move || {
                drop(closure_holder);
            }
        });
    }

    {
        let mode = props.mode.clone();
        let selected_reactor = props.selected_reactor;
        let carousel_braked = props.carousel_braked;
        let zoom_state = props.zoom_state;
        let telemetry = props.telemetry.clone();

        use_effect_with(
            (
                mode,
                selected_reactor,
                carousel_braked,
                zoom_state,
                telemetry,
            ),
            move |(mode, selected_reactor, carousel_braked, zoom_state, telemetry)| {
                let obj = js_sys::Object::new();
                let _ = js_sys::Reflect::set(
                    &obj,
                    &JsValue::from_str("mode"),
                    &JsValue::from_str(mode.as_str()),
                );
                let _ = js_sys::Reflect::set(
                    &obj,
                    &JsValue::from_str("selectedReactor"),
                    &JsValue::from_str(reactor_to_str(*selected_reactor)),
                );
                let _ = js_sys::Reflect::set(
                    &obj,
                    &JsValue::from_str("carouselBraked"),
                    &JsValue::from_bool(*carousel_braked),
                );
                let _ = js_sys::Reflect::set(
                    &obj,
                    &JsValue::from_str("zoomState"),
                    &JsValue::from_f64(*zoom_state),
                );

                if let Some(sample) = telemetry {
                    let _ = js_sys::Reflect::set(
                        &obj,
                        &JsValue::from_str("tReal"),
                        &JsValue::from_f64(sample.t_real),
                    );
                    let _ = js_sys::Reflect::set(
                        &obj,
                        &JsValue::from_str("tj"),
                        &JsValue::from_f64(sample.tj),
                    );
                    let batch_lvl = match sample.batch_phase {
                        Some(BatchPhaseDto::Idle) => 0.15,
                        Some(BatchPhaseDto::Charging) => 0.85,
                        Some(BatchPhaseDto::Reacting) => 0.90,
                        Some(BatchPhaseDto::Draining) => 0.25,
                        None => 0.75,
                    };
                    let _ = js_sys::Reflect::set(
                        &obj,
                        &JsValue::from_str("batchLevel"),
                        &JsValue::from_f64(batch_lvl),
                    );

                    if let Some(axial_t) = &sample.axial_t {
                        let arr = js_sys::Array::new();
                        for &t in axial_t {
                            arr.push(&JsValue::from_f64(t));
                        }
                        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("axialT"), &arr);
                    }
                }

                pipe_splash_3d_update_state(&obj.into());
                || ()
            },
        );
    }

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
        let on_zoom_change = props.on_zoom_change.clone();
        Callback::from(move |_: MouseEvent| {
            pipe_splash_3d_reset_view();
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

    let turn_minus_90 = Callback::from(|e: MouseEvent| {
        e.stop_propagation();
        pipe_splash_3d_trigger_turn(-90.0);
    });
    let turn_360 = Callback::from(|e: MouseEvent| {
        e.stop_propagation();
        pipe_splash_3d_trigger_turn(360.0);
    });
    let turn_plus_90 = Callback::from(|e: MouseEvent| {
        e.stop_propagation();
        pipe_splash_3d_trigger_turn(90.0);
    });

    let is_operating = props.mode.as_str() == "operating";
    let zoom_in_active = props.zoom_state >= 1.05;
    let zoom_out_active = props.zoom_state < 0.95;

    html! {
        <div
            ref={container_ref}
            class="relative w-full h-full overflow-hidden select-none cursor-grab active:cursor-grabbing touch-none"
            onwheel={on_wheel}
            ondblclick={on_double_click}
        >
            <canvas ref={canvas_ref} class="absolute inset-0 w-full h-full block" />

            if is_operating {
                <>
                    <div class="absolute left-3 top-1/2 -translate-y-1/2 z-20 flex flex-col gap-2">
                        <button
                            onclick={on_zoom_in}
                            class={classes!(
                                "w-8.5", "h-8.5", "rounded-full", "flex", "items-center", "justify-center",
                                "border", "transition-all", "shadow-sm",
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
                                "border", "transition-all", "shadow-sm",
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

                    <div class="absolute bottom-3 left-1/2 -translate-x-1/2 z-20 flex items-center gap-1 px-3 py-1 bg-[var(--panel)] border border-[var(--line)] rounded-full shadow-lg text-[11px]">
                        <button
                            onclick={turn_minus_90}
                            class="px-2 py-0.5 rounded-md hover:bg-[var(--chip)] transition-colors text-[var(--ink)] font-medium"
                            title="Girar -90°"
                        >
                            { "↺ -90°" }
                        </button>
                        <button
                            onclick={turn_360}
                            class="px-2.5 py-0.5 rounded-md font-bold hover:bg-[var(--chip)] text-sky-400 transition-colors"
                            title="Giro 360°"
                        >
                            { "360°" }
                        </button>
                        <button
                            onclick={turn_plus_90}
                            class="px-2 py-0.5 rounded-md hover:bg-[var(--chip)] transition-colors text-[var(--ink)] font-medium"
                            title="Girar +90°"
                        >
                            { "+90° ↻" }
                        </button>
                    </div>
                </>
            }
        </div>
    }
}
