//! Vista de Lobby / Galería 3D para selección de reactor e ingreso a sala.
//! Dueño: D (P0)

use common::protocol::dto::{ReactorType, Role};
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, HtmlSelectElement};
use yew::prelude::*;

use crate::components::fiuba_medallion::FiubaMedallion;

#[derive(Properties, PartialEq)]
pub struct LobbyViewProps {
    pub selected_reactor: ReactorType,
    pub carousel_braked: bool,
    pub on_select_reactor: Callback<ReactorType>,
    pub on_toggle_carousel_braked: Callback<bool>,
    pub on_enter_simulation: Callback<(String, Role)>,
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

    let on_toggle_brake = {
        let on_toggle = props.on_toggle_carousel_braked.clone();
        let braked = props.carousel_braked;
        Callback::from(move |_| {
            on_toggle.emit(!braked);
        })
    };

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
        let user_name = user_name.clone();
        let role = role.clone();
        Callback::from(move |_| {
            let name = if user_name.trim().is_empty() {
                "Operador 1".to_string()
            } else {
                (*user_name).clone()
            };
            on_enter_sim.emit((name, *role));
        })
    };

    let selected_str = match props.selected_reactor {
        ReactorType::Cstr => "CSTR",
        ReactorType::Batch => "BATCH",
        ReactorType::Pfr => "PFR",
    };

    html! {
        <div class="absolute inset-0 pointer-events-none z-30 flex flex-col justify-between p-4 md:p-6 select-none">
            // Emblema FIUBA superior izquierdo
            <div class="absolute top-4 left-4 md:top-6 md:left-6 pointer-events-auto flex items-center gap-3 z-40">
                <FiubaMedallion size={54} />
                <div class="hidden sm:flex flex-col">
                    <span class="text-white font-bold text-xs tracking-wider uppercase">{ "FIUBA" }</span>
                    <span class="text-[10px] text-[var(--muted)] font-medium leading-tight">{ "Universidad de Buenos Aires" }</span>
                </div>
            </div>

            // Título superior central
            <header class="text-center pointer-events-auto pt-2">
                <h1 class="text-3xl md:text-5xl font-bold tracking-tight text-white drop-shadow-sm">
                    { "Simulador de Reactores Químicos" }
                </h1>
                <p class="text-xs md:text-sm text-sky-400 font-medium mt-1.5 max-w-xl mx-auto tracking-wide">
                    { "3D interactivo Open Source · Hecho por alumnos de UBA" }
                </p>
            </header>

            // Espaciador central transparente para visualización de reactores
            <div class="flex-1 pointer-events-none" />

            // Barra inferior de selección de reactores e ingreso a sala
            <footer class="pointer-events-auto max-w-4xl mx-auto w-full flex flex-col gap-2.5">
                // Píldora de estado y freno de giro cilíndrico
                <div class="flex justify-center mb-0.5">
                    <button
                        onclick={on_toggle_brake}
                        class="px-3.5 py-1 rounded-full text-[11px] font-medium backdrop-blur-md border transition-all flex items-center gap-2 shadow-sm bg-[var(--panel)]/85 border-[var(--line)] hover:border-sky-500/50 hover:bg-[var(--panel-elevated)] text-[var(--ink)] cursor-pointer"
                        title={if props.carousel_braked { "Haz clic para reanudar la rotación cilíndrica libre de los reactores" } else { "Haz clic para fijar la posición actual" }}
                    >
                        {
                            if props.carousel_braked {
                                html! {
                                    <>
                                        <span class="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
                                        <span class="text-[var(--muted)]">{ "Modelo fijado:" }</span>
                                        <span class="text-white font-semibold uppercase tracking-wider">{ selected_str }</span>
                                        <span class="text-sky-400 font-medium ml-1">{ "· Clic para reanudar giro ⟳" }</span>
                                    </>
                                }
                            } else {
                                html! {
                                    <>
                                        <span class="w-2 h-2 rounded-full bg-sky-400 animate-pulse" />
                                        <span class="text-sky-300 font-semibold">{ "⟳ Rotación Cilíndrica Activa" }</span>
                                        <span class="text-[var(--muted)] ml-1">{ "· Elige una tarjeta abajo para fijar en el medio" }</span>
                                    </>
                                }
                            }
                        }
                    </button>
                </div>

                // 3 Tarjetas de selección de reactores
                <div class="grid grid-cols-3 gap-2.5">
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
                                        "p-3", "rounded-xl", "text-left", "border", "transition-all", "duration-200", "shadow-md",
                                        "flex", "flex-col", "justify-between", "cursor-pointer",
                                        if is_selected {
                                            "bg-[var(--panel-elevated)] border-sky-500 ring-2 ring-sky-500/40"
                                        } else {
                                            "bg-[var(--panel)] border-[var(--line)] hover:border-sky-500/40 hover:bg-[var(--panel-elevated)]"
                                        }
                                    )}
                                >
                                    <div>
                                        <div class="flex items-center justify-between mb-1">
                                            <span
                                                class="px-1.5 py-0.5 rounded text-[9.5px] font-bold uppercase tracking-wider text-white"
                                                style={format!("background-color: {}", r.color)}
                                            >
                                                { r.badge }
                                            </span>
                                            <span class="text-[10px] text-[var(--muted)] font-medium hidden sm:inline">
                                                { r.subtitle }
                                            </span>
                                        </div>
                                        <h3 class="text-base font-bold text-white">
                                            { r.title }
                                        </h3>
                                        <p class="text-[11px] text-[var(--muted)] mt-0.5 leading-snug text-justify hyphens-auto">
                                            { r.desc }
                                        </p>
                                    </div>

                                    <div class="mt-2 pt-1.5 border-t border-[var(--line)] flex items-center justify-between text-[11px]">
                                        <span class="font-semibold text-sky-400">
                                            { if is_selected { "● Fijado en centro" } else { "Seleccionar" } }
                                        </span>
                                        <span class="text-xs text-sky-400 font-bold">{ "→" }</span>
                                    </div>
                                </button>
                            }
                        })
                    }
                </div>

                // Barra de ingreso a la sala de simulación
                <div class="bg-[var(--panel)] border border-[var(--line)] rounded-xl p-2.5 shadow-lg flex flex-wrap items-center justify-between gap-3 text-xs">
                    <div class="flex items-center gap-3">
                        <div class="flex items-center gap-1.5">
                            <span class="text-[var(--muted)] text-[11px]">{ "Operador:" }</span>
                            <input
                                type="text"
                                value={(*user_name).clone()}
                                oninput={on_input_user}
                                class="bg-[var(--chip)] border border-[var(--line)] rounded-lg px-2.5 py-1 text-xs text-[var(--ink)] font-semibold w-28 focus:outline-none focus:border-sky-400"
                            />
                        </div>

                        <div class="flex items-center gap-1.5">
                            <span class="text-[var(--muted)] text-[11px]">{ "Rol:" }</span>
                            <select
                                onchange={on_change_role}
                                class="bg-[var(--chip)] border border-[var(--line)] rounded-lg px-2.5 py-1 text-xs text-[var(--ink)] font-semibold focus:outline-none focus:border-sky-400"
                            >
                                <option value="Alumno" selected={*role == Role::Student}>{ "Alumno" }</option>
                                <option value="Docente" selected={*role == Role::Teacher}>{ "Docente" }</option>
                            </select>
                        </div>
                    </div>

                    <button
                        onclick={on_enter}
                        class="px-5 py-2 rounded-lg bg-sky-500 text-white font-semibold text-xs tracking-wide shadow-md hover:bg-sky-400 active:scale-95 transition-all flex items-center gap-1.5 cursor-pointer"
                    >
                        <span>{ "Iniciar Simulación en Vivo" }</span>
                        <span>{ "→" }</span>
                    </button>
                </div>
            </footer>
        </div>
    }
}
