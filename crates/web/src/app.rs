//! Layout maestro y enrutamiento entre Galería y Operando.
//! Dueño: D (P0)

use common::protocol::dto::{
    BatchOpDto, BatchOpRequest, CommandPayload, CreateRoomRequest, PerturbationKind, ReactorType,
    Role, ScenarioKind, SimSpeed,
};
use room::Sala;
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

    // Motor de sala de simulación física en memoria (WASM local)
    let sala = use_mut_ref(|| {
        Sala::new(
            "A1B2".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Cstr,
                seed: 42,
            },
        )
    });

    let initial_snap = sala.borrow().snapshot();
    let initial_sample = initial_snap.latest_sample.clone();
    let pid_auto = use_state(|| initial_snap.pid_auto);
    let pid_sp = use_state(|| initial_snap.pid_sp_k);
    let manual_valve = use_state(|| initial_sample.valve_cmd_pct);
    let pid_params = use_state(|| (initial_snap.kp, initial_snap.ti, initial_snap.td));

    // Historial acumulado, snapshot actual y última muestra de telemetría reactiva
    let history_ref = use_mut_ref(|| vec![initial_sample.clone()]);
    let history_state = use_state(|| vec![initial_sample.clone()]);
    let latest_sample = use_state(|| Some(initial_sample));
    let latest_snapshot = use_state(|| Some(initial_snap));
    let sim_time = use_state(|| 0.0);

    // Sincronizar tema visual con el atributo del DOM (sin unwrap)
    {
        let theme_val = *theme;
        use_effect_with(theme_val, move |&t| {
            update_theme_attribute(t);
            || ()
        });
    }

    // Reinicializar sala cuando cambia el tipo de reactor seleccionado
    {
        let sala = sala.clone();
        let history_ref = history_ref.clone();
        let history_state = history_state.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        let sim_time = sim_time.clone();
        let pid_auto = pid_auto.clone();
        let pid_sp = pid_sp.clone();
        let manual_valve = manual_valve.clone();
        let pid_params = pid_params.clone();
        let speed = *speed;
        let selected_reactor = *selected_reactor;

        use_effect_with(selected_reactor, move |&reactor_type| {
            let mut s = Sala::new(
                "A1B2".to_string(),
                CreateRoomRequest {
                    reactor_type,
                    seed: 42,
                },
            );
            s.speed = speed;
            let snap = s.snapshot();
            let initial = snap.latest_sample.clone();
            pid_auto.set(snap.pid_auto);
            pid_sp.set(snap.pid_sp_k);
            manual_valve.set(initial.valve_cmd_pct);
            pid_params.set((snap.kp, snap.ti, snap.td));
            *sala.borrow_mut() = s;
            history_ref.borrow_mut().clear();
            history_ref.borrow_mut().push(initial.clone());
            history_state.set(vec![initial.clone()]);
            latest_sample.set(Some(initial));
            latest_snapshot.set(Some(snap));
            sim_time.set(0.0);
            || ()
        });
    }

    // Bucle de simulación física local a 5 Hz (200 ms -> 2 pasos de dt=0.1s = tiempo real en X1)
    {
        let sala = sala.clone();
        let history_ref = history_ref.clone();
        let history_state = history_state.clone();
        let latest_sample = latest_sample.clone();
        let sim_time = sim_time.clone();
        let mode = *mode;

        use_effect_with(mode, move |&m| {
            let mut interval_holder = None;
            if m == ModoVista::Operando {
                let interval = gloo_timers::callback::Interval::new(200, move || {
                    let mut s = sala.borrow_mut();
                    let mut new_samples = s.tick();
                    new_samples.extend(s.tick());
                    let t_now = s.reactor.simulation_time_seconds();
                    sim_time.set(t_now);

                    if !new_samples.is_empty() {
                        if let Some(last) = new_samples.last().cloned() {
                            latest_sample.set(Some(last));
                        }
                        let mut h = history_ref.borrow_mut();
                        h.extend(new_samples);
                        if h.len() > 3000 {
                            let sobrante = h.len() - 3000;
                            h.drain(..sobrante);
                        }
                        history_state.set(h.clone());
                    }
                });
                interval_holder = Some(interval);
            }

            move || {
                drop(interval_holder);
            }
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
        let sala = sala.clone();
        Callback::from(move |s: SimSpeed| {
            speed.set(s);
            let _ = sala
                .borrow_mut()
                .apply_command(None, CommandPayload::SetSimSpeed { speed: s });
        })
    };

    let on_apply_scenario = {
        let sala = sala.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        let pid_auto = pid_auto.clone();
        let pid_sp = pid_sp.clone();
        let manual_valve = manual_valve.clone();
        Callback::from(move |scenario: ScenarioKind| {
            let mut s = sala.borrow_mut();
            let _ = s.apply_command(
                None,
                CommandPayload::ApplyScenario {
                    scenario,
                    client_seq: 1,
                },
            );
            let snap = s.snapshot();
            pid_auto.set(snap.pid_auto);
            pid_sp.set(snap.pid_sp_k);
            manual_valve.set(snap.latest_sample.valve_cmd_pct);
            latest_sample.set(Some(snap.latest_sample.clone()));
            latest_snapshot.set(Some(snap));
        })
    };

    let on_apply_disturbance = {
        let sala = sala.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        Callback::from(move |perturbation: PerturbationKind| {
            let mut s = sala.borrow_mut();
            let _ = s.apply_command(
                None,
                CommandPayload::InjectPerturbation {
                    kind: perturbation,
                    client_seq: 1,
                },
            );
            let snap = s.snapshot();
            latest_sample.set(Some(snap.latest_sample.clone()));
            latest_snapshot.set(Some(snap));
        })
    };

    let on_toggle_pid_mode = {
        let sala = sala.clone();
        let pid_auto = pid_auto.clone();
        let pid_sp = pid_sp.clone();
        let latest_snapshot = latest_snapshot.clone();
        Callback::from(move |auto: bool| {
            pid_auto.set(auto);
            let mut s = sala.borrow_mut();
            let _ = s.apply_command(
                None,
                CommandPayload::SetPidMode {
                    auto,
                    setpoint_k: *pid_sp,
                    client_seq: 1,
                },
            );
            latest_snapshot.set(Some(s.snapshot()));
        })
    };

    let on_setpoint_change = {
        let sala = sala.clone();
        let pid_auto = pid_auto.clone();
        let pid_sp = pid_sp.clone();
        let latest_snapshot = latest_snapshot.clone();
        Callback::from(move |sp: f64| {
            pid_sp.set(sp);
            let mut s = sala.borrow_mut();
            let _ = s.apply_command(
                None,
                CommandPayload::SetPidMode {
                    auto: *pid_auto,
                    setpoint_k: sp,
                    client_seq: 1,
                },
            );
            latest_snapshot.set(Some(s.snapshot()));
        })
    };

    let on_manual_valve_change = {
        let sala = sala.clone();
        let manual_valve = manual_valve.clone();
        let latest_snapshot = latest_snapshot.clone();
        Callback::from(move |opening_pct: f64| {
            manual_valve.set(opening_pct);
            let mut s = sala.borrow_mut();
            let _ = s.apply_command(
                None,
                CommandPayload::SetValveManual {
                    opening_pct,
                    client_seq: 1,
                },
            );
            latest_snapshot.set(Some(s.snapshot()));
        })
    };

    let on_params_change = {
        let sala = sala.clone();
        let pid_params = pid_params.clone();
        let latest_snapshot = latest_snapshot.clone();
        Callback::from(move |(kp, ti, td): (f64, f64, f64)| {
            pid_params.set((kp, ti, td));
            let mut s = sala.borrow_mut();
            let _ = s.apply_command(
                None,
                CommandPayload::SetPidParams {
                    kp,
                    ti,
                    td,
                    client_seq: 1,
                },
            );
            latest_snapshot.set(Some(s.snapshot()));
        })
    };

    let on_batch_op = {
        let sala = sala.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        Callback::from(move |op: BatchOpDto| {
            let mut s = sala.borrow_mut();
            if s.apply_batch_op(None, BatchOpRequest { op, client_seq: 1 })
                .is_ok()
            {
                let snap = s.snapshot();
                latest_sample.set(Some(snap.latest_sample.clone()));
                latest_snapshot.set(Some(snap));
            }
        })
    };

    let on_rewind = {
        let sala = sala.clone();
        let history_ref = history_ref.clone();
        let history_state = history_state.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        let sim_time = sim_time.clone();
        Callback::from(move |target_s: f64| {
            let mut s = sala.borrow_mut();
            let restored = s.rewind_to(target_s);
            sim_time.set(restored);
            let mut h = history_ref.borrow_mut();
            h.retain(|s| s.sim_time_s <= restored);
            history_state.set(h.clone());
            let snap = s.snapshot();
            latest_sample.set(Some(snap.latest_sample.clone()));
            latest_snapshot.set(Some(snap));
        })
    };

    let on_export_csv = {
        let history_state = history_state.clone();
        let selected_reactor = *selected_reactor;
        Callback::from(move |()| {
            let csv = common::csv::to_csv(&history_state);
            let filename =
                format!("pipesplash_{:?}_telemetria.csv", selected_reactor).to_lowercase();
            let _ = crate::components::export_btn::descargar_csv(&filename, &csv);
        })
    };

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

    let on_zoom_change = {
        let zoom_state = zoom_state.clone();
        Callback::from(move |z: f64| {
            zoom_state.set(z);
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

    // Perfiles axiales PFR para el gráfico espacial
    let (pfr_axial_ca, pfr_axial_t) =
        latest_sample
            .as_ref()
            .map_or((Vec::new(), Vec::new()), |s| {
                (
                    s.axial_ca.as_ref().map_or(Vec::new(), |v| v.to_vec()),
                    s.axial_t.as_ref().map_or(Vec::new(), |v| v.to_vec()),
                )
            });

    let ca0_ref = latest_snapshot
        .as_ref()
        .map_or(2000.0, |sn| if sn.ca0 > 10.0 { sn.ca0 } else { 2000.0 });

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
                                on_zoom_change={on_zoom_change.clone()}
                                light_mode={theme.as_str()}
                                speed={*speed}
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
                                room_id="A1B2"
                                on_go_to_lobby={on_go_to_lobby.clone()}
                                speed={*speed}
                                on_speed_change={on_speed_change}
                                sim_time={*sim_time}
                                on_rewind={on_rewind}
                                on_export_csv={on_export_csv}
                                focus_mode={*focus_mode}
                                on_toggle_focus={on_toggle_focus}
                                show_left_panel={*show_left_panel}
                                on_toggle_left_panel={on_toggle_left_panel}
                                show_right_panel={*show_right_panel}
                                on_toggle_right_panel={on_toggle_right_panel}
                            >
                                <crate::components::export_btn::ExportBtn
                                    samples={(*history_state).clone()}
                                    reactor_name={Some(format!("{:?}", *selected_reactor).to_lowercase())}
                                />
                            </TimeBar>
                            <div class="flex-1 flex overflow-hidden">
                                {
                                    if !*focus_mode && *show_left_panel {
                                        html! {
                                            <ScenariosPanel
                                                current_reactor={*selected_reactor}
                                                on_select_reactor={on_select_reactor.clone()}
                                                on_apply_scenario={on_apply_scenario}
                                                on_apply_disturbance={on_apply_disturbance}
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
                                            on_zoom_change={on_zoom_change}
                                            light_mode={theme.as_str()}
                                            telemetry={(*latest_sample).clone()}
                                            snapshot={(*latest_snapshot).clone()}
                                            speed={*speed}
                                        />
                                    </div>
                                    {
                                        if !*focus_mode {
                                            html! {
                                                <div class="h-56 flex-shrink-0 bg-[var(--panel)] border-t border-[var(--line)] overflow-y-auto">
                                                    <TelemetryCharts
                                                        history={(*history_state).clone()}
                                                        current={(*latest_sample).clone()}
                                                    />
                                                    {
                                                        if *selected_reactor == ReactorType::Pfr {
                                                            html! {
                                                                <PfrAxialChart
                                                                    axial_ca={pfr_axial_ca}
                                                                    axial_t={pfr_axial_t}
                                                                />
                                                            }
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
                                                    t_real={latest_sample.as_ref().map(|s| s.t_real)}
                                                    t_measured={latest_sample.as_ref().map(|s| s.t_measured)}
                                                    ca={latest_sample.as_ref().map(|s| s.ca / ca0_ref)}
                                                    tj={latest_sample.as_ref().map(|s| s.tj)}
                                                    pid_auto={*pid_auto}
                                                    pid_sp={*pid_sp}
                                                    manual_valve_pct={latest_sample.as_ref().map_or(*manual_valve, |s| s.valve_cmd_pct)}
                                                    kp={pid_params.0}
                                                    ti={pid_params.1}
                                                    td={pid_params.2}
                                                    stiffness_warning={latest_sample.as_ref().is_some_and(|s| s.stiffness_warning)}
                                                    batch_phase={latest_sample.as_ref().and_then(|s| s.batch_phase)}
                                                    zoom_state={*zoom_state}
                                                    on_toggle_pid_mode={on_toggle_pid_mode}
                                                    on_setpoint_change={on_setpoint_change}
                                                    on_manual_valve_change={on_manual_valve_change}
                                                    on_params_change={on_params_change}
                                                    on_toggle_closeup={on_toggle_closeup}
                                                    on_batch_op={on_batch_op}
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
                if *show_van_heerden && *selected_reactor == ReactorType::Cstr {
                    let sample_ref = latest_sample.as_ref();
                    let snap_ref = latest_snapshot.as_ref();
                    let fj_live = sample_ref
                        .map_or(0.005, |s| (s.valve_cmd_pct / 100.0).clamp(0.0, 1.0) * 0.01);
                    html! {
                        <VanHeerdenModal
                            on_close={on_close_van_heerden}
                            current_temp={sample_ref.map_or(310.0, |s| s.t_real)}
                            coolant_temp={sample_ref.map_or(300.0, |s| s.tj)}
                            feed_flow={snap_ref.map_or(0.01, |snap| snap.f)}
                            fj={fj_live}
                            ca0={snap_ref.map_or(2000.0, |snap| snap.ca0)}
                            cb0={snap_ref.map_or(2000.0, |snap| snap.cb0)}
                            t0={snap_ref.map_or(300.0, |snap| snap.t0)}
                            tj0={snap_ref.map_or(290.0, |snap| snap.tj0)}
                            ca_live={sample_ref.map(|s| s.ca)}
                            cb_live={sample_ref.map(|s| s.cb)}
                            pid_sp={Some(*pid_sp)}
                            is_batch={*selected_reactor == ReactorType::Batch}
                        />
                    }
                } else {
                    html! {}
                }
            }

            <GithubTeamModal />
        </div>
    }
}
