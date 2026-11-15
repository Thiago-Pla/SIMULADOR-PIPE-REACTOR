//! Vista de Lobby / Galería 3D para selección de reactor e ingreso a sala (Local u Online).
//! Dueño: D (P0 / P1)

use common::protocol::dto::{ReactorType, Role};
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, HtmlSelectElement};
use yew::prelude::*;

use crate::components::fiuba_medallion::FiubaMedallion;

/// Modalidad de ingreso elegida por el usuario desde el Lobby.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LobbyEntryMode {
    /// Simulación local en el navegador (WASM).
    Local,
    /// Crear una nueva sala multijugador en el servidor HTTP (`POST /api/rooms`).
    CreateOnline,
    /// Unirse a una sala existente mediante su código (`POST /api/rooms/{code}/join`).
    JoinOnline(String),
}

/// Datos emitidos por `LobbyView` al iniciar o unirse a la simulación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbyEnterRequest {
    pub user_name: String,
    pub role: Role,
    pub mode: LobbyEntryMode,
}

#[derive(Properties, PartialEq)]
pub struct LobbyViewProps {
    pub selected_reactor: ReactorType,
    pub carousel_braked: bool,
    pub on_select_reactor: Callback<ReactorType>,
    pub on_toggle_carousel_braked: Callback<bool>,
    pub on_enter_simulation: Callback<(String, Role)>,
    #[prop_or_default]
    pub on_enter_with_mode: Option<Callback<LobbyEnterRequest>>,
    #[prop_or_default]
    pub initial_room_code: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConnectionTab {
    Local,
    CreateOnline,
    JoinOnline,
}

struct ReactorCardInfo {
    kind: ReactorType,
    unit_code: &'static str,
    short_code: &'static str,
    title: &'static str,
    subtitle: &'static str,
    desc: &'static str,
    badge: &'static str,
}

const REACTORS: [ReactorCardInfo; 3] = [
    ReactorCardInfo {
        kind: ReactorType::Pfr,
        unit_code: "UNIT 01 · PFR",
        short_code: "01 · PFR",
        title: "Reactor PFR",
        subtitle: "Tubular en Cascada",
        desc: "Haz de tubos de cobre en carcasa de refrigerante. Ilumina el punto caliente (hot spot) axial.",
        badge: "Multitubular",
    },
    ReactorCardInfo {
        kind: ReactorType::Batch,
        unit_code: "UNIT 02 · BATCH",
        short_code: "02 · BATCH",
        title: "Reactor Batch",
        subtitle: "Discontinuo por Lotes",
        desc: "Ciclo dinámico: Carga inicial, tiempo de reacción con agitación y vaciado inferior.",
        badge: "Por Lotes",
    },
    ReactorCardInfo {
        kind: ReactorType::Cstr,
        unit_code: "UNIT 03 · CSTR",
        short_code: "03 · CSTR",
        title: "Reactor CSTR",
        subtitle: "Tanque Agitado Continuo",
        desc: "Operación continua en estado estacionario con camisa de refrigeración y lazo PID térmico.",
        badge: "Continuo",
    },
];

#[function_component(LobbyView)]
pub fn lobby_view(props: &LobbyViewProps) -> Html {
    let user_name = use_state(|| "Operador 1".to_string());
    let role = use_state(|| Role::Student);

    let initial_code = props.initial_room_code.clone().unwrap_or_default();
    let has_initial_code = !initial_code.is_empty();

    let tab = use_state(move || {
        if has_initial_code {
            ConnectionTab::JoinOnline
        } else {
            ConnectionTab::Local
        }
    });
    let room_code = use_state(move || {
        if initial_code.is_empty() {
            "A1B2".to_string()
        } else {
            initial_code
        }
    });

    let on_input_user = {
        let user_name = user_name.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(input) = e
                .target()
                .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
            {
                user_name.set(input.value());
            }
        })
    };

    let on_input_code = {
        let room_code = room_code.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(input) = e
                .target()
                .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
            {
                room_code.set(input.value().to_uppercase());
            }
        })
    };

    let on_change_role = {
        let role = role.clone();
        Callback::from(move |e: Event| {
            if let Some(select) = e
                .target()
                .and_then(|t| t.dyn_into::<HtmlSelectElement>().ok())
            {
                if select.value() == "Docente" {
                    role.set(Role::Teacher);
                } else {
                    role.set(Role::Student);
                }
            }
        })
    };

    let on_enter = {
        let on_enter_sim = props.on_enter_simulation.clone();
        let on_enter_with_mode = props.on_enter_with_mode.clone();
        let user_name = user_name.clone();
        let role = role.clone();
        let tab = tab.clone();
        let room_code = room_code.clone();

        Callback::from(move |_| {
            let name = if user_name.trim().is_empty() {
                "Operador 1".to_string()
            } else {
                user_name.trim().to_string()
            };

            if let Some(cb) = &on_enter_with_mode {
                let mode = match *tab {
                    ConnectionTab::Local => LobbyEntryMode::Local,
                    ConnectionTab::CreateOnline => LobbyEntryMode::CreateOnline,
                    ConnectionTab::JoinOnline => {
                        let clean_code = if room_code.trim().is_empty() {
                            "A1B2".to_string()
                        } else {
                            room_code.trim().to_uppercase()
                        };
                        LobbyEntryMode::JoinOnline(clean_code)
                    }
                };
                cb.emit(LobbyEnterRequest {
                    user_name: name,
                    role: *role,
                    mode,
                });
            } else {
                on_enter_sim.emit((name, *role));
            }
        })
    };

    let button_label = match *tab {
        ConnectionTab::Local => "Iniciar Simulación Local",
        ConnectionTab::CreateOnline => "Crear Sala Online",
        ConnectionTab::JoinOnline => "Unirse a Sala Online",
    };

    html! {
        <div class="absolute inset-0 pointer-events-none z-30 flex flex-col justify-between p-2.5 sm:p-4 md:p-6 select-none overflow-hidden">
            // Encabezado técnico superior izquierdo estilo Medusa JF-4
            <header class="pointer-events-auto flex items-start gap-2 sm:gap-3.5 pr-24 sm:pr-44">
                <div class="flex items-center flex-shrink-0">
                    <FiubaMedallion size={48} class_name={classes!("!w-9", "!h-9", "sm:!w-12", "sm:!h-12")} />
                </div>

                <div class="jf-card px-2.5 py-1.5 sm:px-4 sm:py-2.5 min-w-0">
                    <h1 class="font-display text-sm sm:text-xl md:text-2xl lg:text-3xl font-bold tracking-tight text-[var(--ink)] leading-tight">
                        { "Simulador Web De Reactores Químicos" }
                    </h1>
                    <p class="text-[10px] sm:text-xs font-medium text-[var(--coral)] mt-0.5 tracking-wide leading-tight">
                        { "Hecho por estudiantes FIUBA Ingeniería Informática" }
                    </p>
                </div>
            </header>

            // Espaciador central transparente para visualización de reactores 3D
            <div class="flex-1 pointer-events-none" />

            // Barra inferior de selección de reactores e ingreso a sala
            <footer class="pointer-events-auto max-w-4xl mx-auto w-full flex flex-col gap-1.5 sm:gap-2.5 max-h-[58dvh] sm:max-h-none overflow-y-auto sm:overflow-visible no-scrollbar">
                // 3 Tarjetas de selección de reactores
                <div class="grid grid-cols-3 gap-1.5 sm:gap-2.5">
                    {
                        for REACTORS.iter().map(|r| {
                            let is_selected = props.carousel_braked && props.selected_reactor == r.kind;
                            let on_select = {
                                let on_select_reactor = props.on_select_reactor.clone();
                                let on_toggle = props.on_toggle_carousel_braked.clone();
                                let kind = r.kind;
                                Callback::from(move |_| {
                                    on_select_reactor.emit(kind);
                                    on_toggle.emit(true);
                                })
                            };

                            html! {
                                <button
                                    key={r.title}
                                    onclick={on_select}
                                    class={classes!(
                                        "jf-card", "p-1.5", "sm:p-3", "text-left", "transition-all", "duration-200",
                                        "flex", "flex-col", "justify-between", "cursor-pointer", "min-w-0",
                                        if is_selected {
                                            "!border-[var(--coral)] ring-1 ring-[var(--coral)] !bg-[#121f2d]/95"
                                        } else {
                                            "hover:!border-[var(--coral)]/60 hover:!bg-[#101b27]/90"
                                        }
                                    )}
                                >
                                    <div class="w-full">
                                        <div class="jf-ct mb-1 sm:mb-1.5">
                                            <span class="truncate text-[9.5px] sm:text-[11px]">
                                                <span class="sm:hidden">{ r.short_code }</span>
                                                <span class="hidden sm:inline">{ r.unit_code }</span>
                                            </span>
                                            <span class={if is_selected { "jf-tag hot hidden sm:inline-block" } else { "jf-tag hidden sm:inline-block" }}>
                                                { r.badge }
                                            </span>
                                        </div>
                                        <div class="flex items-baseline justify-between gap-1">
                                            <h3 class="font-display text-[11px] sm:text-base font-bold text-[var(--ink)] leading-tight truncate">
                                                { r.title }
                                            </h3>
                                            <span class="jf-tiny hidden md:inline truncate">
                                                { r.subtitle }
                                            </span>
                                        </div>
                                        <p class="hidden sm:line-clamp-2 lg:line-clamp-none text-[10.5px] text-[var(--mid)] mt-1 leading-snug text-justify hyphens-auto">
                                            { r.desc }
                                        </p>
                                    </div>

                                    <div class="w-full mt-1 sm:mt-2 pt-1 sm:pt-1.5 border-t border-[var(--line)] flex items-center justify-between gap-1 text-[9.5px] sm:text-[10.5px]">
                                        <span class={if is_selected { "font-semibold text-[var(--coral)] truncate uppercase tracking-wider" } else { "font-semibold text-[var(--teal)] truncate uppercase tracking-wider" }}>
                                            <span class="sm:hidden">{ if is_selected { "● Fijado" } else { "Elegir" } }</span>
                                            <span class="hidden sm:inline">{ if is_selected { "● Fijado en centro" } else { "Seleccionar" } }</span>
                                        </span>
                                        <span class={if is_selected { "text-xs text-[var(--coral)] font-bold flex-shrink-0" } else { "text-xs text-[var(--teal)] font-bold flex-shrink-0" }}>
                                            { "→" }
                                        </span>
                                    </div>
                                </button>
                            }
                        })
                    }
                </div>

                // Barra de ingreso a la sala de simulación (Local / Crear Sala / Unirse con Código)
                <div class="jf-card p-2 sm:p-2.5 flex flex-col sm:flex-row sm:flex-wrap items-stretch sm:items-center justify-between gap-2 sm:gap-3 text-xs">
                    <div class="flex flex-wrap items-center gap-2 sm:gap-3">
                        <div class="grid grid-cols-[1fr_auto] sm:flex w-full sm:w-auto items-center gap-2 sm:gap-3">
                            <div class="flex items-center gap-1.5 min-w-0">
                                <span class="jf-tiny">{ "Operador:" }</span>
                                <input
                                    type="text"
                                    value={(*user_name).clone()}
                                    oninput={on_input_user}
                                    class="bg-[#091018]/90 border border-[var(--line)] rounded-sm px-2 py-1 text-xs text-[var(--ink)] font-semibold w-full sm:w-28 min-w-0 focus:outline-none focus:border-[var(--coral)]"
                                />
                            </div>

                            <div class="flex items-center gap-1.5">
                                <span class="jf-tiny">{ "Rol:" }</span>
                                <select
                                    onchange={on_change_role}
                                    class="bg-[#091018]/90 border border-[var(--line)] rounded-sm px-2 py-1 text-xs text-[var(--ink)] font-semibold focus:outline-none focus:border-[var(--coral)]"
                                >
                                    <option value="Alumno" selected={*role == Role::Student} class="bg-[#0c141d] text-[var(--ink)]">{ "Alumno" }</option>
                                    <option value="Docente" selected={*role == Role::Teacher} class="bg-[#0c141d] text-[var(--ink)]">{ "Docente" }</option>
                                </select>
                            </div>
                        </div>

                        // Selector de Modo: Local | Crear Online | Unirse con Código
                        <div class="w-full sm:w-auto grid grid-cols-3 sm:flex items-center gap-1">
                            <button
                                type="button"
                                onclick={let tab = tab.clone(); move |_| tab.set(ConnectionTab::Local)}
                                class={classes!(
                                    "jf-btn", "!px-1.5", "sm:!px-2", "!py-1", "!text-[10px]", "truncate", "text-center",
                                    if *tab == ConnectionTab::Local { Some("on") } else { None }
                                )}
                            >
                                <span class="sm:hidden">{ "Local" }</span>
                                <span class="hidden sm:inline">{ "Simulación Local" }</span>
                            </button>
                            <button
                                type="button"
                                onclick={let tab = tab.clone(); move |_| tab.set(ConnectionTab::CreateOnline)}
                                class={classes!(
                                    "jf-btn", "!px-1.5", "sm:!px-2", "!py-1", "!text-[10px]", "truncate", "text-center",
                                    if *tab == ConnectionTab::CreateOnline { Some("teal-on") } else { None }
                                )}
                            >
                                <span class="sm:hidden">{ "Crear Sala" }</span>
                                <span class="hidden sm:inline">{ "Crear Sala Online" }</span>
                            </button>
                            <button
                                type="button"
                                onclick={let tab = tab.clone(); move |_| tab.set(ConnectionTab::JoinOnline)}
                                class={classes!(
                                    "jf-btn", "!px-1.5", "sm:!px-2", "!py-1", "!text-[10px]", "truncate", "text-center",
                                    if *tab == ConnectionTab::JoinOnline { Some("on") } else { None }
                                )}
                            >
                                <span class="sm:hidden">{ "Con Código" }</span>
                                <span class="hidden sm:inline">{ "Unirse con Código" }</span>
                            </button>
                        </div>

                        {
                            if *tab == ConnectionTab::JoinOnline {
                                html! {
                                    <div class="flex items-center gap-1.5 w-full sm:w-auto">
                                        <span class="jf-tiny">{ "Sala:" }</span>
                                        <input
                                            type="text"
                                            placeholder="Ej: RX-4829"
                                            value={(*room_code).clone()}
                                            oninput={on_input_code}
                                            class="bg-[#091018]/90 border border-[var(--coral)]/60 rounded-sm px-2 py-1 text-xs text-[var(--ink)] font-mono font-bold flex-1 sm:flex-initial sm:w-24 uppercase focus:outline-none focus:border-[var(--coral)]"
                                        />
                                    </div>
                                }
                            } else {
                                html! {}
                            }
                        }
                    </div>

                    <button
                        onclick={on_enter}
                        class="jf-btn on w-full sm:w-auto !px-4 !py-2 !text-xs flex items-center justify-center gap-1.5 shadow-sm"
                    >
                        <span>{ button_label }</span>
                        <span>{ "→" }</span>
                    </button>
                </div>
            </footer>
        </div>
    }
}
