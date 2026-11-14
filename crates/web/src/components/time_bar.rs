//! Componente de Barra Superior de Control de Tiempo y Velocidades.

use common::protocol::dto::{ReactorType, SimSpeed};
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;
use yew::prelude::*;

pub const SPEEDS: [(SimSpeed, &str); 4] = [
    (SimSpeed::X1, "×1"),
    (SimSpeed::X5, "×5"),
    (SimSpeed::X10, "×10"),
    (SimSpeed::X50, "×50"),
];

/// Propiedades del componente `TimeBar`.
#[derive(Properties, PartialEq, Clone)]
pub struct TimeBarProps {
    pub selected_reactor: ReactorType,
    #[prop_or_default]
    pub room_id: AttrValue,
    #[prop_or(SimSpeed::Paused)]
    pub speed: SimSpeed,
    #[prop_or_default]
    pub sim_time: f64,
    #[prop_or_default]
    pub focus_mode: bool,
    #[prop_or(true)]
    pub show_left_panel: bool,
    #[prop_or(true)]
    pub show_right_panel: bool,

    /// Transporte activo efectivo: `true` si la simulación opera conectada al servidor
    /// en modo multiusuario/online, `false` si opera en modo local dentro de WASM.
    #[prop_or(false)]
    pub is_online: bool,

    /// Estado de apertura del panel lateral de actividad multiusuario (`RoomActivityStack`).
    #[prop_or(false)]
    pub activity_open: bool,

    /// Callback disparado al hacer clic en el botón de alternancia del panel de actividad multiusuario.
    #[prop_or_default]
    pub on_toggle_activity: Callback<()>,

    #[prop_or_default]
    pub on_speed_change: Callback<SimSpeed>,
    #[prop_or_default]
    pub on_rewind: Callback<f64>,
    #[prop_or_default]
    pub on_go_to_lobby: Callback<()>,
    #[prop_or_default]
    pub on_export_csv: Callback<()>,
    #[prop_or_default]
    pub on_toggle_focus: Callback<()>,
    #[prop_or_default]
    pub on_toggle_left_panel: Callback<()>,
    #[prop_or_default]
    pub on_toggle_right_panel: Callback<()>,
    #[prop_or(false)]
    pub has_alarm: bool,
    #[prop_or_default]
    pub children: Children,
}

pub fn reactor_badge_info(reactor: ReactorType) -> (&'static str, &'static str) {
    match reactor {
        ReactorType::Cstr => ("CSTR", "#10b981"),
        ReactorType::Batch => ("BATCH", "#ec4899"),
        ReactorType::Pfr => ("PFR", "#f59e0b"),
    }
}

/// Normaliza y sanea un código de sala para su inclusión segura en la query string.
/// Si el código incluye el prefijo '#' (ej. "#RX-4829"), se descarta dicho prefijo.
/// Conserva caracteres alfanuméricos, guiones y guiones bajos; cualquier otro carácter se escapa en formato `%XX`.
#[must_use]
pub fn normalize_room_code(code: &str) -> String {
    let trimmed = code.trim().trim_start_matches('#');
    let mut normalized = String::with_capacity(trimmed.len());
    for byte in trimmed.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' => {
                normalized.push(byte as char);
            }
            _ => {
                use core::fmt::Write;
                let _ = write!(normalized, "%{:02X}", byte);
            }
        }
    }
    normalized
}

/// Construye el enlace de invitación para una sala determinada.
/// Si `origin` está disponible y no está vacío, construye `{origin}/?room={escaped_code}`.
/// De lo contrario, utiliza como fallback `http://localhost:8080/?room={escaped_code}`.
#[must_use]
pub fn build_invite_link(origin: Option<&str>, room_code: &str) -> String {
    let escaped_code = normalize_room_code(room_code);
    let base = match origin {
        Some(o) if !o.trim().is_empty() => o.trim().trim_end_matches('/'),
        _ => "http://localhost:8080",
    };
    format!("{base}/?room={escaped_code}")
}

/// Devuelve la tupla `(etiqueta, clases_css, color_indicador)` para el badge de transporte accesible.
#[must_use]
pub fn transport_badge_info(is_online: bool) -> (&'static str, &'static str, &'static str) {
    if is_online {
        (
            "ONLINE",
            "bg-emerald-500/15 text-emerald-400 border-emerald-500/40",
            "#10b981",
        )
    } else {
        (
            "LOCAL",
            "bg-slate-500/15 text-slate-300 border-slate-500/40",
            "#94a3b8",
        )
    }
}

/// Barra superior de control del simulador.
#[function_component(TimeBar)]
pub fn time_bar(props: &TimeBarProps) -> Html {
    let (reactor_label, reactor_color) = reactor_badge_info(props.selected_reactor);
    let is_paused = props.speed == SimSpeed::Paused;
    let is_online = props.is_online;

    let copied = use_state(|| false);
    let show_fallback_modal = use_state(|| false);
    let fallback_link = use_state(String::new);

    // Timeout con cancelación segura si el componente se desmonta antes de los 2 s.
    {
        let copied = copied.clone();
        use_effect_with(*copied, move |&is_copied| {
            let mut timeout_handle = None;
            if is_copied {
                let copied = copied.clone();
                timeout_handle = Some(gloo_timers::callback::Timeout::new(2000, move || {
                    copied.set(false);
                }));
            }
            move || {
                if let Some(t) = timeout_handle {
                    t.cancel();
                }
            }
        });
    }

    let on_toggle_play_pause = {
        let cb = props.on_speed_change.clone();
        Callback::from(move |_| {
            if is_paused {
                cb.emit(SimSpeed::X1);
            } else {
                cb.emit(SimSpeed::Paused);
            }
        })
    };

    let on_copy_link = {
        let copied = copied.clone();
        let show_fallback = show_fallback_modal.clone();
        let fallback_val = fallback_link.clone();
        let room_code = props.room_id.to_string();

        Callback::from(move |_| {
            let origin = web_sys::window().and_then(|w| w.location().origin().ok());
            let link = build_invite_link(origin.as_deref(), &room_code);

            let copied = copied.clone();
            let show_fallback = show_fallback.clone();
            let fallback_val = fallback_val.clone();

            #[cfg(target_arch = "wasm32")]
            {
                if let Some(win) = web_sys::window() {
                    let nav = win.navigator();
                    let clipboard = nav.clipboard();
                    let promise = clipboard.write_text(&link);

                    let cb_ok =
                        wasm_bindgen::closure::Closure::<dyn FnMut(wasm_bindgen::JsValue)>::new({
                            let copied = copied.clone();
                            move |_: wasm_bindgen::JsValue| {
                                copied.set(true);
                            }
                        });
                    let cb_err =
                        wasm_bindgen::closure::Closure::<dyn FnMut(wasm_bindgen::JsValue)>::new({
                            let show_fallback = show_fallback.clone();
                            let fallback_val = fallback_val.clone();
                            let link = link.clone();
                            move |_: wasm_bindgen::JsValue| {
                                fallback_val.set(link.clone());
                                show_fallback.set(true);
                            }
                        });

                    let _ = promise.then2(&cb_ok, &cb_err);
                    cb_ok.forget();
                    cb_err.forget();
                } else {
                    fallback_val.set(link);
                    show_fallback.set(true);
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (link, copied, show_fallback, fallback_val);
            }
        })
    };

    let (transport_label, transport_class, transport_dot) = transport_badge_info(is_online);

    let fallback_modal = if *show_fallback_modal {
        let sf = show_fallback_modal.clone();
        html! {
            <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4">
                <div class="bg-[var(--panel)] border border-[var(--line)] rounded-2xl p-5 max-w-md w-full shadow-2xl flex flex-col gap-3">
                    <div class="flex items-center justify-between text-white">
                        <span class="font-bold text-sm">{ "Enlace de Invitación a la Sala" }</span>
                        <button
                            onclick={let sf = sf.clone(); move |_| sf.set(false)}
                            class="p-1 rounded-lg text-white/70 hover:text-white hover:bg-[var(--chip)] cursor-pointer"
                            title="Cerrar"
                        >
                            <svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                <line x1="18" y1="6" x2="6" y2="18" />
                                <line x1="6" y1="6" x2="18" y2="18" />
                            </svg>
                        </button>
                    </div>
                    <p class="text-xs text-white/70">
                        { "El navegador no permitió copiar al portapapeles automáticamente. Podés copiar el link manualmente:" }
                    </p>
                    <div class="flex gap-2">
                        <input
                            type="text"
                            readonly=true
                            value={(*fallback_link).clone()}
                            class="flex-1 px-3 py-1.5 rounded-xl bg-[var(--bg)] border border-[var(--line)] text-white text-xs select-all focus:outline-none focus:border-sky-400"
                            onclick={|e: MouseEvent| {
                                if let Some(Ok(input)) =
                                    e.target().map(|t| t.dyn_into::<HtmlInputElement>())
                                {
                                    input.select();
                                }
                            }}
                        />
                        <button
                            onclick={move |_| sf.set(false)}
                            class="px-3 py-1.5 rounded-xl bg-sky-500 hover:bg-sky-400 text-white font-semibold text-xs cursor-pointer"
                        >
                            { "Listo" }
                        </button>
                    </div>
                </div>
            </div>
        }
    } else {
        html! {}
    };

    html! {
        <>
            <header class="min-h-12 xl:h-14 py-1.5 xl:py-0 px-2 sm:px-3.5 bg-[var(--panel)]/95 backdrop-blur-xl border-b border-[var(--line)] flex flex-wrap items-center justify-between gap-1.5 sm:gap-2 text-xs select-none shadow-sm z-30 flex-shrink-0">
                <div class="order-1 flex items-center gap-1.5 sm:gap-2 flex-shrink-0">
                    <div class="hidden sm:flex items-center gap-2 px-2 py-1 sm:px-2.5 sm:py-1.5 rounded-xl bg-[var(--chip)] border border-[var(--line)]">
                        <div class="w-5 h-5 sm:w-6 sm:h-6 rounded-lg bg-white text-[#0d0f14] flex items-center justify-center shadow-sm">
                            <svg class="w-3 h-3 sm:w-3.5 sm:h-3.5" viewBox="0 0 24 24" fill="currentColor">
                                <path d="M13 2L3 14h9l-1 8 10-12h-9l1-8z" />
                            </svg>
                        </div>
                        <span class="font-bold tracking-wider text-[11.5px] text-white uppercase hidden xl:inline">
                            { "OPSMASTER · REACTOR" }
                        </span>
                    </div>

                    <button
                        onclick={let cb = props.on_toggle_left_panel.clone(); move |_| cb.emit(())}
                        class={if props.show_left_panel {
                            "flex items-center gap-1 p-1.5 sm:p-2 rounded-xl border transition-all bg-white text-[#0d0f14] border-white shadow-sm cursor-pointer"
                        } else {
                            "flex items-center gap-1 p-1.5 sm:p-2 rounded-xl border transition-all bg-[var(--chip)] text-white border-[var(--line)] hover:border-white/40 cursor-pointer"
                        }}
                        title={if props.show_left_panel { "Ocultar Panel Izquierdo" } else { "Mostrar Panel Izquierdo" }}
                    >
                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                            <rect x="3" y="3" width="18" height="18" rx="2" />
                            <path d="M9 3v18" />
                        </svg>
                        <span class="text-[10.5px] font-bold sm:hidden">{ "Menú" }</span>
                    </button>

                    <button
                        onclick={let cb = props.on_go_to_lobby.clone(); move |_| cb.emit(())}
                        class="flex items-center gap-1 sm:gap-1.5 px-2 sm:px-3 py-1.5 rounded-xl bg-[var(--chip)] border border-[var(--line)] hover:border-white/40 text-white transition-all font-semibold text-[11px] sm:text-[11.5px] cursor-pointer"
                        title="Salir al Menú Principal / Galería 3D"
                    >
                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                            <path d="M19 12H5M12 19l-7-7 7-7" />
                        </svg>
                        <span>{ "Lobby" }</span>
                    </button>
                </div>

                <div class="order-3 xl:order-2 w-full xl:w-auto flex flex-wrap items-center justify-between sm:justify-center gap-1.5 sm:gap-2">
                    <div class={classes!(
                        "px-2.5", "sm:px-3.5", "py-1", "sm:py-1.5", "rounded-xl", "font-bold", "text-[11px]", "sm:text-xs", "tracking-wide", "flex", "items-center", "gap-1.5", "sm:gap-2", "shadow-md", "whitespace-nowrap",
                        if props.has_alarm {
                            "bg-red-600 text-white border border-red-400"
                        } else {
                            "bg-white text-[#0d0f14] border border-white"
                        }
                    )}>
                        <span
                            class="w-2 h-2 sm:w-2.5 sm:h-2.5 rounded-full flex-shrink-0"
                            style={format!("background-color: {}", if props.has_alarm { "#ffffff" } else { reactor_color })}
                        />
                        <span class="sm:hidden">{ reactor_label }</span>
                        <span class="hidden sm:inline">{ format!("REACTOR {}", reactor_label) }</span>
                    </div>

                    <div class="flex items-center gap-0.5 sm:gap-1 bg-[var(--bg)]/90 p-0.5 sm:p-1 rounded-xl border border-[var(--line)]">
                        <button
                            onclick={on_toggle_play_pause}
                            class={if is_paused {
                                "px-2 sm:px-3 py-1 rounded-lg text-[10.5px] sm:text-[11px] font-bold transition-all bg-emerald-500 hover:bg-emerald-400 text-white shadow-sm flex items-center gap-1 cursor-pointer"
                            } else {
                                "px-2 sm:px-3 py-1 rounded-lg text-[10.5px] sm:text-[11px] font-bold transition-all bg-red-600 hover:bg-red-500 text-white shadow-sm flex items-center gap-1 cursor-pointer"
                            }}
                            title={if is_paused { "Reanudar simulación (Play)" } else { "Pausar simulación" }}
                        >
                            {
                                if is_paused {
                                    html! {
                                        <>
                                            <svg class="w-3 h-3 sm:w-3.5 sm:h-3.5" viewBox="0 0 24 24" fill="currentColor">
                                                <polygon points="6 4 20 12 6 20 6 4" />
                                            </svg>
                                            <span>{ "Play" }</span>
                                        </>
                                    }
                                } else {
                                    html! {
                                        <>
                                            <svg class="w-3 h-3 sm:w-3.5 sm:h-3.5" viewBox="0 0 24 24" fill="currentColor">
                                                <rect x="6" y="4" width="4" height="16" rx="1" />
                                                <rect x="14" y="4" width="4" height="16" rx="1" />
                                            </svg>
                                            <span>{ "Pausa" }</span>
                                        </>
                                    }
                                }
                            }
                        </button>

                        {
                            SPEEDS.iter().map(|&(spd, text)| {
                                let is_active = props.speed == spd;
                                let cb = props.on_speed_change.clone();
                                html! {
                                    <button
                                        key={text}
                                        onclick={move |_| cb.emit(spd)}
                                        class={if is_active {
                                            "px-1.5 sm:px-2.5 py-1 rounded-lg text-[10.5px] sm:text-[11.5px] font-bold transition-all bg-sky-500 text-white shadow-sm cursor-pointer"
                                        } else {
                                            "px-1.5 sm:px-2.5 py-1 rounded-lg text-[10.5px] sm:text-[11.5px] font-semibold transition-all text-white/85 hover:text-white hover:bg-[var(--chip)] cursor-pointer"
                                        }}
                                    >
                                        { text }
                                    </button>
                                }
                            }).collect::<Html>()
                        }
                    </div>

                    <div class="flex items-center gap-2 bg-[var(--bg)]/90 px-2.5 py-1 sm:py-1.5 rounded-xl border border-[var(--line)] flex-1 min-w-[140px] sm:flex-initial sm:w-44 xl:w-52">
                        <span class="text-[11px] sm:text-xs text-white font-bold whitespace-nowrap tabular-nums">
                            { format!("t: {:.1} s", props.sim_time) }
                        </span>
                        <input
                            type="range"
                            min="0"
                            max={format!("{}", (10.0_f64).max(props.sim_time))}
                            step="0.1"
                            value={format!("{:.1}", props.sim_time)}
                            oninput={
                                let cb = props.on_rewind.clone();
                                move |e: InputEvent| {
                                    let Some(target) = e.target() else { return };
                                    let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                    if let Ok(val) = input.value().parse::<f64>() {
                                        cb.emit(val);
                                    }
                                }
                            }
                            class="w-full accent-sky-400 cursor-pointer h-1.5 bg-[var(--chip)] rounded-lg"
                            title="Deslizar para rebobinar el tiempo físico"
                        />
                    </div>
                </div>

                <div class="order-2 xl:order-3 flex items-center gap-1 sm:gap-1.5 flex-shrink-0">
                    // Indicador accesible ONLINE / LOCAL
                    <div
                        class={classes!(
                            "flex", "items-center", "gap-1", "sm:gap-1.5", "px-2", "sm:px-2.5", "py-1", "sm:py-1.5", "rounded-xl", "border",
                            "text-[10px]", "sm:text-[11px]", "font-bold", "tracking-wider", "transition-colors",
                            transport_class
                        )}
                        title={if is_online {
                            "Conectado al servidor remoto (Modo Multiusuario)"
                        } else {
                            "Simulación ejecutando localmente en el navegador (WASM)"
                        }}
                    >
                        <span
                            class="w-1.5 h-1.5 sm:w-2 sm:h-2 rounded-full flex-shrink-0"
                            style={format!("background-color: {transport_dot}")}
                        />
                        <span class="hidden sm:inline">{ transport_label }</span>
                    </div>

                    // Badge de Sala
                    <div class="flex items-center gap-1 sm:gap-1.5 px-2 sm:px-2.5 py-1 sm:py-1.5 rounded-xl bg-[var(--chip)] border border-[var(--line)] text-white text-[10.5px] sm:text-xs">
                        <span class="w-1.5 h-1.5 sm:w-2 sm:h-2 rounded-full bg-emerald-400 hidden sm:inline-block" />
                        <span class="font-bold whitespace-nowrap">
                            <span class="sm:hidden">{ if props.room_id.is_empty() { "LOCAL".to_string() } else { format!("#{}", props.room_id) } }</span>
                            <span class="hidden sm:inline">{ if props.room_id.is_empty() { "SALA LOCAL".to_string() } else { format!("SALA #{}", props.room_id) } }</span>
                        </span>
                    </div>

                    // Botón Copiar Link (solo en modo online)
                    {
                        if is_online {
                            html! {
                                <button
                                    onclick={on_copy_link}
                                    class={if *copied {
                                        "flex items-center gap-1.5 px-2 sm:px-3 py-1.5 rounded-xl border transition-all bg-emerald-500/20 text-emerald-300 border-emerald-500/40 font-semibold text-xs shadow-xs cursor-pointer"
                                    } else {
                                        "flex items-center gap-1.5 px-2 sm:px-3 py-1.5 rounded-xl border border-[var(--line)] bg-[var(--chip)] hover:border-white/40 text-white transition-all font-semibold text-xs shadow-xs cursor-pointer"
                                    }}
                                    title="Copiar enlace de invitación a la sala"
                                >
                                    {
                                        if *copied {
                                            html! {
                                                <>
                                                    <svg class="w-3.5 h-3.5 text-emerald-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5">
                                                        <polyline points="20 6 9 17 4 12" />
                                                    </svg>
                                                    <span class="hidden md:inline">{ "✓ Link Copiado" }</span>
                                                </>
                                            }
                                        } else {
                                            html! {
                                                <>
                                                    <svg class="w-3.5 h-3.5 text-sky-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                                        <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
                                                        <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
                                                    </svg>
                                                    <span class="hidden lg:inline">{ "Copiar Link" }</span>
                                                </>
                                            }
                                        }
                                    }
                                </button>
                            }
                        } else {
                            html! {}
                        }
                    }

                    // Toggle del panel de actividad multiusuario (solo en modo online)
                    {
                        if is_online {
                            html! {
                                <button
                                    onclick={let cb = props.on_toggle_activity.clone(); move |_| cb.emit(())}
                                    class={if props.activity_open {
                                        "flex items-center gap-1.5 px-2 sm:px-2.5 py-1.5 rounded-xl border transition-all bg-sky-500 text-white border-sky-400 shadow-sm cursor-pointer"
                                    } else {
                                        "flex items-center gap-1.5 px-2 sm:px-2.5 py-1.5 rounded-xl border transition-all bg-[var(--chip)] text-white border-[var(--line)] hover:border-white/40 cursor-pointer"
                                    }}
                                    title={if props.activity_open { "Ocultar panel de actividad" } else { "Mostrar actividad y usuarios de la sala" }}
                                >
                                    <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                        <path d="M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2" />
                                        <circle cx="9" cy="7" r="4" />
                                        <path d="M23 21v-2a4 4 0 0 0-3-3.87" />
                                        <path d="M16 3.13a4 4 0 0 1 0 7.75" />
                                    </svg>
                                    <span class="hidden lg:inline font-semibold">{ "Actividad" }</span>
                                </button>
                            }
                        } else {
                            html! {}
                        }
                    }

                    {
                        if props.children.is_empty() {
                            html! {
                                <button
                                    onclick={let cb = props.on_export_csv.clone(); move |_| cb.emit(())}
                                    class="px-2 sm:px-3 py-1.5 rounded-xl border border-[var(--line)] bg-[var(--chip)] hover:border-white/40 text-white flex items-center gap-1.5 transition-all text-xs font-semibold shadow-xs cursor-pointer"
                                    title="Descargar registro de telemetría en CSV"
                                >
                                    <svg class="w-3.5 h-3.5 text-sky-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                        <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
                                        <polyline points="7 10 12 15 17 10" />
                                        <line x1="12" y1="15" x2="12" y2="3" />
                                    </svg>
                                    <span class="hidden lg:inline">{ "Exportar CSV" }</span>
                                </button>
                            }
                        } else {
                            html! { for props.children.iter() }
                        }
                    }

                    <button
                        onclick={let cb = props.on_toggle_focus.clone(); move |_| cb.emit(())}
                        class={if props.focus_mode {
                            "p-1.5 sm:p-2 rounded-xl border transition-all bg-sky-500 text-white border-sky-400 shadow-sm cursor-pointer"
                        } else {
                            "p-1.5 sm:p-2 rounded-xl border transition-all border-[var(--line)] bg-[var(--chip)] text-white hover:border-white/40 cursor-pointer"
                        }}
                        title="Modo Focus (pantalla 3D completa)"
                    >
                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                            <path d="M8 3H5a2 2 0 0 0-2 2v3m18 0V5a2 2 0 0 0-2-2h-3m0 18h3a2 2 0 0 0 2-2v-3M3 16v3a2 2 0 0 0 2 2h3" />
                        </svg>
                    </button>

                    <button
                        onclick={let cb = props.on_toggle_right_panel.clone(); move |_| cb.emit(())}
                        class={if props.show_right_panel {
                            "flex items-center gap-1 p-1.5 sm:p-2 rounded-xl border transition-all bg-white text-[#0d0f14] border-white shadow-sm cursor-pointer"
                        } else {
                            "flex items-center gap-1 p-1.5 sm:p-2 rounded-xl border transition-all bg-[var(--chip)] text-white border-[var(--line)] hover:border-white/40 cursor-pointer"
                        }}
                        title={if props.show_right_panel { "Ocultar Panel Derecho" } else { "Mostrar Panel Derecho" }}
                    >
                        <span class="text-[10.5px] font-bold sm:hidden">{ "PID" }</span>
                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                            <rect x="3" y="3" width="18" height="18" rx="2" />
                            <path d="M15 3v18" />
                        </svg>
                    </button>
                </div>
            </header>
            { fallback_modal }
        </>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reactor_badge_info_colors_and_labels() {
        assert_eq!(reactor_badge_info(ReactorType::Cstr), ("CSTR", "#10b981"));
        assert_eq!(reactor_badge_info(ReactorType::Batch), ("BATCH", "#ec4899"));
        assert_eq!(reactor_badge_info(ReactorType::Pfr), ("PFR", "#f59e0b"));
    }

    #[test]
    fn test_speeds_definition_constant() {
        assert_eq!(SPEEDS.len(), 4);
        assert_eq!(SPEEDS[0], (SimSpeed::X1, "×1"));
        assert_eq!(SPEEDS[1], (SimSpeed::X5, "×5"));
        assert_eq!(SPEEDS[2], (SimSpeed::X10, "×10"));
        assert_eq!(SPEEDS[3], (SimSpeed::X50, "×50"));
    }

    #[test]
    fn test_normalize_room_code_sanitizes_hash_spaces_and_special_chars() {
        assert_eq!(normalize_room_code("RX-4829"), "RX-4829");
        assert_eq!(normalize_room_code("#RX-4829"), "RX-4829");
        assert_eq!(normalize_room_code("  #RX-4829  "), "RX-4829");
        assert_eq!(normalize_room_code("sala_alpha-01"), "sala_alpha-01");
        assert_eq!(normalize_room_code("SALA 1"), "SALA%201");
        assert_eq!(normalize_room_code("test&room=2"), "test%26room%3D2");
    }

    #[test]
    fn test_build_invite_link_with_origin_and_fallback() {
        // Con origin provisto
        assert_eq!(
            build_invite_link(Some("http://127.0.0.1:8080"), "RX-4829"),
            "http://127.0.0.1:8080/?room=RX-4829"
        );
        // Con origin con trailing slash
        assert_eq!(
            build_invite_link(Some("http://localhost:3000/"), "#RX-4829"),
            "http://localhost:3000/?room=RX-4829"
        );
        // Fallback cuando origin es None
        assert_eq!(
            build_invite_link(None, "RX-4829"),
            "http://localhost:8080/?room=RX-4829"
        );
        // Fallback cuando origin está vacío
        assert_eq!(
            build_invite_link(Some("   "), "RX-4829"),
            "http://localhost:8080/?room=RX-4829"
        );
    }

    #[test]
    fn test_transport_badge_info_states() {
        let (label_online, class_online, dot_online) = transport_badge_info(true);
        assert_eq!(label_online, "ONLINE");
        assert!(class_online.contains("emerald"));
        assert_eq!(dot_online, "#10b981");

        let (label_local, class_local, dot_local) = transport_badge_info(false);
        assert_eq!(label_local, "LOCAL");
        assert!(class_local.contains("slate"));
        assert_eq!(dot_local, "#94a3b8");
    }
}
