use common::protocol::dto::{
    AccessMode, ActiveUserDto, BatchOpDto, BatchOpRequest, CommandPayload, CreateRoomRequest,
    CreateRoomResponse, GuestAccessPolicy, JoinRoomRequest, JoinRoomResponse, PerturbationKind,
    ReactorType, Role, RoomEvent, ScenarioKind, SimSpeed,
};
use room::Sala;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use yew::platform::spawn_local;
use yew::prelude::*;

use crate::components::detail_card::DetailCard;
use crate::components::github_team_modal::GithubTeamModal;
use crate::components::lobby::{LobbyEnterRequest, LobbyEntryMode, LobbyView};
use crate::components::pfr_axial_chart::PfrAxialModal;
use crate::components::pid_panel::{diluted_concentrations, flows_from_feed};
use crate::components::reactor_stage_3d::ReactorStage3D;
use crate::components::room_activity_stack::RoomActivityStack;
use crate::components::scenarios_panel::ScenariosPanel;
use crate::components::telemetry_charts::TelemetryCharts;
use crate::components::time_bar::TimeBar;
use crate::components::van_heerden_modal::VanHeerdenModal;
use crate::state::{ClientState, Transport};

const FALLBACK_SERVER_URL: &str = "http://localhost:3000";
const CHART_HISTORY_WINDOW: usize = 120;

#[must_use]
pub fn resolve_api_base_url(configured: Option<&str>) -> &str {
    match configured {
        Some(url) => url.trim().trim_end_matches('/'),
        None => FALLBACK_SERVER_URL,
    }
}

#[must_use]
pub fn api_base_url() -> &'static str {
    resolve_api_base_url(option_env!("PIPESPLASH_API_URL"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoVista {
    Galeria,
    Operando,
}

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

fn update_theme_attribute(theme: Theme) {
    if let Some(element) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = element.set_attribute("data-light", theme.as_str());
    }
}

fn is_compact_width() -> bool {
    web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|v| v.as_f64())
        .is_some_and(|w| w < 1024.0)
}

fn detect_room_from_url() -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    let query = search.strip_prefix('?')?;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k == "room"
            && !v.trim().is_empty()
        {
            return Some(v.trim().to_uppercase());
        }
    }
    None
}

async fn create_room_on_server(
    base_url: &str,
    reactor_type: ReactorType,
    guest_policy: GuestAccessPolicy,
) -> Result<CreateRoomResponse, String> {
    let req = CreateRoomRequest {
        reactor_type,
        seed: 42,
        guest_policy,
    };
    Transport::create_room_http(base_url, &req).await
}

async fn join_room_on_server(
    base_url: &str,
    room_id: &str,
    user_name: &str,
    role: Role,
    access_mode: AccessMode,
    creator_token: Option<String>,
) -> Result<JoinRoomResponse, String> {
    let req = JoinRoomRequest {
        user_name: user_name.to_string(),
        role,
        access_mode,
        creator_token,
    };
    Transport::join_room_http(base_url, room_id, &req).await
}

async fn send_command_with_user(
    base_url: &str,
    room_id: &str,
    user_name: &str,
    cmd: &CommandPayload,
) -> Result<(), String> {
    Transport::send_command_with_user_http(base_url, room_id, cmd, Some(user_name)).await
}

async fn send_batch_op_with_user(
    base_url: &str,
    room_id: &str,
    user_name: &str,
    op: BatchOpDto,
) -> Result<(), String> {
    let req = BatchOpRequest { op, client_seq: 1 };
    Transport::send_batch_op_with_user_http(base_url, room_id, &req, Some(user_name)).await
}

#[function_component(App)]
pub fn app() -> Html {
    let mode = use_state(|| ModoVista::Galeria);
    let selected_reactor = use_state(|| ReactorType::Cstr);
    let carousel_braked = use_state(|| false);
    let speed = use_state(|| SimSpeed::Paused);
    let theme = use_state(|| Theme::Dusk);
    let focus_mode = use_state(|| false);
    let zoom_state = use_state(|| 1.0);
    let cutaway_state = use_state(|| false);
    let initial_compact = is_compact_width();
    let is_compact_viewport = use_state(|| initial_compact);
    let show_left_panel = use_state(|| !initial_compact);
    let show_right_panel = use_state(|| !initial_compact);
    let show_charts = use_state(|| true);
    let last_compact_ref = use_mut_ref(|| initial_compact);
    let show_van_heerden = use_state(|| false);
    let show_pfr_axial = use_state(|| false);
    let show_activity_panel = use_state(|| false);
    let show_leave_online_confirm = use_state(|| false);
    let user = use_state(|| ("Operador 1".to_string(), Role::Student));
    let access_mode = use_state(|| AccessMode::Editor);
    let is_read_only = *access_mode == AccessMode::Viewer;

    let url_room = use_memo((), |_| detect_room_from_url());
    let room_id_state = use_state(|| detect_room_from_url().unwrap_or_else(|| "LOCAL".to_string()));
    let is_online = use_state(|| false);
    let active_users = use_state(|| {
        vec![ActiveUserDto {
            user_name: "Operador 1".to_string(),
            role: Role::Student,
            access_mode: AccessMode::Editor,
            last_control: None,
        }]
    });
    let recent_events = use_state(Vec::<RoomEvent>::new);
    let feed_flows = use_state(|| (0.005_f64, 0.005_f64));
    let pending_commands_ref = use_mut_ref(|| 0_u32);
    let local_edit_seq_ref = use_mut_ref(|| 0_u64);

    let sala = use_mut_ref(|| {
        let mut s = Sala::new(
            "A1B2".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Cstr,
                seed: 42,
                guest_policy: GuestAccessPolicy::EditorOrViewer,
            },
        );
        s.speed = SimSpeed::Paused;
        s
    });

    let initial_snap = sala.borrow().snapshot();
    let initial_sample = initial_snap.latest_sample.clone();
    let pid_auto = use_state(|| initial_snap.pid_auto);
    let pid_sp = use_state(|| initial_snap.pid_sp_k);
    let manual_valve = use_state(|| initial_sample.valve_cmd_pct);
    let pid_params = use_state(|| (initial_snap.kp, initial_snap.ti, initial_snap.td));

    let client_state_ref = use_mut_ref(|| {
        let mut initial_state = ClientState::new("LOCAL".to_string(), ReactorType::Cstr);
        initial_state.history.push(initial_sample.clone());
        initial_state.snapshot = Some(initial_snap.clone());
        initial_state
    });
    let history_state = use_state(|| vec![initial_sample.clone()]);
    let latest_sample = use_state(|| Some(initial_sample));
    let latest_snapshot = use_state(|| Some(initial_snap));
    let sim_time = use_state(|| 0.0);

    {
        let theme_val = *theme;
        use_effect_with(theme_val, move |&t| {
            update_theme_attribute(t);
            || ()
        });
    }

    {
        let is_compact_viewport = is_compact_viewport.clone();
        let show_left_panel = show_left_panel.clone();
        let show_right_panel = show_right_panel.clone();
        let last_compact_ref = last_compact_ref.clone();

        use_effect_with((), move |_| {
            let win_opt = web_sys::window();
            let closure_opt = win_opt.as_ref().map(|win| {
                let is_compact_viewport = is_compact_viewport.clone();
                let show_left_panel = show_left_panel.clone();
                let show_right_panel = show_right_panel.clone();
                let last_compact_ref = last_compact_ref.clone();

                let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
                    let now_compact = is_compact_width();
                    let mut last = last_compact_ref.borrow_mut();
                    if *last != now_compact {
                        *last = now_compact;
                        is_compact_viewport.set(now_compact);
                        show_left_panel.set(!now_compact);
                        show_right_panel.set(!now_compact);
                    }
                });
                let _ = win.add_event_listener_with_callback("resize", cb.as_ref().unchecked_ref());
                cb
            });

            move || {
                if let (Some(win), Some(cb)) = (win_opt, closure_opt) {
                    let _ = win
                        .remove_event_listener_with_callback("resize", cb.as_ref().unchecked_ref());
                }
            }
        });
    }

    {
        let sala = sala.clone();
        let client_state_ref = client_state_ref.clone();
        let history_state = history_state.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        let sim_time = sim_time.clone();
        let pid_auto = pid_auto.clone();
        let pid_sp = pid_sp.clone();
        let manual_valve = manual_valve.clone();
        let pid_params = pid_params.clone();
        let feed_flows = feed_flows.clone();
        let recent_events = recent_events.clone();
        let is_online = *is_online;
        let speed = speed.clone();
        let selected_reactor = *selected_reactor;

        use_effect_with(selected_reactor, move |&reactor_type| {
            if !is_online {
                speed.set(SimSpeed::Paused);
                let mut s = Sala::new(
                    "A1B2".to_string(),
                    CreateRoomRequest {
                        reactor_type,
                        seed: 42,
                        guest_policy: GuestAccessPolicy::EditorOrViewer,
                    },
                );
                s.speed = SimSpeed::Paused;
                let snap = s.snapshot();
                let initial = snap.latest_sample.clone();
                pid_auto.set(snap.pid_auto);
                pid_sp.set(snap.pid_sp_k);
                manual_valve.set(initial.valve_cmd_pct);
                pid_params.set((snap.kp, snap.ti, snap.td));
                feed_flows.set(s.feed_flows);
                recent_events.set(snap.recent_events.clone());
                *sala.borrow_mut() = s;
                {
                    let mut client = client_state_ref.borrow_mut();
                    client.reactor = reactor_type;
                    client.latest_seq_id = snap.latest_seq_id;
                    client.epoch = snap.epoch;
                    client.history.clear();
                    client.history.push(initial.clone());
                    client.snapshot = Some(snap.clone());
                }
                history_state.set(vec![initial.clone()]);
                latest_sample.set(Some(initial));
                latest_snapshot.set(Some(snap));
                sim_time.set(0.0);
            }
            || ()
        });
    }

    {
        let sala = sala.clone();
        let client_state_ref = client_state_ref.clone();
        let pending_commands_ref = pending_commands_ref.clone();
        let local_edit_seq_ref = local_edit_seq_ref.clone();
        let history_state = history_state.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        let active_users = active_users.clone();
        let recent_events = recent_events.clone();
        let feed_flows = feed_flows.clone();
        let sim_time = sim_time.clone();
        let speed_state = speed.clone();
        let pid_auto_state = pid_auto.clone();
        let pid_sp_state = pid_sp.clone();
        let pid_params_state = pid_params.clone();
        let manual_valve_state = manual_valve.clone();
        let access_mode_state = access_mode.clone();
        let current_user_name = user.0.clone();
        let mode = *mode;
        let online = *is_online;
        let room_code = (*room_id_state).clone();

        use_effect_with(
            (mode, online, room_code, current_user_name),
            move |&(m, is_http, ref r_id, ref u_name)| {
            let mut interval_holder = None;
            if m == ModoVista::Operando {
                let r_id_owned = r_id.clone();
                let poll_in_flight = std::rc::Rc::new(std::cell::Cell::new(false));
                let current_user_name = u_name.clone();
                let interval = gloo_timers::callback::Interval::new(200, move || {
                    if is_http {
                        if poll_in_flight.get() {
                            return;
                        }
                        poll_in_flight.set(true);
                        let poll_flag = poll_in_flight.clone();
                        let (since, ep) = {
                            let client = client_state_ref.borrow();
                            (client.latest_seq_id, client.epoch)
                        };
                        let pending_before = *pending_commands_ref.borrow();
                        let seq_before = *local_edit_seq_ref.borrow();
                        let r_id_req = r_id_owned.clone();
                        let current_user_name = current_user_name.clone();
                        let client_state_ref = client_state_ref.clone();
                        let pending_commands_ref = pending_commands_ref.clone();
                        let local_edit_seq_ref = local_edit_seq_ref.clone();
                        let history_state = history_state.clone();
                        let latest_sample = latest_sample.clone();
                        let latest_snapshot = latest_snapshot.clone();
                        let active_users = active_users.clone();
                        let recent_events = recent_events.clone();
                        let feed_flows = feed_flows.clone();
                        let sim_time = sim_time.clone();
                        let speed_state = speed_state.clone();
                        let pid_auto_state = pid_auto_state.clone();
                        let pid_sp_state = pid_sp_state.clone();
                        let pid_params_state = pid_params_state.clone();
                        let manual_valve_state = manual_valve_state.clone();
                        let access_mode_state = access_mode_state.clone();

                        spawn_local(async move {
                            let fetch_result = Transport::fetch_telemetry_http(
                                api_base_url(),
                                &r_id_req,
                                since,
                                ep,
                                Some(&current_user_name),
                            )
                            .await;
                            poll_flag.set(false);
                            if let Ok(resp) = fetch_result {
                                let mut client = client_state_ref.borrow_mut();
                                if resp.epoch < client.epoch {
                                    return;
                                }
                                let had_snapshot = resp.snapshot.clone();
                                let had_control = resp.control_state.clone();
                                let had_new_samples = !resp.samples.is_empty();

                                client.apply_telemetry_response(resp);

                                    client.apply_telemetry_response(resp);

                                    let can_sync_controls = pending_before == 0
                                        && *pending_commands_ref.borrow() == 0
                                        && *local_edit_seq_ref.borrow() == seq_before;

                                    if can_sync_controls {
                                        speed_state.set(client.speed);
                                    }
                                    active_users.set(client.active_users.clone());
                                    recent_events.set(client.recent_events.clone());

                                    if let Some(active) = client
                                        .active_users
                                        .iter()
                                        .find(|u| u.user_name == current_user_name)
                                    {
                                        access_mode_state.set(active.access_mode);
                                    }

                                    if let Some(snap) = had_snapshot {
                                        pid_auto_state.set(snap.pid_auto);
                                        pid_sp_state.set(snap.pid_sp_k);
                                        pid_params_state.set((snap.kp, snap.ti, snap.td));
                                        manual_valve_state.set(snap.latest_sample.valve_cmd_pct);
                                        if let Some(ref ctrl) = had_control {
                                            feed_flows.set((ctrl.flow_a, ctrl.flow_b));
                                        } else {
                                            feed_flows
                                                .set(flows_from_feed(snap.f, snap.ca0, snap.cb0));
                                        }
                                        sim_time.set(snap.sim_time_s);
                                        latest_sample.set(Some(snap.latest_sample.clone()));
                                        latest_snapshot.set(client.snapshot.clone());
                                    } else {
                                        if had_new_samples
                                            && let Some(last) = client.latest_sample().cloned()
                                        {
                                            sim_time.set(last.sim_time_s);
                                            latest_sample.set(Some(last.clone()));
                                            if had_control.is_none() {
                                                if *access_mode_state == AccessMode::Viewer {
                                                    pid_sp_state.set(last.pid_sp);
                                                    manual_valve_state.set(last.valve_cmd_pct);
                                                } else if *pid_auto_state {
                                                    manual_valve_state.set(last.valve_cmd_pct);
                                                }
                                            }
                                        }

                                        if (can_sync_controls
                                            || *access_mode_state == AccessMode::Viewer)
                                            && let Some(ctrl) = had_control
                                        {
                                            pid_auto_state.set(ctrl.pid_auto);
                                            pid_sp_state.set(ctrl.pid_sp_k);
                                            pid_params_state.set((ctrl.kp, ctrl.ti, ctrl.td));
                                            manual_valve_state.set(ctrl.valve_cmd_pct);
                                            feed_flows.set((ctrl.flow_a, ctrl.flow_b));
                                            latest_snapshot.set(client.snapshot.clone());

                                            if !had_new_samples {
                                                let base_sample = (*latest_sample)
                                                    .clone()
                                                    .or_else(|| client.latest_sample().cloned());
                                                if let Some(mut sample) = base_sample {
                                                    sample.ca = ctrl.ca;
                                                    sample.cb = ctrl.cb;
                                                    sample.t_real = ctrl.t_real;
                                                    sample.t_measured = ctrl.t_measured;
                                                    sample.tj = ctrl.tj;
                                                    sample.valve_cmd_pct = ctrl.valve_cmd_pct;
                                                    sample.pid_sp = ctrl.pid_sp_k;
                                                    sample.stiffness_warning =
                                                        ctrl.stiffness_warning;
                                                    sample.batch_phase = ctrl.batch_phase;
                                                    latest_sample.set(Some(sample));
                                                }
                                            }
                                        }
                                    }

                                    history_state.set(client.recent_history(CHART_HISTORY_WINDOW));
                                }
                            });
                        } else {
                            let mut s = sala.borrow_mut();
                            let _ = s.tick();
                            let _ = s.tick();
                            let t_now = s.reactor.simulation_time_seconds();
                            sim_time.set(t_now);

                            let (since, ep) = {
                                let client = client_state_ref.borrow();
                                (client.latest_seq_id, client.epoch)
                            };
                            let resp = s.telemetry_since(since, ep);
                            if !resp.samples.is_empty() || resp.snapshot.is_some() {
                                let had_snapshot = resp.snapshot.clone();
                                let mut client = client_state_ref.borrow_mut();
                                client.apply_telemetry_response(resp);
                                if let Some(snap) = had_snapshot {
                                    pid_auto_state.set(snap.pid_auto);
                                    pid_sp_state.set(snap.pid_sp_k);
                                    pid_params_state.set((snap.kp, snap.ti, snap.td));
                                    manual_valve_state.set(snap.latest_sample.valve_cmd_pct);
                                    feed_flows.set(s.feed_flows);
                                    active_users.set(snap.active_users.clone());
                                    recent_events.set(snap.recent_events.clone());
                                    latest_sample.set(Some(snap.latest_sample.clone()));
                                    latest_snapshot.set(Some(snap));
                                } else if let Some(last) = client.latest_sample().cloned() {
                                    if *pid_auto_state {
                                        manual_valve_state.set(last.valve_cmd_pct);
                                    }
                                    latest_sample.set(Some(last));
                                    let snap = s.snapshot();
                                    active_users.set(snap.active_users.clone());
                                    recent_events.set(snap.recent_events.clone());
                                    latest_snapshot.set(Some(snap));
                                }
                                history_state.set(client.recent_history(CHART_HISTORY_WINDOW));
                            }
                        }
                    });
                    interval_holder = Some(interval);
                }

                move || {
                    drop(interval_holder);
                }
            },
        );
    }

    {
        let mode = *mode;
        let online = *is_online;
        let room_code = (*room_id_state).clone();
        let user_name = user.0.clone();

        use_effect_with(
            (mode, online, room_code, user_name),
            move |&(m, is_http, ref r_id, ref u_name)| {
                let win_opt = web_sys::window();
                let listeners = if m == ModoVista::Operando && is_http && !u_name.trim().is_empty()
                {
                    win_opt.as_ref().map(|win| {
                        let sent_leave = std::rc::Rc::new(std::cell::Cell::new(false));

                        let r_id_pagehide = r_id.clone();
                        let u_name_pagehide = u_name.clone();
                        let sent_pagehide = sent_leave.clone();
                        let on_pagehide =
                            Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
                                if !sent_pagehide.replace(true) {
                                    let _ = Transport::leave_room_beacon(
                                        api_base_url(),
                                        &r_id_pagehide,
                                        &u_name_pagehide,
                                    );
                                }
                            });

                        let r_id_beforeunload = r_id.clone();
                        let u_name_beforeunload = u_name.clone();
                        let sent_beforeunload = sent_leave;
                        let on_beforeunload =
                            Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
                                if !sent_beforeunload.replace(true) {
                                    let _ = Transport::leave_room_beacon(
                                        api_base_url(),
                                        &r_id_beforeunload,
                                        &u_name_beforeunload,
                                    );
                                }
                            });

                        let _ = win.add_event_listener_with_callback(
                            "pagehide",
                            on_pagehide.as_ref().unchecked_ref(),
                        );
                        let _ = win.add_event_listener_with_callback(
                            "beforeunload",
                            on_beforeunload.as_ref().unchecked_ref(),
                        );

                        (on_pagehide, on_beforeunload)
                    })
                } else {
                    None
                };

                move || {
                    if let (Some(win), Some((on_pagehide, on_beforeunload))) = (win_opt, listeners)
                    {
                        let _ = win.remove_event_listener_with_callback(
                            "pagehide",
                            on_pagehide.as_ref().unchecked_ref(),
                        );
                        let _ = win.remove_event_listener_with_callback(
                            "beforeunload",
                            on_beforeunload.as_ref().unchecked_ref(),
                        );
                    }
                }
            },
        );
    }

    {
        let mode = *mode;
        let online = *is_online;
        let room_code = (*room_id_state).clone();
        let user_name = user.0.clone();

        use_effect_with(
            (mode, online, room_code, user_name),
            move |&(m, is_http, ref r_id, ref u_name)| {
                let win_opt = web_sys::window();
                let listeners = if m == ModoVista::Operando && is_http && !u_name.trim().is_empty()
                {
                    win_opt.as_ref().map(|win| {
                        let sent_leave = std::rc::Rc::new(std::cell::Cell::new(false));

                        let r_id_pagehide = r_id.clone();
                        let u_name_pagehide = u_name.clone();
                        let sent_pagehide = sent_leave.clone();
                        let on_pagehide =
                            Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
                                if !sent_pagehide.replace(true) {
                                    let _ = Transport::leave_room_beacon(
                                        api_base_url(),
                                        &r_id_pagehide,
                                        &u_name_pagehide,
                                    );
                                }
                            });

                        let r_id_beforeunload = r_id.clone();
                        let u_name_beforeunload = u_name.clone();
                        let sent_beforeunload = sent_leave;
                        let on_beforeunload =
                            Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
                                if !sent_beforeunload.replace(true) {
                                    let _ = Transport::leave_room_beacon(
                                        api_base_url(),
                                        &r_id_beforeunload,
                                        &u_name_beforeunload,
                                    );
                                }
                            });

                        let _ = win.add_event_listener_with_callback(
                            "pagehide",
                            on_pagehide.as_ref().unchecked_ref(),
                        );
                        let _ = win.add_event_listener_with_callback(
                            "beforeunload",
                            on_beforeunload.as_ref().unchecked_ref(),
                        );

                        (on_pagehide, on_beforeunload)
                    })
                } else {
                    None
                };

                move || {
                    if let (Some(win), Some((on_pagehide, on_beforeunload))) = (win_opt, listeners)
                    {
                        let _ = win.remove_event_listener_with_callback(
                            "pagehide",
                            on_pagehide.as_ref().unchecked_ref(),
                        );
                        let _ = win.remove_event_listener_with_callback(
                            "beforeunload",
                            on_beforeunload.as_ref().unchecked_ref(),
                        );
                    }
                }
            },
        );
    }

    let on_select_reactor = {
        let selected_reactor = selected_reactor.clone();
        let carousel_braked = carousel_braked.clone();
        let zoom_state = zoom_state.clone();
        let cutaway_state = cutaway_state.clone();
        Callback::from(move |kind: ReactorType| {
            selected_reactor.set(kind);
            carousel_braked.set(true);
            zoom_state.set(1.0);
            cutaway_state.set(false);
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
        let access_mode = access_mode.clone();
        let mode = mode.clone();
        let is_online = is_online.clone();
        let speed = speed.clone();
        let sala = sala.clone();
        let zoom_state = zoom_state.clone();
        let cutaway_state = cutaway_state.clone();
        Callback::from(move |(user_name, user_role): (String, Role)| {
            user.set((user_name, user_role));
            access_mode.set(AccessMode::Editor);
            is_online.set(false);
            speed.set(SimSpeed::Paused);
            sala.borrow_mut().speed = SimSpeed::Paused;
            zoom_state.set(1.0);
            cutaway_state.set(false);
            mode.set(ModoVista::Operando);
        })
    };

    let on_enter_with_mode = {
        let user = user.clone();
        let access_mode = access_mode.clone();
        let mode = mode.clone();
        let is_online = is_online.clone();
        let speed = speed.clone();
        let zoom_state = zoom_state.clone();
        let cutaway_state = cutaway_state.clone();
        let room_id_state = room_id_state.clone();
        let selected_reactor = selected_reactor.clone();
        let sala = sala.clone();
        let pid_auto = pid_auto.clone();
        let pid_sp = pid_sp.clone();
        let manual_valve = manual_valve.clone();
        let pid_params = pid_params.clone();
        let feed_flows = feed_flows.clone();
        let active_users = active_users.clone();
        let recent_events = recent_events.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        let client_state_ref = client_state_ref.clone();
        let history_state = history_state.clone();
        let sim_time = sim_time.clone();

        Callback::from(move |req: LobbyEnterRequest| {
            let user_name = req.user_name.clone();
            let user_role = req.role;
            let requested_access = req.access_mode;

            match req.mode {
                LobbyEntryMode::Local => {
                    access_mode.set(requested_access);
                    is_online.set(false);
                    let initial_speed = if requested_access == AccessMode::Viewer {
                        SimSpeed::X1
                    } else {
                        SimSpeed::Paused
                    };
                    speed.set(initial_speed);
                    let mut s = sala.borrow_mut();
                    s.speed = initial_speed;
                    let join_resp = s.join(JoinRoomRequest {
                        user_name,
                        role: user_role,
                        access_mode: requested_access,
                        creator_token: None,
                    });
                    user.set((join_resp.assigned_user_name, user_role));
                    access_mode.set(join_resp.assigned_access);
                    let snap = join_resp.snapshot;
                    pid_auto.set(snap.pid_auto);
                    pid_sp.set(snap.pid_sp_k);
                    pid_params.set((snap.kp, snap.ti, snap.td));
                    manual_valve.set(snap.latest_sample.valve_cmd_pct);
                    feed_flows.set(s.feed_flows);
                    sim_time.set(snap.sim_time_s);
                    {
                        let mut client = client_state_ref.borrow_mut();
                        client.room_id = snap.room_id.clone();
                        client.reactor = snap.reactor_type;
                        client.latest_seq_id = snap.latest_seq_id;
                        client.epoch = snap.epoch;
                        client.history.clear();
                        client.history.push(snap.latest_sample.clone());
                        client.snapshot = Some(snap.clone());
                    }
                    history_state.set(vec![snap.latest_sample.clone()]);
                    latest_sample.set(Some(snap.latest_sample.clone()));
                    active_users.set(snap.active_users.clone());
                    recent_events.set(snap.recent_events.clone());
                    latest_snapshot.set(Some(snap));
                    zoom_state.set(1.0);
                    cutaway_state.set(false);
                    mode.set(ModoVista::Operando);
                }
                LobbyEntryMode::CreateOnline { guest_policy } => {
                    let reactor_kind = *selected_reactor;
                    let user = user.clone();
                    let access_mode = access_mode.clone();
                    let is_online = is_online.clone();
                    let speed = speed.clone();
                    let zoom_state = zoom_state.clone();
                    let cutaway_state = cutaway_state.clone();
                    let room_id_state = room_id_state.clone();
                    let selected_reactor = selected_reactor.clone();
                    let mode = mode.clone();
                    let sala = sala.clone();
                    let pid_auto = pid_auto.clone();
                    let pid_sp = pid_sp.clone();
                    let manual_valve = manual_valve.clone();
                    let pid_params = pid_params.clone();
                    let feed_flows = feed_flows.clone();
                    let active_users = active_users.clone();
                    let recent_events = recent_events.clone();
                    let latest_sample = latest_sample.clone();
                    let latest_snapshot = latest_snapshot.clone();
                    let client_state_ref = client_state_ref.clone();
                    let history_state = history_state.clone();
                    let sim_time = sim_time.clone();

                    spawn_local(async move {
                        if let Ok(created) =
                            create_room_on_server(api_base_url(), reactor_kind, guest_policy).await
                            && let Ok(mut join_resp) = join_room_on_server(
                                api_base_url(),
                                &created.room_id,
                                &user_name,
                                user_role,
                                AccessMode::Editor,
                                created.creator_token,
                            )
                            .await
                        {
                            let _ = send_command_with_user(
                                api_base_url(),
                                &join_resp.snapshot.room_id,
                                &join_resp.assigned_user_name,
                                &CommandPayload::SetSimSpeed {
                                    speed: SimSpeed::Paused,
                                },
                            )
                            .await;
                            join_resp.snapshot.speed = SimSpeed::Paused;

                            let snap = join_resp.snapshot;
                            user.set((join_resp.assigned_user_name, user_role));
                            access_mode.set(join_resp.assigned_access);
                            speed.set(snap.speed);
                            room_id_state.set(snap.room_id.clone());
                            selected_reactor.set(snap.reactor_type);
                            pid_auto.set(snap.pid_auto);
                            pid_sp.set(snap.pid_sp_k);
                            pid_params.set((snap.kp, snap.ti, snap.td));
                            manual_valve.set(snap.latest_sample.valve_cmd_pct);
                            feed_flows.set(flows_from_feed(snap.f, snap.ca0, snap.cb0));
                            active_users.set(snap.active_users.clone());
                            recent_events.set(snap.recent_events.clone());
                            sim_time.set(snap.sim_time_s);
                            let sample = snap.latest_sample.clone();
                            {
                                let mut client = client_state_ref.borrow_mut();
                                client.room_id = snap.room_id.clone();
                                client.reactor = snap.reactor_type;
                                client.latest_seq_id = snap.latest_seq_id;
                                client.epoch = snap.epoch;
                                client.history.clear();
                                client.history.push(sample.clone());
                                client.snapshot = Some(snap.clone());
                            }
                            history_state.set(vec![sample.clone()]);
                            latest_sample.set(Some(sample));
                            latest_snapshot.set(Some(snap));
                            is_online.set(true);
                            zoom_state.set(1.0);
                            cutaway_state.set(false);
                            mode.set(ModoVista::Operando);
                            return;
                        }

                        access_mode.set(AccessMode::Editor);
                        is_online.set(false);
                        speed.set(SimSpeed::Paused);
                        let mut s = sala.borrow_mut();
                        s.speed = SimSpeed::Paused;
                        let join_resp = s.join(JoinRoomRequest {
                            user_name,
                            role: user_role,
                            access_mode: AccessMode::Editor,
                            creator_token: None,
                        });
                        user.set((join_resp.assigned_user_name, user_role));
                        let snap = join_resp.snapshot;
                        active_users.set(snap.active_users.clone());
                        recent_events.set(snap.recent_events.clone());
                        latest_snapshot.set(Some(snap));
                        zoom_state.set(1.0);
                        cutaway_state.set(false);
                        mode.set(ModoVista::Operando);
                    });
                }
                LobbyEntryMode::JoinOnline(code) => {
                    let user = user.clone();
                    let access_mode = access_mode.clone();
                    let is_online = is_online.clone();
                    let speed = speed.clone();
                    let zoom_state = zoom_state.clone();
                    let cutaway_state = cutaway_state.clone();
                    let room_id_state = room_id_state.clone();
                    let selected_reactor = selected_reactor.clone();
                    let mode = mode.clone();
                    let sala = sala.clone();
                    let pid_auto = pid_auto.clone();
                    let pid_sp = pid_sp.clone();
                    let manual_valve = manual_valve.clone();
                    let pid_params = pid_params.clone();
                    let feed_flows = feed_flows.clone();
                    let active_users = active_users.clone();
                    let recent_events = recent_events.clone();
                    let latest_sample = latest_sample.clone();
                    let latest_snapshot = latest_snapshot.clone();
                    let client_state_ref = client_state_ref.clone();
                    let history_state = history_state.clone();
                    let sim_time = sim_time.clone();

                    spawn_local(async move {
                        if let Ok(join_resp) = join_room_on_server(
                            api_base_url(),
                            &code,
                            &user_name,
                            user_role,
                            requested_access,
                            None,
                        )
                        .await
                        {
                            let snap = join_resp.snapshot;
                            user.set((join_resp.assigned_user_name, user_role));
                            access_mode.set(join_resp.assigned_access);
                            speed.set(snap.speed);
                            room_id_state.set(snap.room_id.clone());
                            selected_reactor.set(snap.reactor_type);
                            pid_auto.set(snap.pid_auto);
                            pid_sp.set(snap.pid_sp_k);
                            pid_params.set((snap.kp, snap.ti, snap.td));
                            manual_valve.set(snap.latest_sample.valve_cmd_pct);
                            let f_half = (snap.f * 0.5).max(0.0);
                            feed_flows.set((f_half, f_half));
                            active_users.set(snap.active_users.clone());
                            recent_events.set(snap.recent_events.clone());
                            sim_time.set(snap.sim_time_s);
                            let sample = snap.latest_sample.clone();
                            {
                                let mut client = client_state_ref.borrow_mut();
                                client.room_id = snap.room_id.clone();
                                client.reactor = snap.reactor_type;
                                client.latest_seq_id = snap.latest_seq_id;
                                client.epoch = snap.epoch;
                                client.history.clear();
                                client.history.push(sample.clone());
                                client.snapshot = Some(snap.clone());
                            }
                            history_state.set(vec![sample.clone()]);
                            latest_sample.set(Some(sample));
                            latest_snapshot.set(Some(snap));
                            is_online.set(true);
                            zoom_state.set(1.0);
                            cutaway_state.set(false);
                            mode.set(ModoVista::Operando);
                            return;
                        }

                        access_mode.set(requested_access);
                        is_online.set(false);
                        let fallback_speed = if requested_access == AccessMode::Viewer {
                            SimSpeed::X1
                        } else {
                            SimSpeed::Paused
                        };
                        speed.set(fallback_speed);
                        let mut s = sala.borrow_mut();
                        s.speed = fallback_speed;
                        let join_resp = s.join(JoinRoomRequest {
                            user_name,
                            role: user_role,
                            access_mode: requested_access,
                            creator_token: None,
                        });
                        user.set((join_resp.assigned_user_name, user_role));
                        let snap = join_resp.snapshot;
                        active_users.set(snap.active_users.clone());
                        recent_events.set(snap.recent_events.clone());
                        latest_snapshot.set(Some(snap));
                        zoom_state.set(1.0);
                        cutaway_state.set(false);
                        mode.set(ModoVista::Operando);
                    });
                }
            }
        })
    };

    let on_go_to_lobby = {
        let mode = mode.clone();
        let zoom_state = zoom_state.clone();
        let cutaway_state = cutaway_state.clone();
        let show_leave_online_confirm = show_leave_online_confirm.clone();
        let online = *is_online;
        Callback::from(move |()| {
            if online {
                show_leave_online_confirm.set(true);
            } else {
                zoom_state.set(1.0);
                cutaway_state.set(false);
                mode.set(ModoVista::Galeria);
            }
        })
    };

    let on_cancel_leave_online = {
        let show_leave_online_confirm = show_leave_online_confirm.clone();
        Callback::from(move |_| {
            show_leave_online_confirm.set(false);
        })
    };

    let on_confirm_leave_online = {
        let mode = mode.clone();
        let is_online = is_online.clone();
        let room_id_state = room_id_state.clone();
        let show_leave_online_confirm = show_leave_online_confirm.clone();
        let show_activity_panel = show_activity_panel.clone();
        let zoom_state = zoom_state.clone();
        let cutaway_state = cutaway_state.clone();
        let current_room_id = (*room_id_state).clone();
        let current_user_name = user.0.clone();
        Callback::from(move |_| {
            show_leave_online_confirm.set(false);
            show_activity_panel.set(false);
            is_online.set(false);
            room_id_state.set("LOCAL".to_string());
            zoom_state.set(1.0);
            cutaway_state.set(false);
            mode.set(ModoVista::Galeria);

            let r_id = current_room_id.clone();
            let u_name = current_user_name.clone();
            spawn_local(async move {
                let _ = Transport::leave_room_http(api_base_url(), &r_id, &u_name).await;
            });
        })
    };

    let on_speed_change = {
        let speed = speed.clone();
        let sala = sala.clone();
        let recent_events = recent_events.clone();
        let pending_commands_ref = pending_commands_ref.clone();
        let local_edit_seq_ref = local_edit_seq_ref.clone();
        let is_online = *is_online;
        let room_id = (*room_id_state).clone();
        let user_name = user.0.clone();
        Callback::from(move |s: SimSpeed| {
            if is_read_only {
                return;
            }
            speed.set(s);
            let cmd = CommandPayload::SetSimSpeed { speed: s };
            if is_online {
                *local_edit_seq_ref.borrow_mut() += 1;
                *pending_commands_ref.borrow_mut() += 1;
                let pending_commands_ref = pending_commands_ref.clone();
                let r_id = room_id.clone();
                let u_name = user_name.clone();
                spawn_local(async move {
                    let _ = send_command_with_user(api_base_url(), &r_id, &u_name, &cmd).await;
                    let mut p = pending_commands_ref.borrow_mut();
                    *p = p.saturating_sub(1);
                });
            } else {
                let mut sala_guard = sala.borrow_mut();
                let _ = sala_guard.apply_command(Some(&user_name), cmd);
                recent_events.set(sala_guard.snapshot().recent_events);
            }
        })
    };

    let on_apply_scenario = {
        let sala = sala.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        let pid_auto = pid_auto.clone();
        let pid_sp = pid_sp.clone();
        let pid_params = pid_params.clone();
        let manual_valve = manual_valve.clone();
        let feed_flows = feed_flows.clone();
        let recent_events = recent_events.clone();
        let show_left_panel = show_left_panel.clone();
        let pending_commands_ref = pending_commands_ref.clone();
        let local_edit_seq_ref = local_edit_seq_ref.clone();
        let compact = *is_compact_viewport;
        let is_online = *is_online;
        let room_id = (*room_id_state).clone();
        let user_name = user.0.clone();
        Callback::from(move |scenario: ScenarioKind| {
            if is_read_only {
                return;
            }
            if compact {
                show_left_panel.set(false);
            }
            let cmd = CommandPayload::ApplyScenario {
                scenario,
                client_seq: 1,
            };
            if is_online {
                *local_edit_seq_ref.borrow_mut() += 1;
                *pending_commands_ref.borrow_mut() += 1;
                let pending_commands_ref = pending_commands_ref.clone();
                let r_id = room_id.clone();
                let u_name = user_name.clone();
                spawn_local(async move {
                    let _ = send_command_with_user(api_base_url(), &r_id, &u_name, &cmd).await;
                    let mut p = pending_commands_ref.borrow_mut();
                    *p = p.saturating_sub(1);
                });
            } else {
                let mut s = sala.borrow_mut();
                let _ = s.apply_command(Some(&user_name), cmd);
                let snap = s.snapshot();
                pid_auto.set(snap.pid_auto);
                pid_sp.set(snap.pid_sp_k);
                pid_params.set((snap.kp, snap.ti, snap.td));
                manual_valve.set(snap.latest_sample.valve_cmd_pct);
                feed_flows.set(s.feed_flows);
                recent_events.set(snap.recent_events.clone());
                latest_sample.set(Some(snap.latest_sample.clone()));
                latest_snapshot.set(Some(snap));
            }
        })
    };

    let on_apply_disturbance = {
        let sala = sala.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        let feed_flows = feed_flows.clone();
        let recent_events = recent_events.clone();
        let show_left_panel = show_left_panel.clone();
        let pending_commands_ref = pending_commands_ref.clone();
        let local_edit_seq_ref = local_edit_seq_ref.clone();
        let compact = *is_compact_viewport;
        let is_online = *is_online;
        let room_id = (*room_id_state).clone();
        let user_name = user.0.clone();
        Callback::from(move |perturbation: PerturbationKind| {
            if is_read_only {
                return;
            }
            if compact {
                show_left_panel.set(false);
            }
            let cmd = CommandPayload::InjectPerturbation {
                kind: perturbation,
                client_seq: 1,
            };
            if is_online {
                *local_edit_seq_ref.borrow_mut() += 1;
                *pending_commands_ref.borrow_mut() += 1;
                let pending_commands_ref = pending_commands_ref.clone();
                let r_id = room_id.clone();
                let u_name = user_name.clone();
                spawn_local(async move {
                    let _ = send_command_with_user(api_base_url(), &r_id, &u_name, &cmd).await;
                    let mut p = pending_commands_ref.borrow_mut();
                    *p = p.saturating_sub(1);
                });
            } else {
                let mut s = sala.borrow_mut();
                let _ = s.apply_command(Some(&user_name), cmd);
                let snap = s.snapshot();
                feed_flows.set(s.feed_flows);
                recent_events.set(snap.recent_events.clone());
                latest_sample.set(Some(snap.latest_sample.clone()));
                latest_snapshot.set(Some(snap));
            }
        })
    };

    let on_toggle_pid_mode = {
        let sala = sala.clone();
        let pid_auto = pid_auto.clone();
        let pid_sp = pid_sp.clone();
        let latest_snapshot = latest_snapshot.clone();
        let recent_events = recent_events.clone();
        let pending_commands_ref = pending_commands_ref.clone();
        let local_edit_seq_ref = local_edit_seq_ref.clone();
        let is_online = *is_online;
        let room_id = (*room_id_state).clone();
        let user_name = user.0.clone();
        Callback::from(move |auto: bool| {
            if is_read_only {
                return;
            }
            pid_auto.set(auto);
            let cmd = CommandPayload::SetPidMode {
                auto,
                setpoint_k: *pid_sp,
                client_seq: 1,
            };
            if is_online {
                if let Some(mut snap) = (*latest_snapshot).clone() {
                    snap.pid_auto = auto;
                    latest_snapshot.set(Some(snap));
                }
                *local_edit_seq_ref.borrow_mut() += 1;
                *pending_commands_ref.borrow_mut() += 1;
                let pending_commands_ref = pending_commands_ref.clone();
                let r_id = room_id.clone();
                let u_name = user_name.clone();
                spawn_local(async move {
                    let _ = send_command_with_user(api_base_url(), &r_id, &u_name, &cmd).await;
                    let mut p = pending_commands_ref.borrow_mut();
                    *p = p.saturating_sub(1);
                });
            } else {
                let mut s = sala.borrow_mut();
                let _ = s.apply_command(Some(&user_name), cmd);
                let snap = s.snapshot();
                recent_events.set(snap.recent_events.clone());
                latest_snapshot.set(Some(snap));
            }
        })
    };

    let on_setpoint_change = {
        let sala = sala.clone();
        let pid_auto = pid_auto.clone();
        let pid_sp = pid_sp.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        let recent_events = recent_events.clone();
        let pending_commands_ref = pending_commands_ref.clone();
        let local_edit_seq_ref = local_edit_seq_ref.clone();
        let is_online = *is_online;
        let room_id = (*room_id_state).clone();
        let user_name = user.0.clone();
        Callback::from(move |sp: f64| {
            if is_read_only {
                return;
            }
            pid_sp.set(sp);
            let cmd = CommandPayload::SetPidMode {
                auto: *pid_auto,
                setpoint_k: sp,
                client_seq: 1,
            };
            if is_online {
                if let Some(mut sample) = (*latest_sample).clone() {
                    sample.pid_sp = sp;
                    latest_sample.set(Some(sample));
                }
                if let Some(mut snap) = (*latest_snapshot).clone() {
                    snap.pid_sp_k = sp;
                    snap.latest_sample.pid_sp = sp;
                    latest_snapshot.set(Some(snap));
                }
                *local_edit_seq_ref.borrow_mut() += 1;
                *pending_commands_ref.borrow_mut() += 1;
                let pending_commands_ref = pending_commands_ref.clone();
                let r_id = room_id.clone();
                let u_name = user_name.clone();
                spawn_local(async move {
                    let _ = send_command_with_user(api_base_url(), &r_id, &u_name, &cmd).await;
                    let mut p = pending_commands_ref.borrow_mut();
                    *p = p.saturating_sub(1);
                });
            } else {
                let mut s = sala.borrow_mut();
                let _ = s.apply_command(Some(&user_name), cmd);
                let snap = s.snapshot();
                recent_events.set(snap.recent_events.clone());
                latest_sample.set(Some(snap.latest_sample.clone()));
                latest_snapshot.set(Some(snap));
            }
        })
    };

    let on_manual_valve_change = {
        let sala = sala.clone();
        let manual_valve = manual_valve.clone();
        let pid_auto = pid_auto.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        let recent_events = recent_events.clone();
        let pending_commands_ref = pending_commands_ref.clone();
        let local_edit_seq_ref = local_edit_seq_ref.clone();
        let is_online = *is_online;
        let room_id = (*room_id_state).clone();
        let user_name = user.0.clone();
        Callback::from(move |opening_pct: f64| {
            if is_read_only {
                return;
            }
            pid_auto.set(false);
            manual_valve.set(opening_pct);
            let cmd = CommandPayload::SetValveManual {
                opening_pct,
                client_seq: 1,
            };
            if is_online {
                if let Some(mut sample) = (*latest_sample).clone() {
                    sample.valve_cmd_pct = opening_pct;
                    latest_sample.set(Some(sample));
                }
                if let Some(mut snap) = (*latest_snapshot).clone() {
                    snap.pid_auto = false;
                    snap.latest_sample.valve_cmd_pct = opening_pct;
                    latest_snapshot.set(Some(snap));
                }
                *local_edit_seq_ref.borrow_mut() += 1;
                *pending_commands_ref.borrow_mut() += 1;
                let pending_commands_ref = pending_commands_ref.clone();
                let r_id = room_id.clone();
                let u_name = user_name.clone();
                spawn_local(async move {
                    let _ = send_command_with_user(api_base_url(), &r_id, &u_name, &cmd).await;
                    let mut p = pending_commands_ref.borrow_mut();
                    *p = p.saturating_sub(1);
                });
            } else {
                let mut s = sala.borrow_mut();
                let _ = s.apply_command(Some(&user_name), cmd);
                let snap = s.snapshot();
                recent_events.set(snap.recent_events.clone());
                latest_sample.set(Some(snap.latest_sample.clone()));
                latest_snapshot.set(Some(snap));
            }
        })
    };

    let on_params_change = {
        let sala = sala.clone();
        let pid_params = pid_params.clone();
        let latest_snapshot = latest_snapshot.clone();
        let recent_events = recent_events.clone();
        let pending_commands_ref = pending_commands_ref.clone();
        let local_edit_seq_ref = local_edit_seq_ref.clone();
        let is_online = *is_online;
        let room_id = (*room_id_state).clone();
        let user_name = user.0.clone();
        Callback::from(move |(kp, ti, td): (f64, f64, f64)| {
            if is_read_only {
                return;
            }
            pid_params.set((kp, ti, td));
            let cmd = CommandPayload::SetPidParams {
                kp,
                ti,
                td,
                client_seq: 1,
            };
            if is_online {
                if let Some(mut snap) = (*latest_snapshot).clone() {
                    snap.kp = kp;
                    snap.ti = ti;
                    snap.td = td;
                    latest_snapshot.set(Some(snap));
                }
                *local_edit_seq_ref.borrow_mut() += 1;
                *pending_commands_ref.borrow_mut() += 1;
                let pending_commands_ref = pending_commands_ref.clone();
                let r_id = room_id.clone();
                let u_name = user_name.clone();
                spawn_local(async move {
                    let _ = send_command_with_user(api_base_url(), &r_id, &u_name, &cmd).await;
                    let mut p = pending_commands_ref.borrow_mut();
                    *p = p.saturating_sub(1);
                });
            } else {
                let mut s = sala.borrow_mut();
                let _ = s.apply_command(Some(&user_name), cmd);
                let snap = s.snapshot();
                recent_events.set(snap.recent_events.clone());
                latest_snapshot.set(Some(snap));
            }
        })
    };

    let on_feed_change = {
        let sala = sala.clone();
        let feed_flows = feed_flows.clone();
        let latest_snapshot = latest_snapshot.clone();
        let recent_events = recent_events.clone();
        let pending_commands_ref = pending_commands_ref.clone();
        let local_edit_seq_ref = local_edit_seq_ref.clone();
        let is_online = *is_online;
        let room_id = (*room_id_state).clone();
        let user_name = user.0.clone();
        Callback::from(move |(fa, fb): (f64, f64)| {
            if is_read_only {
                return;
            }
            let fa_clamped = fa.max(0.0);
            let fb_clamped = fb.max(0.0);
            feed_flows.set((fa_clamped, fb_clamped));
            let f_total = fa_clamped + fb_clamped;
            let (ca0, cb0) = diluted_concentrations(fa_clamped, fb_clamped, 4000.0, 4000.0);
            let t0 = latest_snapshot.as_ref().map_or(300.0, |sn| sn.t0);
            let cmd = CommandPayload::SetFeed {
                f: f_total,
                ca0,
                cb0,
                t0,
                client_seq: 1,
            };
            if is_online {
                if let Some(mut snap) = (*latest_snapshot).clone() {
                    snap.f = f_total;
                    snap.ca0 = ca0;
                    snap.cb0 = cb0;
                    snap.t0 = t0;
                    latest_snapshot.set(Some(snap));
                }
                *local_edit_seq_ref.borrow_mut() += 1;
                *pending_commands_ref.borrow_mut() += 1;
                let pending_commands_ref = pending_commands_ref.clone();
                let r_id = room_id.clone();
                let u_name = user_name.clone();
                spawn_local(async move {
                    let _ = send_command_with_user(api_base_url(), &r_id, &u_name, &cmd).await;
                    let mut p = pending_commands_ref.borrow_mut();
                    *p = p.saturating_sub(1);
                });
            } else {
                let mut s = sala.borrow_mut();
                let _ = s.apply_command(Some(&user_name), cmd);
                let snap = s.snapshot();
                recent_events.set(snap.recent_events.clone());
                latest_snapshot.set(Some(snap));
            }
        })
    };

    let on_batch_op = {
        let sala = sala.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        let recent_events = recent_events.clone();
        let speed = speed.clone();
        let pending_commands_ref = pending_commands_ref.clone();
        let local_edit_seq_ref = local_edit_seq_ref.clone();
        let is_online = *is_online;
        let room_id = (*room_id_state).clone();
        let user_name = user.0.clone();
        Callback::from(move |op: BatchOpDto| {
            if is_read_only {
                return;
            }
            let should_auto_play = op == BatchOpDto::StartReaction && *speed == SimSpeed::Paused;
            if is_online {
                *local_edit_seq_ref.borrow_mut() += 1;
                *pending_commands_ref.borrow_mut() += 1;
                let pending_commands_ref = pending_commands_ref.clone();
                let r_id = room_id.clone();
                let u_name = user_name.clone();
                let speed_state = speed.clone();
                spawn_local(async move {
                    if send_batch_op_with_user(api_base_url(), &r_id, &u_name, op)
                        .await
                        .is_ok()
                        && should_auto_play
                    {
                        speed_state.set(SimSpeed::X1);
                        let _ = send_command_with_user(
                            api_base_url(),
                            &r_id,
                            &u_name,
                            &CommandPayload::SetSimSpeed {
                                speed: SimSpeed::X1,
                            },
                        )
                        .await;
                    }
                    let mut p = pending_commands_ref.borrow_mut();
                    *p = p.saturating_sub(1);
                });
            } else {
                let mut s = sala.borrow_mut();
                if s.apply_batch_op(Some(&user_name), BatchOpRequest { op, client_seq: 1 })
                    .is_ok()
                {
                    if should_auto_play {
                        speed.set(SimSpeed::X1);
                        let _ = s.apply_command(
                            Some(&user_name),
                            CommandPayload::SetSimSpeed {
                                speed: SimSpeed::X1,
                            },
                        );
                    }
                    let snap = s.snapshot();
                    recent_events.set(snap.recent_events.clone());
                    latest_sample.set(Some(snap.latest_sample.clone()));
                    latest_snapshot.set(Some(snap));
                }
            }
        })
    };

    let on_rewind = {
        let sala = sala.clone();
        let client_state_ref = client_state_ref.clone();
        let history_state = history_state.clone();
        let latest_sample = latest_sample.clone();
        let latest_snapshot = latest_snapshot.clone();
        let sim_time = sim_time.clone();
        let pid_auto = pid_auto.clone();
        let pid_sp = pid_sp.clone();
        let pid_params = pid_params.clone();
        let manual_valve = manual_valve.clone();
        let feed_flows = feed_flows.clone();
        let active_users = active_users.clone();
        let recent_events = recent_events.clone();
        let pending_commands_ref = pending_commands_ref.clone();
        let local_edit_seq_ref = local_edit_seq_ref.clone();
        let is_online = *is_online;
        let room_id = (*room_id_state).clone();
        let user_name = user.0.clone();

        Callback::from(move |target_s: f64| {
            if is_read_only {
                return;
            }
            if is_online {
                *local_edit_seq_ref.borrow_mut() += 1;
                *pending_commands_ref.borrow_mut() += 1;
                let pending_commands_ref = pending_commands_ref.clone();
                let r_id = room_id.clone();
                let u_name = user_name.clone();
                let cmd = CommandPayload::Rewind {
                    target_sim_time_s: target_s,
                };
                spawn_local(async move {
                    let _ = send_command_with_user(api_base_url(), &r_id, &u_name, &cmd).await;
                    let mut p = pending_commands_ref.borrow_mut();
                    *p = p.saturating_sub(1);
                });
            } else {
                let mut s = sala.borrow_mut();
                let _ = s.apply_command(
                    Some(&user_name),
                    CommandPayload::Rewind {
                        target_sim_time_s: target_s,
                    },
                );
                let snap = s.snapshot();
                let restored = snap.sim_time_s;
                sim_time.set(restored);

                let mut client = client_state_ref.borrow_mut();
                client.epoch = snap.epoch;
                client.latest_seq_id = client.latest_seq_id.max(snap.latest_seq_id);
                client
                    .history
                    .retain(|sample| sample.sim_time_s <= restored + 1e-9);
                if client.history.is_empty() {
                    client.history.push(snap.latest_sample.clone());
                }
                client.snapshot = Some(snap.clone());
                history_state.set(client.recent_history(CHART_HISTORY_WINDOW));

                pid_auto.set(snap.pid_auto);
                pid_sp.set(snap.pid_sp_k);
                pid_params.set((snap.kp, snap.ti, snap.td));
                manual_valve.set(snap.latest_sample.valve_cmd_pct);
                feed_flows.set(s.feed_flows);
                active_users.set(snap.active_users.clone());
                recent_events.set(snap.recent_events.clone());
                latest_sample.set(Some(snap.latest_sample.clone()));
                latest_snapshot.set(Some(snap));
            }
        })
    };

    let on_export_csv = {
        let client_state_ref = client_state_ref.clone();
        let selected_reactor = *selected_reactor;
        Callback::from(move |()| {
            let client = client_state_ref.borrow();
            if client.history.is_empty() {
                return;
            }
            let csv = common::csv::to_csv(&client.history);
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
        let show_right_panel = show_right_panel.clone();
        let compact = *is_compact_viewport;
        Callback::from(move |()| {
            let next = !*show_left_panel;
            show_left_panel.set(next);
            if compact && next {
                show_right_panel.set(false);
            }
        })
    };

    let on_toggle_right_panel = {
        let show_right_panel = show_right_panel.clone();
        let show_left_panel = show_left_panel.clone();
        let compact = *is_compact_viewport;
        Callback::from(move |()| {
            let next = !*show_right_panel;
            show_right_panel.set(next);
            if compact && next {
                show_left_panel.set(false);
            }
        })
    };

    let on_toggle_closeup = {
        let zoom_state = zoom_state.clone();
        Callback::from(move |()| {
            let next = if *zoom_state > 2.0 { 1.0 } else { 2.6 };
            zoom_state.set(next);
        })
    };

    let on_toggle_cutaway = {
        let cutaway_state = cutaway_state.clone();
        Callback::from(move |()| {
            cutaway_state.set(!*cutaway_state);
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
        let show_left_panel = show_left_panel.clone();
        let compact = *is_compact_viewport;
        Callback::from(move |()| {
            if compact {
                show_left_panel.set(false);
            }
            show_van_heerden.set(true);
        })
    };

    let on_close_van_heerden = {
        let show_van_heerden = show_van_heerden.clone();
        Callback::from(move |()| {
            show_van_heerden.set(false);
        })
    };

    let on_open_pfr_axial = {
        let show_pfr_axial = show_pfr_axial.clone();
        let show_left_panel = show_left_panel.clone();
        let compact = *is_compact_viewport;
        Callback::from(move |()| {
            if compact {
                show_left_panel.set(false);
            }
            show_pfr_axial.set(true);
        })
    };

    let on_close_pfr_axial = {
        let show_pfr_axial = show_pfr_axial.clone();
        Callback::from(move |()| {
            show_pfr_axial.set(false);
        })
    };

    let on_toggle_activity = {
        let show_activity_panel = show_activity_panel.clone();
        Callback::from(move |_| {
            show_activity_panel.set(!*show_activity_panel);
        })
    };

    let on_toggle_activity_bar = {
        let show_activity_panel = show_activity_panel.clone();
        Callback::from(move |()| {
            show_activity_panel.set(!*show_activity_panel);
        })
    };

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
        .map_or(2000.0, |sn| if sn.ca0 > 1e-6 { sn.ca0 } else { 2000.0 });

    html! {
        <div class="relative app-viewport overflow-hidden jf-page text-[var(--ink)] flex flex-col select-none">
            {
                match *mode {
                    ModoVista::Galeria => html! {
                        <div class="relative w-full h-full jf-page">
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
                                on_enter_with_mode={Some(on_enter_with_mode)}
                                initial_room_code={(*url_room).clone()}
                            />
                            <GithubTeamModal />
                        </div>
                    },
                    ModoVista::Operando => {
                        let has_alarm = latest_sample.as_ref().is_some_and(|s| {
                            s.stiffness_warning || s.axial_t.as_ref().is_some_and(|arr| arr.iter().any(|&t| t > 355.0))
                        });

                        html! {
                            <div class="relative w-full h-full flex flex-col opsmaster-grid-bg overflow-hidden">
                                <TimeBar
                                    selected_reactor={*selected_reactor}
                                    room_id={(*room_id_state).clone()}
                                    on_go_to_lobby={on_go_to_lobby.clone()}
                                    speed={*speed}
                                    on_speed_change={on_speed_change}
                                    sim_time={*sim_time}
                                    on_rewind={on_rewind}
                                    on_export_csv={on_export_csv.clone()}
                                    focus_mode={*focus_mode}
                                    on_toggle_focus={on_toggle_focus}
                                    show_left_panel={*show_left_panel}
                                    on_toggle_left_panel={on_toggle_left_panel}
                                    show_right_panel={*show_right_panel}
                                    on_toggle_right_panel={on_toggle_right_panel}
                                    is_online={*is_online}
                                    activity_open={*show_activity_panel}
                                    on_toggle_activity={on_toggle_activity_bar}
                                    has_alarm={has_alarm}
                                    read_only={is_read_only}
                                >
                                    <crate::components::export_btn::ExportBtn
                                        has_data={!history_state.is_empty()}
                                        reactor_name={Some(format!("{:?}", *selected_reactor).to_lowercase())}
                                        on_custom_export={Some(on_export_csv)}
                                    />
                                </TimeBar>
                                <div class="flex-1 flex overflow-hidden p-1.5 sm:p-2.5 lg:p-3 gap-2 lg:gap-2.5 relative min-h-0">
                                    {
                                        if !*focus_mode && (*show_left_panel || *show_right_panel) {
                                            let show_left_bg = show_left_panel.clone();
                                            let show_right_bg = show_right_panel.clone();
                                            html! {
                                                <div
                                                    onclick={Callback::from(move |_| {
                                                        show_left_bg.set(false);
                                                        show_right_bg.set(false);
                                                    })}
                                                    class="lg:hidden absolute inset-0 bg-black/65 backdrop-blur-[2px] z-30"
                                                />
                                            }
                                        } else {
                                            html! {}
                                        }
                                    }
                                    {
                                        if !*focus_mode && *show_left_panel {
                                            let show_left_close = show_left_panel.clone();
                                            html! {
                                                <div class="absolute top-1.5 bottom-1.5 left-1.5 w-[268px] max-w-[85vw] lg:static lg:w-[245px] xl:w-[270px] lg:max-w-none h-[calc(100%-0.75rem)] lg:h-full flex-shrink-0 z-40 lg:z-20 jf-card overflow-hidden">
                                                    <ScenariosPanel
                                                        current_reactor={*selected_reactor}
                                                        on_select_reactor={on_select_reactor.clone()}
                                                        on_apply_scenario={on_apply_scenario}
                                                        on_apply_disturbance={on_apply_disturbance}
                                                        on_open_van_heerden={on_open_van_heerden.clone()}
                                                        on_open_pfr_axial={on_open_pfr_axial.clone()}
                                                        on_go_to_lobby={on_go_to_lobby.clone()}
                                                        batch_phase={latest_sample.as_ref().and_then(|s| s.batch_phase)}
                                                        on_batch_op={on_batch_op}
                                                        is_lobby={false}
                                                        read_only={is_read_only}
                                                        on_close_drawer={Some(Callback::from(move |()| show_left_close.set(false)))}
                                                    />
                                                </div>
                                            }
                                        } else {
                                            html! {}
                                        }
                                    }
                                    <div class="flex-1 min-w-0 flex flex-col overflow-hidden relative jf-card !bg-[#070c12]/55">
                                        <div class="flex-1 relative min-h-0 bg-transparent">
                                            <ReactorStage3D
                                                mode="operating"
                                                selected_reactor={*selected_reactor}
                                                carousel_braked={*carousel_braked}
                                                focus_mode={*focus_mode}
                                                zoom_state={*zoom_state}
                                                cutaway_active={*cutaway_state}
                                                on_zoom_change={on_zoom_change}
                                                light_mode={theme.as_str()}
                                                telemetry={(*latest_sample).clone()}
                                                snapshot={(*latest_snapshot).clone()}
                                                speed={*speed}
                                                pid_auto={*pid_auto}
                                            />

                                            { render_room_activity_overlay(
                                                &room_id_state,
                                                *is_online,
                                                &active_users,
                                                &recent_events,
                                                *show_activity_panel,
                                                on_toggle_activity,
                                            ) }
                                        </div>
                                        {
                                            if !*focus_mode {
                                                let toggle_charts = {
                                                    let show_charts = show_charts.clone();
                                                    Callback::from(move |_| show_charts.set(!*show_charts))
                                                };
                                                let t_disp = latest_sample.as_ref().map_or(310.0, |s| s.t_real);
                                                let ca_disp = latest_sample.as_ref().map_or(1.0, |s| if s.ca > 10.0 { s.ca / 1000.0 } else { s.ca });
                                                let v_disp = latest_sample.as_ref().map_or(50.0, |s| s.valve_cmd_pct);
                                                html! {
                                                    <div class="flex-shrink-0 border-t border-[var(--line)] bg-[#080d14]/85 backdrop-blur-md flex flex-col overflow-hidden">
                                                        <div class="flex items-center justify-between px-2.5 py-1 border-b border-[var(--line)]/70 bg-[#091018]/90 text-[10px] font-mono">
                                                            <div class="flex items-center gap-2 min-w-0">
                                                                <span class="jf-tiny !text-[9.5px] font-semibold !text-[var(--ink)]">{ "TELEMETRÍA EN VIVO" }</span>
                                                                if !*show_charts {
                                                                    <span class="text-[var(--teal)] truncate tabular-nums">
                                                                        { format!("T: {:.1} K · CA: {:.2} M · V: {:.0}%", t_disp, ca_disp, v_disp) }
                                                                    </span>
                                                                }
                                                            </div>
                                                            <button
                                                                type="button"
                                                                onclick={toggle_charts}
                                                                class="jf-btn !px-2 !py-0.5 !text-[9.5px] flex items-center gap-1 flex-shrink-0"
                                                                title={if *show_charts { "Colapsar gráficos inferiores" } else { "Expandir gráficos inferiores" }}
                                                            >
                                                                <span>{ "Gráficos" }</span>
                                                                <span>{ if *show_charts { "▼" } else { "▲" } }</span>
                                                            </button>
                                                        </div>
                                                        if *show_charts {
                                                            <div class="max-h-[34dvh] sm:max-h-[38dvh] lg:max-h-[42dvh] overflow-y-auto">
                                                                <TelemetryCharts
                                                                    history={(*history_state).clone()}
                                                                    current={(*latest_sample).clone()}
                                                                />
                                                            </div>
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
                                            let show_right_close = show_right_panel.clone();
                                            html! {
                                                <div class="absolute top-1.5 bottom-1.5 right-1.5 w-[315px] max-w-[90vw] lg:static lg:w-[305px] xl:w-[340px] lg:max-w-none h-[calc(100%-0.75rem)] lg:h-full flex-shrink-0 z-40 lg:z-20 jf-card overflow-hidden">
                                                    <DetailCard
                                                        reactor_kind={*selected_reactor}
                                                        t_real={latest_sample.as_ref().map(|s| s.t_real)}
                                                        t_measured={latest_sample.as_ref().map(|s| s.t_measured)}
                                                        ca={latest_sample.as_ref().map(|s| s.ca / ca0_ref)}
                                                        tj={latest_sample.as_ref().map(|s| s.tj)}
                                                        pid_auto={*pid_auto}
                                                        pid_sp={*pid_sp}
                                                        manual_valve_pct={
                                                            if *pid_auto {
                                                                latest_sample.as_ref().map_or(*manual_valve, |s| s.valve_cmd_pct)
                                                            } else {
                                                                *manual_valve
                                                            }
                                                        }
                                                        kp={pid_params.0}
                                                        ti={pid_params.1}
                                                        td={pid_params.2}
                                                        flow_a={feed_flows.0}
                                                        flow_b={feed_flows.1}
                                                        stiffness_warning={latest_sample.as_ref().is_some_and(|s| s.stiffness_warning)}
                                                        zoom_state={*zoom_state}
                                                        cutaway_active={*cutaway_state}
                                                        read_only={is_read_only}
                                                        on_toggle_pid_mode={on_toggle_pid_mode}
                                                        on_setpoint_change={on_setpoint_change}
                                                        on_manual_valve_change={on_manual_valve_change}
                                                        on_params_change={on_params_change}
                                                        on_feed_change={on_feed_change}
                                                        on_toggle_closeup={on_toggle_closeup}
                                                        on_toggle_cutaway={on_toggle_cutaway}
                                                        on_close_drawer={Some(Callback::from(move |()| show_right_close.set(false)))}
                                                    />
                                                </div>
                                            }
                                        } else {
                                            html! {}
                                        }
                                    }
                                </div>
                            </div>
                        }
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

            {
                if *show_pfr_axial && *selected_reactor == ReactorType::Pfr {
                    html! {
                        <PfrAxialModal
                            on_close={on_close_pfr_axial}
                            axial_ca={pfr_axial_ca}
                            axial_t={pfr_axial_t}
                        />
                    }
                } else {
                    html! {}
                }
            }

            {
                if *show_leave_online_confirm && *is_online && *mode == ModoVista::Operando {
                    let stop_prop = Callback::from(|e: MouseEvent| e.stop_propagation());
                    html! {
                        <div
                            onclick={on_cancel_leave_online.clone()}
                            class="fixed inset-0 z-50 bg-black/70 backdrop-blur-[3px] flex items-center justify-center p-4"
                        >
                            <div
                                onclick={stop_prop}
                                class="jf-card !bg-[#0c141d]/95 border border-[var(--line)] w-full max-w-sm p-5 shadow-2xl flex flex-col gap-4 text-[var(--ink)]"
                            >
                                <div class="flex items-start gap-3">
                                    <span class="jf-dot !mr-0 mt-1.5 flex-shrink-0" />
                                    <div class="flex flex-col gap-1">
                                        <h2 class="text-sm sm:text-base font-bold text-[var(--ink)]">
                                            { "¿Querés salir de la sala online?" }
                                        </h2>
                                        <p class="text-xs text-[var(--mid)] leading-relaxed">
                                            { format!("Sala #{} · Si confirmás, te desconectarás al instante y volverás al lobby.", *room_id_state) }
                                        </p>
                                    </div>
                                </div>

                                <div class="flex items-center justify-end gap-2 pt-2 border-t border-[var(--line)]">
                                    <button
                                        type="button"
                                        onclick={on_cancel_leave_online}
                                        class="jf-btn !px-4 !py-1.5 !text-xs font-semibold"
                                    >
                                        { "No" }
                                    </button>
                                    <button
                                        type="button"
                                        onclick={on_confirm_leave_online}
                                        class="jf-btn on !px-4 !py-1.5 !text-xs font-semibold"
                                    >
                                        { "Sí" }
                                    </button>
                                </div>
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

fn render_room_activity_overlay(
    room_id: &str,
    is_online: bool,
    active_users: &[ActiveUserDto],
    recent_events: &[RoomEvent],
    is_expanded: bool,
    on_toggle: Callback<MouseEvent>,
) -> Html {
    let share_link = crate::components::time_bar::current_invite_link(room_id);

    html! {
        <div class="absolute bottom-2 right-2 sm:bottom-3.5 sm:right-3.5 z-20 flex flex-col items-end gap-1.5 text-xs max-w-[calc(100vw-1rem)]">
            {
                if is_expanded {
                    html! {
                        <RoomActivityStack
                            users={active_users.to_vec()}
                            events={recent_events.to_vec()}
                            is_collapsed={false}
                        />
                    }
                } else {
                    html! {}
                }
            }

            <div class="jf-card flex items-center gap-1.5 sm:gap-2 px-2 sm:px-2.5 py-1">
                <span class={if is_online {
                    "jf-dot !mr-0 flex-shrink-0"
                } else {
                    "jf-dot idle !mr-0 flex-shrink-0"
                }} />
                <span class="font-semibold text-[10px] sm:text-[10.5px] tracking-wider uppercase text-[var(--ink)] tabular-nums truncate max-w-[85px] sm:max-w-none" title={share_link}>
                    <span class="sm:hidden">{ format!("#{room_id}") }</span>
                    <span class="hidden sm:inline">{ if is_online { format!("EN LÍNEA · #{room_id}") } else { format!("LOCAL · #{room_id}") } }</span>
                </span>
                <button
                    type="button"
                    onclick={on_toggle}
                    class="jf-btn !py-0.5 !px-2 !text-[10px] tabular-nums whitespace-nowrap"
                >
                    <span class="sm:hidden">{ format!("Op: {} · Ev: {}", active_users.len(), recent_events.len()) }</span>
                    <span class="hidden sm:inline">{ format!("Operadores: {} · Eventos: {}", active_users.len(), recent_events.len()) }</span>
                </button>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_api_base_url_variants() {
        assert_eq!(resolve_api_base_url(None), FALLBACK_SERVER_URL);
        assert_eq!(
            resolve_api_base_url(Some("https://api.midominio.com")),
            "https://api.midominio.com"
        );
        assert_eq!(
            resolve_api_base_url(Some("https://api.midominio.com/")),
            "https://api.midominio.com"
        );
        assert_eq!(resolve_api_base_url(Some("")), "");
    }
}
