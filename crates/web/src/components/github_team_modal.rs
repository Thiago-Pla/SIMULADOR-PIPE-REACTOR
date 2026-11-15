//! Modal flotante con el equipo docente/alumnos de FIUBA y persistencia manual en localStorage.
//! Dueño: D (P2)

use common::json::Json;
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;
use yew::prelude::*;

const STORAGE_KEY: &str = "pipesplash_team_members_v2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamMember {
    pub id: String,
    pub name: String,
    pub github: String,
    pub role: String,
}

fn default_members() -> Vec<TeamMember> {
    vec![
        TeamMember {
            id: "thiago".to_string(),
            name: "Thiago Pla".to_string(),
            github: "https://github.com/Thiago-Pla".to_string(),
            role: "Arquitectura, Visor 3D, Servidor & Módulo D".to_string(),
        },
        TeamMember {
            id: "nehuen".to_string(),
            name: "Nehuen Kendziura".to_string(),
            github: "https://github.com/Nehuenkend".to_string(),
            role: "Integrador Numérico, Batch/PFR & Módulo B".to_string(),
        },
        TeamMember {
            id: "tomas".to_string(),
            name: "Tomás Díaz Landaburu".to_string(),
            github: "https://github.com/TomasDiazLandaburu-FIUBA".to_string(),
            role: "Modelado Fisicoquímico, Telemetría & Módulo A".to_string(),
        },
        TeamMember {
            id: "marco".to_string(),
            name: "Marco Bollini".to_string(),
            github: "https://github.com/Marco-Bollini".to_string(),
            role: "Control PID, Salas Colaborativas & Módulo C".to_string(),
        },
    ]
}

fn load_members_from_storage() -> Vec<TeamMember> {
    let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) else {
        return default_members();
    };
    let Ok(Some(raw)) = storage.get_item(STORAGE_KEY) else {
        return default_members();
    };
    let Ok(Json::Arr(items)) = Json::parse(&raw) else {
        return default_members();
    };

    let mut out = Vec::new();
    for item in items {
        if let Json::Obj(fields) = item {
            let mut id = String::new();
            let mut name = String::new();
            let mut github = String::new();
            let mut role = String::new();
            for (k, v) in fields {
                if let Json::Str(s) = v {
                    match k.as_str() {
                        "id" => id = s,
                        "name" => name = s,
                        "github" => github = s,
                        "role" => role = s,
                        _ => {}
                    }
                }
            }
            if !name.is_empty() && !github.is_empty() {
                out.push(TeamMember {
                    id: if id.is_empty() { name.clone() } else { id },
                    name,
                    github,
                    role,
                });
            }
        }
    }

    if out.is_empty() {
        default_members()
    } else {
        out
    }
}

fn save_members_to_storage(members: &[TeamMember]) {
    let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) else {
        return;
    };
    let arr = Json::Arr(
        members
            .iter()
            .map(|m| {
                Json::Obj(vec![
                    ("id".to_string(), Json::string(&m.id)),
                    ("name".to_string(), Json::string(&m.name)),
                    ("github".to_string(), Json::string(&m.github)),
                    ("role".to_string(), Json::string(&m.role)),
                ])
            })
            .collect(),
    );
    let _ = storage.set_item(STORAGE_KEY, &arr.to_string());
}

#[function_component(GithubTeamModal)]
pub fn github_team_modal() -> Html {
    let is_open = use_state(|| false);
    let members = use_state(load_members_from_storage);
    let show_add_form = use_state(|| false);
    let new_name = use_state(String::new);
    let new_github = use_state(String::new);
    let new_role = use_state(|| "Integrante del Equipo FIUBA".to_string());

    let on_toggle = {
        let is_open = is_open.clone();
        Callback::from(move |_| is_open.set(!*is_open))
    };

    let on_input_name = {
        let new_name = new_name.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(input) = e
                .target()
                .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
            {
                new_name.set(input.value());
            }
        })
    };

    let on_input_github = {
        let new_github = new_github.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(input) = e
                .target()
                .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
            {
                new_github.set(input.value());
            }
        })
    };

    let on_input_role = {
        let new_role = new_role.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(input) = e
                .target()
                .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
            {
                new_role.set(input.value());
            }
        })
    };

    let on_save_member = {
        let members = members.clone();
        let new_name = new_name.clone();
        let new_github = new_github.clone();
        let new_role = new_role.clone();
        let show_add_form = show_add_form.clone();

        Callback::from(move |e: MouseEvent| {
            e.prevent_default();
            let name_trimmed = new_name.trim();
            let gh_trimmed = new_github.trim();
            if name_trimmed.is_empty() || gh_trimmed.is_empty() {
                return;
            }

            let clean_gh = if gh_trimmed.starts_with("http") {
                gh_trimmed.to_string()
            } else {
                format!("https://github.com/{}", gh_trimmed.trim_start_matches('@'))
            };

            let mut updated = (*members).clone();
            updated.push(TeamMember {
                id: format!("member-{}", updated.len() + 1),
                name: name_trimmed.to_string(),
                github: clean_gh,
                role: if new_role.trim().is_empty() {
                    "Integrante FIUBA".to_string()
                } else {
                    new_role.trim().to_string()
                },
            });
            save_members_to_storage(&updated);
            members.set(updated);
            new_name.set(String::new());
            new_github.set(String::new());
            show_add_form.set(false);
        })
    };

    html! {
        <div class="fixed top-2.5 left-2.5 sm:top-4 sm:left-4 md:top-5 md:left-6 z-50 select-none">
            <button
                onclick={on_toggle.clone()}
                class={classes!(
                    "jf-btn", "group", "flex", "items-center", "gap-1.5", "sm:gap-2", "!px-2", "sm:!px-3.5", "!py-1", "sm:!py-2", "shadow-md",
                    if *is_open { Some("on") } else { None }
                )}
                title="Ver repositorio e integrantes del proyecto en GitHub"
            >
                <svg class="w-3.5 h-3.5 sm:w-4 sm:h-4 fill-current transition-transform duration-300 group-hover:scale-110" viewBox="0 0 24 24">
                    <path
                        fill-rule="evenodd"
                        clip-rule="evenodd"
                        d="M12 2C6.477 2 2 6.484 2 12.017c0 4.425 2.865 8.18 6.839 9.504.5.092.682-.217.682-.483 0-.237-.008-.868-.013-1.703-2.782.605-3.369-1.343-3.369-1.343-.454-1.158-1.11-1.466-1.11-1.466-.908-.62.069-.608.069-.608 1.003.07 1.53 1.032 1.53 1.032.892 1.53 2.341 1.088 2.91.832.092-.647.35-1.088.636-1.338-2.22-.253-4.555-1.113-4.555-4.951 0-1.093.39-1.988 1.029-2.688-.103-.253-.446-1.272.098-2.65 0 0 .84-.27 2.75 1.026A9.564 9.564 0 0112 6.844c.85.004 1.705.115 2.504.337 1.909-1.296 2.747-1.027 2.747-1.027.546 1.379.202 2.398.1 2.651.64.7 1.028 1.595 1.028 2.688 0 3.848-2.339 4.695-4.566 4.943.359.309.678.92.678 1.855 0 1.338-.012 2.419-.012 2.747 0 .268.18.58.688.482A10.019 10.019 0 0022 12.017C22 6.484 17.522 2 12 2z"
                    />
                </svg>
                <span class="hidden min-[400px]:inline text-[10px] sm:text-xs font-semibold tracking-wider">{ "Integrantes" }</span>
                <span class={if *is_open {
                    "px-1.5 py-0.5 bg-black/25 text-[9.5px] sm:text-[10px] font-mono font-bold text-white rounded-md"
                } else {
                    "jf-tag !text-[9px] sm:!text-[9.5px]"
                }}>
                    { members.len() }
                </span>
            </button>

            {
                if *is_open {
                    html! {
                        <div class="jf-card !bg-[#0c141d]/95 backdrop-blur-md border border-[var(--line)] absolute top-10 sm:top-12 left-0 w-[min(22rem,calc(100vw-1.25rem))] max-h-[calc(100dvh-4.5rem)] overflow-y-auto p-3.5 sm:p-4 shadow-xl flex flex-col gap-3 text-left text-[var(--ink)]">
                            <div class="flex items-center justify-between pb-2.5 border-b border-[var(--line)]">
                                <div>
                                    <div class="jf-ct">
                                        <span>{ "EQUIPO DEL PROYECTO" }</span>
                                    </div>
                                    <h4 class="font-display text-sm font-bold text-[var(--ink)] tracking-tight mt-1">
                                        { "Integrantes del Proyecto" }
                                    </h4>
                                    <p class="jf-tiny mt-0.5">
                                        { "Taller de Programación 95.08 · FIUBA UBA" }
                                    </p>
                                </div>
                                <button
                                    onclick={on_toggle}
                                    class="jf-btn !px-2 !py-1 !text-[10px]"
                                >
                                    { "✕" }
                                </button>
                            </div>

                            <a
                                href="https://github.com/Thiago-Pla/SIMULADOR-PIPE-REACTOR"
                                target="_blank"
                                rel="noopener noreferrer"
                                class="p-2.5 rounded-xl bg-[#091018]/85 border border-[var(--teal)]/45 hover:border-[var(--coral)] transition-all flex items-center justify-between group"
                            >
                                <div class="flex items-center gap-2">
                                    <span class="jf-dot !mr-0" />
                                    <div class="text-left">
                                        <div class="text-[11px] font-bold text-[var(--ink)] group-hover:text-[var(--coral)] transition-colors">
                                            { "SIMULADOR-PIPE-REACTOR" }
                                        </div>
                                        <div class="text-[9.5px] text-[var(--mid)]">
                                            { "github.com/Thiago-Pla/SIMULADOR-PIPE-REACTOR" }
                                        </div>
                                    </div>
                                </div>
                                <span class="text-xs text-[var(--teal)] group-hover:text-[var(--coral)] font-bold">{ "↗" }</span>
                            </a>

                            <div class="flex flex-col gap-2 max-h-72 overflow-y-auto pr-1">
                                {
                                    for members.iter().map(|m| {
                                        let handle = m.github
                                            .trim_start_matches("https://github.com/")
                                            .trim_end_matches('/');
                                        let member_id = m.id.clone();
                                        let can_remove = members.len() > 4;
                                        let on_remove = {
                                            let members = members.clone();
                                            Callback::from(move |e: MouseEvent| {
                                                e.stop_propagation();
                                                let updated: Vec<TeamMember> = members
                                                    .iter()
                                                    .filter(|item| item.id != member_id)
                                                    .cloned()
                                                    .collect();
                                                save_members_to_storage(&updated);
                                                members.set(updated);
                                            })
                                        };

                                        html! {
                                            <div
                                                key={m.id.clone()}
                                                class="p-2 rounded-xl bg-[#091018]/85 hover:bg-[#12202f] border border-[var(--line)] transition-all flex items-center justify-between"
                                            >
                                                <div class="min-w-0 text-left">
                                                    <div class="text-xs font-bold text-[var(--ink)] truncate">
                                                        { &m.name }
                                                    </div>
                                                    <div class="text-[10px] text-[var(--teal)] truncate font-mono">
                                                        { format!("@{handle}") }
                                                    </div>
                                                    <div class="text-[9.5px] text-[var(--mid)] truncate">
                                                        { &m.role }
                                                    </div>
                                                </div>

                                                <div class="flex items-center gap-1.5 flex-shrink-0 ml-2">
                                                    <a
                                                        href={m.github.clone()}
                                                        target="_blank"
                                                        rel="noopener noreferrer"
                                                        class="jf-btn !px-2 !py-1 !text-[10px]"
                                                    >
                                                        { "Perfil ↗" }
                                                    </a>
                                                    {
                                                        if can_remove {
                                                            html! {
                                                                <button
                                                                    onclick={on_remove}
                                                                    class="text-[var(--mid)] hover:text-[var(--coral)] p-1 text-[11px] cursor-pointer font-bold"
                                                                    title="Quitar"
                                                                >
                                                                    { "✕" }
                                                                </button>
                                                            }
                                                        } else {
                                                            html! {}
                                                        }
                                                    }
                                                </div>
                                            </div>
                                        }
                                    })
                                }
                            </div>

                            {
                                if *show_add_form {
                                    html! {
                                        <div class="p-2.5 rounded-xl bg-[#091018]/90 border border-[var(--line)] flex flex-col gap-2 text-xs">
                                            <div class="jf-tiny font-bold text-[var(--coral)]">
                                                { "Añadir Integrante" }
                                            </div>
                                            <input
                                                type="text"
                                                placeholder="Nombre completo"
                                                value={(*new_name).clone()}
                                                oninput={on_input_name}
                                                class="bg-[#080d14] border border-[var(--line)] rounded-lg px-2.5 py-1.5 text-[var(--ink)] text-xs focus:outline-none focus:border-[var(--coral)]"
                                            />
                                            <input
                                                type="text"
                                                placeholder="GitHub (ej: usuario o link)"
                                                value={(*new_github).clone()}
                                                oninput={on_input_github}
                                                class="bg-[#080d14] border border-[var(--line)] rounded-lg px-2.5 py-1.5 text-[var(--ink)] text-xs focus:outline-none focus:border-[var(--coral)]"
                                            />
                                            <input
                                                type="text"
                                                placeholder="Rol o módulo"
                                                value={(*new_role).clone()}
                                                oninput={on_input_role}
                                                class="bg-[#080d14] border border-[var(--line)] rounded-lg px-2.5 py-1.5 text-[var(--ink)] text-xs focus:outline-none focus:border-[var(--coral)]"
                                            />
                                            <div class="flex items-center justify-end gap-2 pt-1">
                                                <button
                                                    type="button"
                                                    onclick={let show = show_add_form.clone(); move |_| show.set(false)}
                                                    class="jf-btn !py-1 !px-2.5 !text-[10px]"
                                                >
                                                    { "Cancelar" }
                                                </button>
                                                <button
                                                    type="button"
                                                    onclick={on_save_member}
                                                    class="jf-btn on !py-1 !px-3 !text-[10px]"
                                                >
                                                    { "Guardar" }
                                                </button>
                                            </div>
                                        </div>
                                    }
                                } else {
                                    html! {
                                        <button
                                            onclick={let show = show_add_form.clone(); move |_| show.set(true)}
                                            class="jf-btn !border-dashed w-full text-center !text-[10.5px]"
                                        >
                                            { "+ Agregar otro integrante" }
                                        </button>
                                    }
                                }
                            }
                        </div>
                    }
                } else {
                    html! {}
                }
            }
        </div>
    }
}
