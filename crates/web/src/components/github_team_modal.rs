//! Modal flotante con el equipo docente/alumnos de FIUBA.
//! Dueño: D (P2)

use yew::prelude::*;

#[function_component(GithubTeamModal)]
pub fn github_team_modal() -> Html {
    let is_open = use_state(|| false);

    let on_toggle = {
        let is_open = is_open.clone();
        Callback::from(move |_| is_open.set(!*is_open))
    };

    html! {
        <div class="fixed bottom-3 left-3 z-50 select-none">
            {
                if *is_open {
                    html! {
                        <div class="mb-2 w-72 bg-[var(--panel)] border border-[var(--line)] rounded-xl p-3 shadow-2xl text-xs text-[var(--ink)] backdrop-blur-md">
                            <div class="flex items-center justify-between pb-2 border-b border-[var(--line)] mb-2">
                                <span class="font-bold text-[11px] uppercase tracking-wider text-sky-400">
                                    { "SIMULADOR-PIPE-REACTOR" }
                                </span>
                                <button
                                    onclick={on_toggle.clone()}
                                    class="text-[var(--muted)] hover:text-white font-bold cursor-pointer"
                                >
                                    { "✕" }
                                </button>
                            </div>
                            <p class="text-[10px] text-[var(--muted)] mb-2">
                                { "Taller de Programación (95.08) · Facultad de Ingeniería de la Universidad de Buenos Aires." }
                            </p>
                            <div class="flex flex-col gap-1 text-[10.5px]">
                                <div class="p-1.5 rounded bg-[var(--chip)] border border-[var(--line)] font-medium">
                                    { "👨‍💻 Equipo de Desarrollo FIUBA" }
                                </div>
                            </div>
                        </div>
                    }
                } else {
                    html! {}
                }
            }

            <button
                onclick={on_toggle}
                class="px-2.5 py-1 rounded-full bg-[var(--chip)]/90 backdrop-blur-md border border-[var(--line)] text-[10.5px] font-medium text-[var(--muted)] hover:text-white flex items-center gap-1.5 shadow-lg transition-all cursor-pointer"
                title="Equipo de desarrollo FIUBA"
            >
                <span>{ "👥" }</span>
                <span>{ "Equipo FIUBA" }</span>
            </button>
        </div>
    }
}
