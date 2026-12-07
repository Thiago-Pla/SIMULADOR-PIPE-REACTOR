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

    #[prop_or(false)]
    pub is_online: bool,

    #[prop_or(false)]
    pub activity_open: bool,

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
    #[prop_or(false)]
    pub read_only: bool,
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

const INVITE_QUERY_PARAM: &str = "room";
const NULL_ORIGIN: &str = "null";

#[must_use]
pub fn build_invite_link(origin: Option<&str>, room_code: &str) -> String {
    let escaped_code = normalize_room_code(room_code);
    match origin.map(str::trim) {
        Some(raw_origin) if !raw_origin.is_empty() && raw_origin != NULL_ORIGIN => {
            let base = raw_origin.trim_end_matches('/');
            format!("{base}/?{INVITE_QUERY_PARAM}={escaped_code}")
        }
        _ => format!("/?{INVITE_QUERY_PARAM}={escaped_code}"),
    }
}

#[must_use]
pub fn current_invite_link(room_code: &str) -> String {
    let origin = web_sys::window().and_then(|w| w.location().origin().ok());
    build_invite_link(origin.as_deref(), room_code)
}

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

#[function_component(TimeBar)]
pub fn time_bar(props: &TimeBarProps) -> Html {
    let (reactor_label, _reactor_color) = reactor_badge_info(props.selected_reactor);
    let unit_id = match props.selected_reactor {
        ReactorType::Cstr => "CSTR-01",
        ReactorType::Batch => "BATCH-02",
        ReactorType::Pfr => "PFR-20",
    };
    let is_paused = props.speed == SimSpeed::Paused;
    let is_online = props.is_online;
    let is_read_only = props.read_only;

    let copied = use_state(|| false);
    let show_fallback_modal = use_state(|| false);
    let fallback_link = use_state(String::new);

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
            if is_read_only {
                return;
            }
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
            let link = current_invite_link(&room_code);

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

    let (transport_label, _transport_class, _transport_dot) = transport_badge_info(is_online);

    let fallback_modal = if *show_fallback_modal {
        let sf = show_fallback_modal.clone();
        html! {
            <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-xs p-4">
                <div class="jf-card !bg-[#0c141d]/95 border border-[var(--line)] p-5 max-w-md w-full shadow-2xl flex flex-col gap-3 text-[var(--ink)]">
                    <div class="flex items-center justify-between border-b border-[var(--line)] pb-2">
                        <div class="jf-ct">
                            <span>{ "ENLACE DE INVITACIÓN" }</span>
                        </div>
                        <button
                            onclick={let sf = sf.clone(); move |_| sf.set(false)}
                            class="jf-btn !p-1"
                            title="Cerrar"
                        >
                            <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                <line x1="18" y1="6" x2="6" y2="18" />
                                <line x1="6" y1="6" x2="18" y2="18" />
                            </svg>
                        </button>
                    </div>
                    <p class="text-xs text-[var(--mid)]">
                        { "El navegador no permitió copiar al portapapeles automáticamente. Podés copiar el link manualmente:" }
                    </p>
                    <div class="flex gap-2">
                        <input
                            type="text"
                            readonly=true
                            value={(*fallback_link).clone()}
                            class="flex-1 px-3 py-1.5 rounded-lg bg-[#080d14] border border-[var(--line)] text-[var(--ink)] text-xs select-all focus:outline-none focus:border-[var(--coral)]"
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
                            class="jf-btn on"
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
            <header class="jf-card mx-1.5 sm:mx-2.5 lg:mx-3 mt-1.5 sm:mt-2 min-h-12 xl:h-14 py-1.5 xl:py-0 px-2 sm:px-3.5 flex flex-wrap items-center justify-between gap-1.5 sm:gap-2 text-xs select-none z-30 flex-shrink-0 text-[var(--ink)]">
                <div class="order-1 flex items-center gap-1 sm:gap-2 flex-shrink-0">
                    <button
                        onclick={let cb = props.on_go_to_lobby.clone(); move |_| cb.emit(())}
                        class="jf-btn on flex items-center gap-1 sm:gap-1.5 !px-2 sm:!px-3 !py-1 sm:!py-1.5 !text-[10px] sm:!text-[11px]"
                        title="Salir al Menú Principal / Galería 3D"
                    >
                        <span>{ "← INICIO" }</span>
                    </button>

                    <button
                        onclick={let cb = props.on_toggle_left_panel.clone(); move |_| cb.emit(())}
                        class={classes!(
                            "jf-btn", "flex", "items-center", "gap-1", "!px-1.5", "sm:!px-2", "!py-1", "sm:!py-1.5",
                            if props.show_left_panel { Some("teal-on") } else { None }
                        )}
                        title={if props.show_left_panel { "Ocultar Panel Izquierdo" } else { "Mostrar Panel Izquierdo" }}
                    >
                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                            <rect x="3" y="3" width="18" height="18" rx="2" />
                            <path d="M9 3v18" />
                        </svg>
                        <span class="text-[10px] font-semibold sm:hidden">{ "Menú" }</span>
                    </button>

                    <div class="hidden sm:flex items-center px-2.5 py-1 rounded-xl bg-[#091018]/80 border border-[var(--line)] whitespace-nowrap">
                        <span class={if props.has_alarm { "jf-dot hot" } else { "jf-dot" }} />
                        <span class="text-[10.5px] font-semibold tracking-[0.12em] uppercase text-[var(--ink)]">
                            <span class="md:hidden">{ reactor_label }</span>
                            <span class="hidden md:inline">{ format!("UNIDAD: {unit_id}") }</span>
                        </span>
                    </div>
                </div>

                <div class="order-3 xl:order-2 w-full xl:w-auto flex flex-nowrap sm:flex-wrap items-center justify-between sm:justify-center gap-1.5 sm:gap-2">
                    <div class="flex items-center gap-0.5 sm:gap-1 rounded-xl bg-[#091018]/80 px-1 sm:px-1.5 py-0.5 sm:py-1 border border-[var(--line)] flex-shrink-0">
                        <button
                            onclick={on_toggle_play_pause}
                            disabled={is_read_only}
                            class="w-7 h-7 sm:w-8 sm:h-8 rounded-full bg-[#0284c7] hover:bg-[#0ea5e9] border border-[var(--coral)] text-white flex items-center justify-center shadow-sm cursor-pointer transition-transform active:scale-95 flex-shrink-0 disabled:opacity-45 disabled:cursor-not-allowed"
                            title={if is_read_only { "Solo lectura (Visualizador)" } else if is_paused { "Reanudar simulación (Play)" } else { "Pausar simulación" }}
                        >
                            {
                                if is_paused {
                                    html! {
                                        <svg class="w-3 h-3 sm:w-3.5 sm:h-3.5 ml-0.5" viewBox="0 0 24 24" fill="currentColor">
                                            <polygon points="6 4 20 12 6 20 6 4" />
                                        </svg>
                                    }
                                } else {
                                    html! {
                                        <svg class="w-3 h-3 sm:w-3.5 sm:h-3.5" viewBox="0 0 24 24" fill="currentColor">
                                            <rect x="6" y="4" width="4" height="16" rx="1" />
                                            <rect x="14" y="4" width="4" height="16" rx="1" />
                                        </svg>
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
                                        disabled={is_read_only}
                                        onclick={move |_| {
                                            if !is_read_only {
                                                cb.emit(spd);
                                            }
                                        }}
                                        class={classes!(
                                            "jf-btn", "!px-1.5", "sm:!px-2", "!py-0.5", "sm:!py-1", "!text-[10px]", "sm:!text-[10.5px]",
                                            if is_active { Some("on") } else { None }
                                        )}
                                    >
                                        { text }
                                    </button>
                                }
                            }).collect::<Html>()
                        }
                    </div>

                    <div class="flex items-center gap-1.5 sm:gap-2.5 rounded-xl bg-[#091018]/80 px-2 sm:px-2.5 py-1 sm:py-1.5 border border-[var(--line)] flex-1 min-w-[105px] sm:flex-initial sm:w-52 xl:w-64">
                        <span class="text-[10px] sm:text-[10.5px] text-[var(--ink)] font-semibold tracking-[0.06em] sm:tracking-[0.08em] whitespace-nowrap tabular-nums">
                            <span class="sm:hidden">{ format!("{:.1}s", props.sim_time) }</span>
                            <span class="hidden sm:inline">{ format!("TIEMPO // {:.1} S", props.sim_time) }</span>
                        </span>
                        <input
                            type="range"
                            min="0"
                            max={format!("{}", (10.0_f64).max(props.sim_time))}
                            step="0.1"
                            disabled={is_read_only}
                            value={format!("{:.1}", props.sim_time)}
                            oninput={
                                let cb = props.on_rewind.clone();
                                move |e: InputEvent| {
                                    if is_read_only {
                                        return;
                                    }
                                    let Some(target) = e.target() else { return };
                                    let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                                    if let Ok(val) = input.value().parse::<f64>() {
                                        cb.emit(val);
                                    }
                                }
                            }
                            class="jf-range w-full"
                            title={if is_read_only { "Solo lectura (Visualizador)" } else { "Deslizar para rebobinar el tiempo físico" }}
                        />
                    </div>
                </div>

                <div class="order-2 xl:order-3 flex items-center gap-1 sm:gap-2 flex-shrink-0">
                    <div class="hidden md:flex items-center gap-2 pl-2 border-l border-[var(--line)]">
                        {
                            if is_online || is_read_only {
                                html! {
                                    <div class="flex flex-col leading-tight pr-2 border-r border-[var(--line)]">
                                        <span class="jf-tiny !text-[8.5px]">{ "PERMISO" }</span>
                                        <span
                                            class={if is_read_only { "jf-tag idle mt-0.5 text-center" } else { "jf-tag hot mt-0.5 text-center" }}
                                            title={if is_read_only {
                                                "Modo Visualizador: controles bloqueados en solo lectura"
                                            } else {
                                                "Modo Editor: podés controlar la simulación"
                                            }}
                                        >
                                            { if is_read_only { "SOLO LECTURA" } else { "EDITOR" } }
                                        </span>
                                    </div>
                                }
                            } else {
                                html! {}
                            }
                        }
                        <div class="flex flex-col leading-tight">
                            <span class="jf-tiny !text-[8.5px]">{ "CONEXIÓN" }</span>
                            <span
                                class={if is_online { "jf-tag mt-0.5 text-center" } else { "jf-tag idle mt-0.5 text-center" }}
                                title={if is_online {
                                    "Conectado al servidor remoto (Modo Multiusuario)"
                                } else {
                                    "Simulación ejecutando localmente en el navegador (WASM)"
                                }}
                            >
                                { transport_label }
                            </span>
                        </div>
                        <div class="flex flex-col leading-tight pl-2 border-l border-[var(--line)]">
                            <span class="jf-tiny !text-[8.5px]">{ "SALA" }</span>
                            <span class="text-[11px] font-semibold text-[var(--ink)] tabular-nums mt-0.5">
                                { if props.room_id.is_empty() { "LOCAL".to_string() } else { format!("#{}", props.room_id) } }
                            </span>
                        </div>
                    </div>

                    <div class={if is_online || is_read_only { "flex md:hidden items-center gap-1" } else { "hidden sm:flex md:hidden items-center gap-1" }}>
                        {
                            if is_online || is_read_only {
                                html! {
                                    <span class={if is_read_only { "jf-tag idle" } else { "jf-tag hot" }}>
                                        { if is_read_only { "VISOR" } else { "EDITOR" } }
                                    </span>
                                }
                            } else {
                                html! {}
                            }
                        }
                        <span class={if is_online { "hidden sm:inline-block jf-tag" } else { "hidden sm:inline-block jf-tag idle" }}>
                            { transport_label }
                        </span>
                        <span class="hidden sm:inline text-[10.5px] font-semibold text-[var(--ink)] tabular-nums">
                            { if props.room_id.is_empty() { "LOCAL".to_string() } else { format!("#{}", props.room_id) } }
                        </span>
                    </div>

                    {
                        if is_online {
                            html! {
                                <div class="pl-1 sm:pl-1.5 border-l border-[var(--line)]">
                                    <button
                                        onclick={on_copy_link}
                                        class={classes!(
                                            "jf-btn", "flex", "items-center", "gap-1.5", "!px-1.5", "sm:!px-2", "!py-1", "sm:!py-1.5", "!text-[10px]",
                                            if *copied { Some("teal-on") } else { None }
                                        )}
                                        title="Copiar enlace de invitación a la sala"
                                    >
                                        {
                                            if *copied {
                                                html! {
                                                    <>
                                                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5">
                                                            <polyline points="20 6 9 17 4 12" />
                                                        </svg>
                                                        <span class="hidden md:inline">{ "Link Copiado" }</span>
                                                    </>
                                                }
                                            } else {
                                                html! {
                                                    <>
                                                        <svg class="w-3.5 h-3.5 text-[var(--teal)]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                                            <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
                                                            <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
                                                        </svg>
                                                        <span class="hidden lg:inline">{ "Copiar Link" }</span>
                                                    </>
                                                }
                                            }
                                        }
                                    </button>
                                </div>
                            }
                        } else {
                            html! {}
                        }
                    }

                    {
                        if is_online {
                            html! {
                                <button
                                    onclick={let cb = props.on_toggle_activity.clone(); move |_| cb.emit(())}
                                    class={classes!(
                                        "jf-btn", "flex", "items-center", "gap-1.5", "!px-1.5", "sm:!px-2", "!py-1", "sm:!py-1.5", "!text-[10px]",
                                        if props.activity_open { Some("on") } else { None }
                                    )}
                                    title={if props.activity_open { "Ocultar panel de actividad" } else { "Mostrar actividad y usuarios de la sala" }}
                                >
                                    <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                        <path d="M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2" />
                                        <circle cx="9" cy="7" r="4" />
                                        <path d="M23 21v-2a4 4 0 0 0-3-3.87" />
                                        <path d="M16 3.13a4 4 0 0 1 0 7.75" />
                                    </svg>
                                    <span class="hidden lg:inline">{ "Actividad" }</span>
                                </button>
                            }
                        } else {
                            html! {}
                        }
                    }

                    <div class="pl-1 sm:pl-1.5 border-l border-[var(--line)] flex items-center gap-1">
                        {
                            if props.children.is_empty() {
                                html! {
                                    <button
                                        onclick={let cb = props.on_export_csv.clone(); move |_| cb.emit(())}
                                        class="jf-btn flex items-center gap-1.5 !px-1.5 sm:!px-2 !py-1 sm:!py-1.5 !text-[10px]"
                                        title="Descargar registro de telemetría en CSV"
                                    >
                                        <svg class="w-3.5 h-3.5 text-[var(--teal)]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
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
                            class={classes!(
                                "jf-btn", "!p-1", "sm:!p-1.5",
                                if props.focus_mode { Some("on") } else { None }
                            )}
                            title="Modo Focus (pantalla 3D completa)"
                        >
                            <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                <path d="M8 3H5a2 2 0 0 0-2 2v3m18 0V5a2 2 0 0 0-2-2h-3m0 18h3a2 2 0 0 0 2-2v-3M3 16v3a2 2 0 0 0 2 2h3" />
                            </svg>
                        </button>

                        <button
                            onclick={let cb = props.on_toggle_right_panel.clone(); move |_| cb.emit(())}
                            class={classes!(
                                "jf-btn", "flex", "items-center", "gap-1", "!px-1.5", "sm:!p-1.5", "!py-1", "sm:!py-1.5",
                                if props.show_right_panel { Some("teal-on") } else { None }
                            )}
                            title={if props.show_right_panel { "Ocultar Panel Derecho" } else { "Mostrar Panel Derecho" }}
                        >
                            <span class="text-[10px] font-semibold sm:hidden">{ "PID" }</span>
                            <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                                <rect x="3" y="3" width="18" height="18" rx="2" />
                                <path d="M15 3v18" />
                            </svg>
                        </button>
                    </div>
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
        assert_eq!(
            build_invite_link(Some("http://127.0.0.1:8080"), "RX-4829"),
            "http://127.0.0.1:8080/?room=RX-4829"
        );
        assert_eq!(
            build_invite_link(Some("https://pipesplash.midominio.com/"), "#RX-4829"),
            "https://pipesplash.midominio.com/?room=RX-4829"
        );
        assert_eq!(build_invite_link(None, "RX-4829"), "/?room=RX-4829");
        assert_eq!(build_invite_link(Some("   "), "RX-4829"), "/?room=RX-4829");
        assert_eq!(build_invite_link(Some("null"), "RX-4829"), "/?room=RX-4829");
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
