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
    title: &'static str,
    subtitle: &'static str,
    desc: &'static str,
    badge: &'static str,
    color: &'static str,
}

const REACTORS: [ReactorCardInfo; 3] = [
    ReactorCardInfo {
        kind: ReactorType::Pfr,
        title: "Reactor PFR",
        subtitle: "Tubular en Cascada",
        desc: "Haz de tubos de cobre en carcasa de refrigerante. Ilumina el punto caliente (hot spot) axial.",
        badge: "Multitubular",
        color: "#f59e0b",
    },
    ReactorCardInfo {
        kind: ReactorType::Batch,
        title: "Reactor Batch",
        subtitle: "Discontinuo por Lotes",
        desc: "Ciclo dinámico: Carga inicial, tiempo de reacción con agitación y vaciado inferior.",
        badge: "Por Lotes",
        color: "#ec4899",
    },
    ReactorCardInfo {
        kind: ReactorType::Cstr,
        title: "Reactor CSTR",
        subtitle: "Tanque Agitado Continuo",
        desc: "Operación continua en estado estacionario con camisa de refrigeración y lazo PID térmico.",
        badge: "Continuo",
        color: "#10b981",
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
            // Emblema FIUBA superior izquierdo
            <div class="absolute top-3 left-3 sm:top-4 sm:left-4 md:top-5 md:left-6 pointer-events-auto flex items-center gap-2.5 sm:gap-3 z-40 scale-75 sm:scale-90 md:scale-100 origin-top-left">
                <FiubaMedallion size={54} />
                <div class="hidden sm:flex flex-col">
                    <span class="text-white font-bold text-xs tracking-wider uppercase">{ "FIUBA" }</span>
                    <span class="text-[10px] text-[var(--muted)] font-medium leading-tight">{ "Universidad de Buenos Aires" }</span>
                </div>
            </div>

            // Título superior central
            <header class="text-center pointer-events-auto pt-12 sm:pt-11 lg:pt-1 px-2 lg:px-52">
                <h1 class="text-xl sm:text-3xl md:text-4xl lg:text-5xl font-bold tracking-tight text-white drop-shadow-sm leading-tight">
                    { "Simulador de Reactores Químicos" }
                </h1>
                <p class="text-[11px] sm:text-xs md:text-sm text-sky-400 font-medium mt-1 sm:mt-1.5 max-w-xl mx-auto tracking-wide">
                    { "3D interactivo Open Source · Hecho por alumnos de UBA" }
                </p>
            </header>

            // Espaciador central transparente para visualización de reactores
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
                                        "p-2", "sm:p-3", "rounded-xl", "text-left", "border", "transition-all", "duration-200", "shadow-md",
                                        "flex", "flex-col", "justify-between", "cursor-pointer", "min-w-0",
                                        if is_selected {
                                            "bg-[var(--panel-elevated)] border-sky-500 ring-2 ring-sky-500/40"
                                        } else {
                                            "bg-[var(--panel)] border-[var(--line)] hover:border-sky-500/40 hover:bg-[var(--panel-elevated)]"
                                        }
                                    )}
                                >
                                    <div>
                                        <div class="flex items-center justify-between gap-1 mb-1">
                                            <span
                                                class="px-1.5 py-0.5 rounded text-[8px] sm:text-[9.5px] font-bold uppercase tracking-wider text-white truncate max-w-full"
                                                style={format!("background-color: {}", r.color)}
                                            >
                                                { r.badge }
                                            </span>
                                            <span class="text-[10px] text-[var(--muted)] font-medium hidden md:inline truncate">
                                                { r.subtitle }
                                            </span>
                                        </div>
                                        <h3 class="text-xs sm:text-base font-bold text-white leading-tight truncate">
                                            { r.title }
                                        </h3>
                                        <p class="hidden sm:line-clamp-2 lg:line-clamp-none text-[11px] text-[var(--muted)] mt-0.5 leading-snug text-justify hyphens-auto">
                                            { r.desc }
                                        </p>
                                    </div>

                                    <div class="mt-1.5 sm:mt-2 pt-1 sm:pt-1.5 border-t border-[var(--line)] flex items-center justify-between gap-1 text-[10px] sm:text-[11px]">
                                        <span class="font-semibold text-sky-400 truncate">
                                            <span class="sm:hidden">{ if is_selected { "● Fijado" } else { "Elegir" } }</span>
                                            <span class="hidden sm:inline">{ if is_selected { "● Fijado en centro" } else { "Seleccionar" } }</span>
                                        </span>
                                        <span class="text-xs text-sky-400 font-bold flex-shrink-0">{ "→" }</span>
                                    </div>
                                </button>
                            }
                        })
                    }
                </div>

                // Barra de ingreso a la sala de simulación (Local / Crear Sala / Unirse con Código)
                <div class="bg-[var(--panel)] border border-[var(--line)] rounded-xl p-2 sm:p-2.5 shadow-lg flex flex-col sm:flex-row sm:flex-wrap items-stretch sm:items-center justify-between gap-2 sm:gap-3 text-xs">
                    <div class="flex flex-wrap items-center gap-2 sm:gap-3">
                        <div class="flex items-center gap-1.5 flex-1 min-w-[120px] sm:flex-initial">
                            <span class="text-[var(--muted)] text-[11px]">{ "Operador:" }</span>
                            <input
                                type="text"
                                value={(*user_name).clone()}
                                oninput={on_input_user}
                                class="bg-[var(--chip)] border border-[var(--line)] rounded-lg px-2 py-1 text-xs text-[var(--ink)] font-semibold w-full sm:w-28 min-w-0 focus:outline-none focus:border-sky-400"
                            />
                        </div>

                        <div class="flex items-center gap-1.5">
                            <span class="text-[var(--muted)] text-[11px]">{ "Rol:" }</span>
                            <select
                                onchange={on_change_role}
                                class="bg-[var(--chip)] border border-[var(--line)] rounded-lg px-2 py-1 text-xs text-[var(--ink)] font-semibold focus:outline-none focus:border-sky-400"
                            >
                                <option value="Alumno" selected={*role == Role::Student}>{ "Alumno" }</option>
                                <option value="Docente" selected={*role == Role::Teacher}>{ "Docente" }</option>
                            </select>
                        </div>

                        // Selector de Modo: Local | Crear Online | Unirse con Código
                        <div class="w-full sm:w-auto grid grid-cols-3 sm:flex items-center gap-1 bg-[var(--bg)] p-0.5 rounded-lg border border-[var(--line)]">
                            <button
                                type="button"
                                onclick={let tab = tab.clone(); move |_| tab.set(ConnectionTab::Local)}
                                class={if *tab == ConnectionTab::Local {
                                    "px-1.5 sm:px-2.5 py-1 rounded-md text-[10px] sm:text-[10.5px] font-bold bg-sky-500 text-white transition-all cursor-pointer truncate text-center"
                                } else {
                                    "px-1.5 sm:px-2.5 py-1 rounded-md text-[10px] sm:text-[10.5px] font-medium text-[var(--muted)] hover:text-white transition-all cursor-pointer truncate text-center"
                                }}
                            >
                                { "Simulación Local" }
                            </button>
                            <button
                                type="button"
                                onclick={let tab = tab.clone(); move |_| tab.set(ConnectionTab::CreateOnline)}
                                class={if *tab == ConnectionTab::CreateOnline {
                                    "px-1.5 sm:px-2.5 py-1 rounded-md text-[10px] sm:text-[10.5px] font-bold bg-emerald-500 text-white transition-all cursor-pointer truncate text-center"
                                } else {
                                    "px-1.5 sm:px-2.5 py-1 rounded-md text-[10px] sm:text-[10.5px] font-medium text-[var(--muted)] hover:text-white transition-all cursor-pointer truncate text-center"
                                }}
                            >
                                { "Crear Sala Online" }
                            </button>
                            <button
                                type="button"
                                onclick={let tab = tab.clone(); move |_| tab.set(ConnectionTab::JoinOnline)}
                                class={if *tab == ConnectionTab::JoinOnline {
                                    "px-1.5 sm:px-2.5 py-1 rounded-md text-[10px] sm:text-[10.5px] font-bold bg-indigo-500 text-white transition-all cursor-pointer truncate text-center"
                                } else {
                                    "px-1.5 sm:px-2.5 py-1 rounded-md text-[10px] sm:text-[10.5px] font-medium text-[var(--muted)] hover:text-white transition-all cursor-pointer truncate text-center"
                                }}
                            >
                                { "Unirse con Código" }
                            </button>
                        </div>

                        {
                            if *tab == ConnectionTab::JoinOnline {
                                html! {
                                    <div class="flex items-center gap-1.5">
                                        <span class="text-[var(--muted)] text-[11px]">{ "Sala:" }</span>
                                        <input
                                            type="text"
                                            placeholder="Ej: RX-4829"
                                            value={(*room_code).clone()}
                                            oninput={on_input_code}
                                            class="bg-[var(--chip)] border border-indigo-500/50 rounded-lg px-2 py-1 text-xs text-sky-300 font-mono font-bold w-24 uppercase focus:outline-none focus:border-sky-400"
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
                        class="w-full sm:w-auto px-4 sm:px-5 py-2 rounded-lg bg-sky-500 text-white font-semibold text-xs tracking-wide shadow-md hover:bg-sky-400 active:scale-95 transition-all flex items-center justify-center gap-1.5 cursor-pointer"
                    >
                        <span>{ button_label }</span>
                        <span>{ "→" }</span>
                    </button>
                </div>
            </footer>
        </div>
    }
}
