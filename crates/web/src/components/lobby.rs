use common::protocol::dto::{AccessMode, GuestAccessPolicy, ReactorType, Role};
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, HtmlSelectElement};
use yew::platform::spawn_local;
use yew::prelude::*;

use crate::components::fiuba_medallion::FiubaMedallion;
use crate::state::Transport;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LobbyEntryMode {
    Local,
    CreateOnline { guest_policy: GuestAccessPolicy },
    JoinOnline(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbyEnterRequest {
    pub user_name: String,
    pub role: Role,
    pub access_mode: AccessMode,
    pub mode: LobbyEntryMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionTab {
    Local,
    CreateOnline,
    JoinOnline,
}

#[must_use]
pub const fn resolve_lobby_access_mode(
    tab: ConnectionTab,
    selected: AccessMode,
    detected_policy: Option<GuestAccessPolicy>,
) -> AccessMode {
    match tab {
        ConnectionTab::Local | ConnectionTab::CreateOnline => AccessMode::Editor,
        ConnectionTab::JoinOnline => match detected_policy {
            Some(GuestAccessPolicy::ViewerOnly) => AccessMode::Viewer,
            Some(GuestAccessPolicy::EditorOrViewer) | None => selected,
        },
    }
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

struct ReactorCardInfo {
    kind: ReactorType,
    title: &'static str,
    desc: &'static str,
    badge: &'static str,
}

const REACTORS: [ReactorCardInfo; 3] = [
    ReactorCardInfo {
        kind: ReactorType::Pfr,
        title: "Reactor PFR",
        desc: "Rector Tabular De Flujo Piston. Ilumina el punto caliente (hot spot) axial.",
        badge: "Multitubular",
    },
    ReactorCardInfo {
        kind: ReactorType::Batch,
        title: "Reactor Batch",
        desc: "Rector Discontinuo Por Lotes con 4 fases: Reposo, Carga, Reaccion y Vaciado.",
        badge: "Por Lotes",
    },
    ReactorCardInfo {
        kind: ReactorType::Cstr,
        title: "Reactor CSTR",
        desc: "Reactor Continuo De Tanque Agitado. Grafico de las curvas de Van Heerden",
        badge: "Continuo",
    },
];

#[function_component(LobbyView)]
pub fn lobby_view(props: &LobbyViewProps) -> Html {
    let user_name = use_state(|| "Operador 1".to_string());
    let role = use_state(|| Role::Student);
    let access_mode = use_state(|| AccessMode::Editor);
    let guest_policy = use_state(|| GuestAccessPolicy::EditorOrViewer);
    let detected_guest_policy = use_state(|| None::<GuestAccessPolicy>);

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

    {
        let detected_guest_policy = detected_guest_policy.clone();
        let access_mode = access_mode.clone();
        let tab_val = *tab;
        let code_val = (*room_code).clone();
        use_effect_with((tab_val, code_val), move |(active_tab, raw_code)| {
            if *active_tab == ConnectionTab::JoinOnline {
                let clean_code = raw_code.trim().to_uppercase();
                if clean_code.is_empty() {
                    detected_guest_policy.set(None);
                } else {
                    let detected_guest_policy = detected_guest_policy.clone();
                    let access_mode = access_mode.clone();
                    spawn_local(async move {
                        match Transport::fetch_room_info_http(
                            crate::app::api_base_url(),
                            &clean_code,
                        )
                        .await
                        {
                            Ok(info) => {
                                detected_guest_policy.set(Some(info.guest_policy));
                                if info.guest_policy == GuestAccessPolicy::ViewerOnly {
                                    access_mode.set(AccessMode::Viewer);
                                }
                            }
                            Err(_) => {
                                detected_guest_policy.set(None);
                            }
                        }
                    });
                }
            } else {
                detected_guest_policy.set(None);
            }
            || ()
        });
    }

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

    let on_change_access_mode = {
        let access_mode = access_mode.clone();
        Callback::from(move |e: Event| {
            if let Some(select) = e
                .target()
                .and_then(|t| t.dyn_into::<HtmlSelectElement>().ok())
            {
                if select.value() == "viewer" {
                    access_mode.set(AccessMode::Viewer);
                } else {
                    access_mode.set(AccessMode::Editor);
                }
            }
        })
    };

    let on_change_guest_policy = {
        let guest_policy = guest_policy.clone();
        Callback::from(move |e: Event| {
            if let Some(select) = e
                .target()
                .and_then(|t| t.dyn_into::<HtmlSelectElement>().ok())
            {
                if select.value() == "viewer_only" {
                    guest_policy.set(GuestAccessPolicy::ViewerOnly);
                } else {
                    guest_policy.set(GuestAccessPolicy::EditorOrViewer);
                }
            }
        })
    };

    let on_enter = {
        let on_enter_sim = props.on_enter_simulation.clone();
        let on_enter_with_mode = props.on_enter_with_mode.clone();
        let user_name = user_name.clone();
        let role = role.clone();
        let access_mode = access_mode.clone();
        let guest_policy = guest_policy.clone();
        let detected_guest_policy = detected_guest_policy.clone();
        let tab = tab.clone();
        let room_code = room_code.clone();

        Callback::from(move |_| {
            let name = if user_name.trim().is_empty() {
                "Operador 1".to_string()
            } else {
                user_name.trim().to_string()
            };

            if let Some(cb) = &on_enter_with_mode {
                let effective_access =
                    resolve_lobby_access_mode(*tab, *access_mode, *detected_guest_policy);
                let mode = match *tab {
                    ConnectionTab::Local => LobbyEntryMode::Local,
                    ConnectionTab::CreateOnline => LobbyEntryMode::CreateOnline {
                        guest_policy: *guest_policy,
                    },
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
                    access_mode: effective_access,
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
            <div class="pointer-events-auto fixed top-2.5 right-2.5 sm:top-4 sm:right-4 md:top-5 md:right-6 z-40">
                <FiubaMedallion size={48} class_name={classes!("!w-10", "!h-10", "sm:!w-12", "sm:!h-12")} />
            </div>

            <header class="pointer-events-auto w-full flex justify-center items-start pt-12 sm:pt-1 sm:px-32 md:px-44">
                <div class="jf-card px-4 sm:px-6 py-2 sm:py-3 flex flex-col items-center justify-center max-w-full text-center">
                    <h1 class="font-display text-sm sm:text-xl md:text-2xl lg:text-3xl font-bold tracking-tight text-white leading-tight">
                        { "Simulador Web De Reactores Químicos" }
                    </h1>
                    <p class="text-[10.5px] sm:text-xs font-medium text-[var(--coral)] mt-0.5 tracking-normal leading-tight">
                        { "Hecho por estudiantes FIUBA Ingeniería Informática" }
                    </p>
                </div>
            </header>

            <div class="flex-1 pointer-events-none" />

            <footer class="pointer-events-auto max-w-5xl mx-auto w-full flex flex-col gap-1.5 sm:gap-2.5 max-h-[58dvh] sm:max-h-none overflow-y-auto sm:overflow-visible no-scrollbar">
                <div class="grid grid-cols-1 sm:grid-cols-3 gap-2 sm:gap-3">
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
                                        "jf-card", "p-3", "sm:p-3.5", "text-left", "transition-all", "duration-200",
                                        "flex", "flex-col", "justify-between", "cursor-pointer", "min-w-0",
                                        if is_selected {
                                            "!border-[var(--coral)] ring-1 ring-[var(--coral)] !bg-[#121f2d]/95"
                                        } else {
                                            "hover:!border-[var(--coral)]/60 hover:!bg-[#101b27]/90"
                                        }
                                    )}
                                >
                                    <div class="w-full">
                                        <div class="flex items-center justify-between gap-2 mb-1.5 sm:mb-2">
                                            <h3 class="font-display text-sm sm:text-base md:text-lg font-bold text-white tracking-tight leading-snug border-l-[3.5px] border-[var(--coral)] pl-2.5 text-left">
                                                { r.title }
                                            </h3>
                                            <span class={if is_selected { "jf-tag hot flex-shrink-0" } else { "jf-tag flex-shrink-0" }}>
                                                { r.badge }
                                            </span>
                                        </div>
                                        <p class="text-[11px] sm:text-xs text-[#b8d4d8] leading-relaxed text-left">
                                            { r.desc }
                                        </p>
                                    </div>

                                    <div class="w-full mt-2 pt-1.5 border-t border-[var(--line)] flex items-center justify-between gap-1 text-[10px] sm:text-[11px]">
                                        <span class={if is_selected { "font-semibold text-[var(--coral)] uppercase tracking-wide" } else { "font-semibold text-[var(--teal)] uppercase tracking-wide" }}>
                                            <span class="sm:hidden">{ if is_selected { "● Fijado" } else { "Seleccionar" } }</span>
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

                <div class="jf-card p-2 sm:p-2.5 flex flex-col sm:flex-row sm:flex-wrap items-stretch sm:items-center justify-between gap-2 sm:gap-3 text-xs">
                    <div class="flex flex-wrap items-center gap-2 sm:gap-3">
                        <div class="grid grid-cols-[1fr_auto] sm:flex w-full sm:w-auto items-center gap-2 sm:gap-3">
                            <div class="flex items-center gap-1.5 min-w-0">
                                <span class="jf-tiny">{ "Operador:" }</span>
                                <input
                                    type="text"
                                    value={(*user_name).clone()}
                                    oninput={on_input_user}
                                    class="bg-[#091018]/90 border border-[var(--line)] rounded-lg px-2 py-1 text-xs text-[var(--ink)] font-semibold w-full sm:w-28 min-w-0 focus:outline-none focus:border-[var(--coral)]"
                                />
                            </div>

                            <div class="flex items-center gap-1.5">
                                <span class="jf-tiny">{ "Rol:" }</span>
                                <select
                                    onchange={on_change_role}
                                    class="bg-[#091018]/90 border border-[var(--line)] rounded-lg px-2 py-1 text-xs text-[var(--ink)] font-semibold focus:outline-none focus:border-[var(--coral)]"
                                >
                                    <option value="Alumno" selected={*role == Role::Student} class="bg-[#0c141d] text-[var(--ink)]">{ "Alumno" }</option>
                                    <option value="Docente" selected={*role == Role::Teacher} class="bg-[#0c141d] text-[var(--ink)]">{ "Docente" }</option>
                                </select>
                            </div>
                        </div>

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
                            match *tab {
                                ConnectionTab::CreateOnline => html! {
                                    <div class="flex flex-wrap items-center gap-2 sm:gap-3 w-full sm:w-auto">
                                        <div class="flex items-center gap-1.5">
                                            <span class="jf-tiny">{ "Permiso:" }</span>
                                            <select
                                                disabled=true
                                                title="El creador de la sala siempre ingresa como Editor"
                                                class="bg-[#091018]/90 border border-[var(--line)] rounded-lg px-2 py-1 text-xs text-[var(--ink)] font-semibold opacity-85 cursor-not-allowed focus:outline-none"
                                            >
                                                <option value="editor" selected=true class="bg-[#0c141d] text-[var(--ink)]">
                                                    { "Editor" }
                                                </option>
                                            </select>
                                        </div>
                                        <div class="flex items-center gap-1.5">
                                            <span class="jf-tiny">{ "Invitados:" }</span>
                                            <select
                                                onchange={on_change_guest_policy}
                                                class="bg-[#091018]/90 border border-[var(--line)] rounded-lg px-2 py-1 text-xs text-[var(--ink)] font-semibold focus:outline-none focus:border-[var(--coral)]"
                                            >
                                                <option value="editor_or_viewer" selected={*guest_policy == GuestAccessPolicy::EditorOrViewer} class="bg-[#0c141d] text-[var(--ink)]">
                                                    { "Editor" }
                                                </option>
                                                <option value="viewer_only" selected={*guest_policy == GuestAccessPolicy::ViewerOnly} class="bg-[#0c141d] text-[var(--ink)]">
                                                    { "Solo Visualizador" }
                                                </option>
                                            </select>
                                        </div>
                                    </div>
                                },
                                ConnectionTab::JoinOnline => html! {
                                    <div class="flex flex-wrap items-center gap-2 sm:gap-3 w-full sm:w-auto">
                                        <div class="flex items-center gap-1.5 flex-1 sm:flex-initial">
                                            <span class="jf-tiny">{ "Sala:" }</span>
                                            <input
                                                type="text"
                                                placeholder="Ej: RX-4829"
                                                value={(*room_code).clone()}
                                                oninput={on_input_code}
                                                class="bg-[#091018]/90 border border-[var(--coral)]/60 rounded-lg px-2 py-1 text-xs text-[var(--ink)] font-mono font-bold flex-1 sm:flex-initial sm:w-24 uppercase focus:outline-none focus:border-[var(--coral)]"
                                            />
                                        </div>
                                        {
                                            if *detected_guest_policy == Some(GuestAccessPolicy::ViewerOnly) {
                                                html! {
                                                    <div class="flex items-center gap-1.5">
                                                        <span class="jf-tiny">{ "Permiso:" }</span>
                                                        <select
                                                            disabled=true
                                                            title="El creador restringió esta sala a Solo Visualizador"
                                                            class="bg-[#091018]/90 border border-[var(--line)] rounded-lg px-2 py-1 text-xs text-[var(--ink)] font-semibold opacity-85 cursor-not-allowed focus:outline-none"
                                                        >
                                                            <option value="viewer" selected=true class="bg-[#0c141d] text-[var(--ink)]">
                                                                { "Visualizador" }
                                                            </option>
                                                        </select>
                                                    </div>
                                                }
                                            } else {
                                                html! {
                                                    <div class="flex items-center gap-1.5">
                                                        <span class="jf-tiny">{ "Permiso:" }</span>
                                                        <select
                                                            onchange={on_change_access_mode}
                                                            class="bg-[#091018]/90 border border-[var(--line)] rounded-lg px-2 py-1 text-xs text-[var(--ink)] font-semibold focus:outline-none focus:border-[var(--coral)]"
                                                        >
                                                            <option value="editor" selected={*access_mode == AccessMode::Editor} class="bg-[#0c141d] text-[var(--ink)]">
                                                                { "Editor" }
                                                            </option>
                                                            <option value="viewer" selected={*access_mode == AccessMode::Viewer} class="bg-[#0c141d] text-[var(--ink)]">
                                                                { "Visualizador" }
                                                            </option>
                                                        </select>
                                                    </div>
                                                }
                                            }
                                        }
                                    </div>
                                },
                                ConnectionTab::Local => html! {},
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_lobby_access_mode() {
        assert_eq!(
            resolve_lobby_access_mode(
                ConnectionTab::Local,
                AccessMode::Viewer,
                Some(GuestAccessPolicy::ViewerOnly)
            ),
            AccessMode::Editor
        );
        assert_eq!(
            resolve_lobby_access_mode(
                ConnectionTab::CreateOnline,
                AccessMode::Viewer,
                Some(GuestAccessPolicy::ViewerOnly)
            ),
            AccessMode::Editor
        );
        assert_eq!(
            resolve_lobby_access_mode(
                ConnectionTab::JoinOnline,
                AccessMode::Editor,
                Some(GuestAccessPolicy::ViewerOnly)
            ),
            AccessMode::Viewer
        );
        assert_eq!(
            resolve_lobby_access_mode(
                ConnectionTab::JoinOnline,
                AccessMode::Editor,
                Some(GuestAccessPolicy::EditorOrViewer)
            ),
            AccessMode::Editor
        );
        assert_eq!(
            resolve_lobby_access_mode(
                ConnectionTab::JoinOnline,
                AccessMode::Viewer,
                Some(GuestAccessPolicy::EditorOrViewer)
            ),
            AccessMode::Viewer
        );
        assert_eq!(
            resolve_lobby_access_mode(ConnectionTab::JoinOnline, AccessMode::Viewer, None),
            AccessMode::Viewer
        );
    }
}
