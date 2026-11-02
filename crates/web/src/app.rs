//! Layout maestro y enrutamiento entre Galería y Operando.
//! Dueño: D (P0)

use common::protocol::dto::{ReactorType, Role, SimSpeed};
use yew::prelude::*;

use crate::components::detail_card::DetailCard;
use crate::components::github_team_modal::GithubTeamModal;
use crate::components::lobby::LobbyView;
use crate::components::pfr_axial_chart::PfrAxialChart;
use crate::components::reactor_stage_3d::ReactorStage3D;
use crate::components::scenarios_panel::ScenariosPanel;
use crate::components::telemetry_charts::TelemetryCharts;
use crate::components::time_bar::TimeBar;
use crate::components::van_heerden_modal::VanHeerdenModal;

/// Modo de visualización de la aplicación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoVista {
    /// Galería 3D interactiva para elegir reactor e identificarse.
    Galeria,
    /// Sala de simulación en vivo con panel de control e instrumentación.
    Operando,
}

/// Tema visual SCADA de la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Day,
    Dusk,
}

impl Theme {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Dusk => "dusk",
        }
    }
}

/// Actualiza el atributo `data-light` en el elemento raíz del DOM de forma segura.
fn update_theme_attribute(theme: Theme) {
    if let Some(element) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = element.set_attribute("data-light", theme.as_str());
    }
}

#[function_component(App)]
pub fn app() -> Html {
    let mode = use_state(|| ModoVista::Galeria);
    let selected_reactor = use_state(|| ReactorType::Cstr);
    let carousel_braked = use_state(|| false);
    let speed = use_state(|| SimSpeed::X1);
    let theme = use_state(|| Theme::Dusk);
    let focus_mode = use_state(|| false);
    let zoom_state = use_state(|| 1.0);
    let show_left_panel = use_state(|| true);
    let show_right_panel = use_state(|| true);
    let show_van_heerden = use_state(|| false);
    let user = use_state(|| ("Operador 1".to_string(), Role::Student));

    // Sincronizar tema visual con el atributo del DOM (sin unwrap)
    {
        let theme_val = *theme;
        use_effect_with(theme_val, move |&t| {
            update_theme_attribute(t);
            || ()
        });
    }

    // Callbacks de navegación y selección
    let on_select_reactor = {
        let selected_reactor = selected_reactor.clone();
        let carousel_braked = carousel_braked.clone();
        let zoom_state = zoom_state.clone();
        Callback::from(move |kind: ReactorType| {
            selected_reactor.set(kind);
            carousel_braked.set(true);
            zoom_state.set(1.0);
        })
    };

    let on_toggle_carousel_braked = {
        let carousel_braked = carousel_braked.clone();
        Callback::from(move |braked: bool| {
            carousel_braked.set(braked);
        })
    };

    let on_enter_simulation = {
        let user = user.clone();
        let mode = mode.clone();
        Callback::from(move |(user_name, user_role): (String, Role)| {
            user.set((user_name, user_role));
            mode.set(ModoVista::Operando);
        })
    };

    let on_go_to_lobby = {
        let mode = mode.clone();
        Callback::from(move |()| {
            mode.set(ModoVista::Galeria);
        })
    };

    let on_speed_change = {
        let speed = speed.clone();
        Callback::from(move |s: SimSpeed| {
            speed.set(s);
        })
    };

    let on_rewind = Callback::from(|_target_s: f64| {});

    let on_export_csv = Callback::from(|()| {});

    let on_toggle_focus = {
        let focus_mode = focus_mode.clone();
        Callback::from(move |()| {
            focus_mode.set(!*focus_mode);
        })
    };

    let on_toggle_left_panel = {
        let show_left_panel = show_left_panel.clone();
        Callback::from(move |()| {
            show_left_panel.set(!*show_left_panel);
        })
    };

    let on_toggle_right_panel = {
        let show_right_panel = show_right_panel.clone();
        Callback::from(move |()| {
            show_right_panel.set(!*show_right_panel);
        })
    };

    let on_toggle_closeup = {
        let zoom_state = zoom_state.clone();
        Callback::from(move |()| {
            let next = if *zoom_state > 2.0 { 1.0 } else { 2.6 };
            zoom_state.set(next);
        })
    };

    let on_open_van_heerden = {
        let show_van_heerden = show_van_heerden.clone();
        Callback::from(move |()| {
            show_van_heerden.set(true);
        })
    };

    let on_close_van_heerden = {
        let show_van_heerden = show_van_heerden.clone();
        Callback::from(move |()| {
            show_van_heerden.set(false);
        })
    };

    html! {
        <div class="relative w-screen h-screen overflow-hidden bg-[var(--bg)] text-[var(--ink)] flex flex-col font-sans-custom select-none">
            {
                match *mode {
                    ModoVista::Galeria => html! {
                        <div class="relative w-full h-full">
                            <ReactorStage3D
                                mode="gallery"
                                selected_reactor={*selected_reactor}
                                on_select_reactor={on_select_reactor.clone()}
                                carousel_braked={*carousel_braked}
                                on_toggle_carousel_braked={on_toggle_carousel_braked.clone()}
                                focus_mode={false}
                                zoom_state={*zoom_state}
                            />
                            <LobbyView
                                selected_reactor={*selected_reactor}
                                carousel_braked={*carousel_braked}
                                on_select_reactor={on_select_reactor.clone()}
                                on_toggle_carousel_braked={on_toggle_carousel_braked.clone()}
                                on_enter_simulation={on_enter_simulation}
                            />
                        </div>
                    },
                    ModoVista::Operando => html! {
                        <div class="relative w-full h-full flex flex-col">
                            <TimeBar
                                selected_reactor={*selected_reactor}
                                on_go_to_lobby={on_go_to_lobby.clone()}
                                speed={*speed}
                                on_speed_change={on_speed_change}
                                sim_time={0.0}
                                on_rewind={on_rewind}
                                on_export_csv={on_export_csv}
                                focus_mode={*focus_mode}
                                on_toggle_focus={on_toggle_focus}
                                show_left_panel={*show_left_panel}
                                on_toggle_left_panel={on_toggle_left_panel}
                                show_right_panel={*show_right_panel}
                                on_toggle_right_panel={on_toggle_right_panel}
                            />
                            <div class="flex-1 flex overflow-hidden">
                                {
                                    if !*focus_mode && *show_left_panel {
                                        html! {
                                            <ScenariosPanel
                                                current_reactor={*selected_reactor}
                                                on_select_reactor={on_select_reactor.clone()}
                                                on_open_van_heerden={on_open_van_heerden.clone()}
                                                on_go_to_lobby={on_go_to_lobby.clone()}
                                                is_lobby={false}
                                            />
                                        }
                                    } else {
                                        html! {}
                                    }
                                }
                                <div class="flex-1 flex flex-col overflow-hidden relative">
                                    <div class="flex-1 relative min-h-0 bg-[var(--bg)]">
                                        <ReactorStage3D
                                            mode="operating"
                                            selected_reactor={*selected_reactor}
                                            carousel_braked={*carousel_braked}
                                            focus_mode={*focus_mode}
                                            zoom_state={*zoom_state}
                                        />
                                    </div>
                                    {
                                        if !*focus_mode {
                                            html! {
                                                <div class="h-56 flex-shrink-0 bg-[var(--panel)] border-t border-[var(--line)] overflow-y-auto">
                                                    <TelemetryCharts />
                                                    {
                                                        if *selected_reactor == ReactorType::Pfr {
                                                            html! { <PfrAxialChart /> }
                                                        } else {
                                                            html! {}
                                                        }
                                                    }
                                                </div>
                                            }
                                        } else {
                                            html! {}
                                        }
                                    }
                                </div>
                                {
                                    if !*focus_mode && *show_right_panel {
                                        html! {
                                            <div class="w-[340px] h-full p-2.5 bg-[var(--panel)] border-l border-[var(--line)] overflow-hidden">
                                                <DetailCard
                                                    reactor_kind={*selected_reactor}
                                                    zoom_state={*zoom_state}
                                                    on_toggle_closeup={on_toggle_closeup}
                                                />
                                            </div>
                                        }
                                    } else {
                                        html! {}
                                    }
                                }
                            </div>
                        </div>
                    },
                }
            }

            {
                if *show_van_heerden {
                    html! {
                        <VanHeerdenModal on_close={on_close_van_heerden} />
                    }
                } else {
                    html! {}
                }
            }

            <GithubTeamModal />
        </div>
    }
}
