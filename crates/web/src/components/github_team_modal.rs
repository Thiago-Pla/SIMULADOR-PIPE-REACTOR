use yew::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamMember {
    pub id: &'static str,
    pub name: &'static str,
    pub github: &'static str,
}

const TEAM_MEMBERS: [TeamMember; 4] = [
    TeamMember {
        id: "thiago",
        name: "Thiago Pla",
        github: "https://github.com/Thiago-Pla",
    },
    TeamMember {
        id: "nehuen",
        name: "Nehuen Kendziura",
        github: "https://github.com/Nehuenkend",
    },
    TeamMember {
        id: "tomas",
        name: "Tomás Díaz Landaburu",
        github: "https://github.com/TomasDiazLandaburu-FIUBA",
    },
    TeamMember {
        id: "marco",
        name: "Marco Bollini",
        github: "https://github.com/Marco-Bollini",
    },
];

#[function_component(GithubTeamModal)]
pub fn github_team_modal() -> Html {
    let is_open = use_state(|| false);

    let on_toggle = {
        let is_open = is_open.clone();
        Callback::from(move |_| is_open.set(!*is_open))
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
                    { TEAM_MEMBERS.len() }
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
                                    for TEAM_MEMBERS.iter().map(|m| {
                                        let handle = m.github
                                            .trim_start_matches("https://github.com/")
                                            .trim_end_matches('/');

                                        html! {
                                            <div
                                                key={m.id}
                                                class="p-2 rounded-xl bg-[#091018]/85 hover:bg-[#12202f] border border-[var(--line)] transition-all flex items-center justify-between"
                                            >
                                                <div class="min-w-0 text-left">
                                                    <div class="text-xs font-bold text-[var(--ink)] truncate">
                                                        { m.name }
                                                    </div>
                                                    <div class="text-[10px] text-[var(--teal)] truncate font-mono">
                                                        { format!("@{handle}") }
                                                    </div>
                                                </div>

                                                <div class="flex items-center gap-1.5 flex-shrink-0 ml-2">
                                                    <a
                                                        href={m.github}
                                                        target="_blank"
                                                        rel="noopener noreferrer"
                                                        class="jf-btn !px-2 !py-1 !text-[10px]"
                                                    >
                                                        { "Perfil ↗" }
                                                    </a>
                                                </div>
                                            </div>
                                        }
                                    })
                                }
                            </div>
                        </div>
                    }
                } else {
                    html! {}
                }
            }
        </div>
    }
}
