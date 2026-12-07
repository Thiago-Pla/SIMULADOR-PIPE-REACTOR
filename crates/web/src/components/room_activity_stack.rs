use common::protocol::dto::{AccessMode, ActiveUserDto, Role, RoomEvent};
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct RoomActivityStackProps {
    pub users: Vec<ActiveUserDto>,
    pub events: Vec<RoomEvent>,
    #[prop_or_default]
    pub is_collapsed: bool,
    #[prop_or_default]
    pub on_toggle_collapse: Option<Callback<()>>,
}

const fn role_badge_info(role: Role) -> (&'static str, &'static str) {
    match role {
        Role::Teacher => ("Docente", "jf-tag hot"),
        Role::Student => ("Operador", "jf-tag"),
    }
}

fn render_role_badge(role: Role) -> Html {
    let (label, color_classes) = role_badge_info(role);
    html! {
        <span class={color_classes}>
            { label }
        </span>
    }
}

const fn access_badge_info(mode: AccessMode) -> (&'static str, &'static str) {
    match mode {
        AccessMode::Editor => ("Editor", "jf-tag"),
        AccessMode::Viewer => ("Visor", "jf-tag idle"),
    }
}

fn render_access_badge(mode: AccessMode) -> Html {
    let (label, color_classes) = access_badge_info(mode);
    html! {
        <span class={color_classes}>
            { label }
        </span>
    }
}

#[function_component(RoomActivityStack)]
pub fn room_activity_stack(props: &RoomActivityStackProps) -> Html {
    let collapsed_state = use_state(|| props.is_collapsed);
    let is_collapsed = *collapsed_state;

    {
        let collapsed_state = collapsed_state.clone();
        use_effect_with(props.is_collapsed, move |&prop_val| {
            collapsed_state.set(prop_val);
            || ()
        });
    }

    let on_toggle = {
        let collapsed_state = collapsed_state.clone();
        let external_cb = props.on_toggle_collapse.clone();
        Callback::from(move |e: MouseEvent| {
            e.stop_propagation();
            let new_val = !*collapsed_state;
            collapsed_state.set(new_val);
            if let Some(cb) = &external_cb {
                cb.emit(());
            }
        })
    };

    html! {
        <aside class="jf-card !bg-[#0c141d]/95 flex flex-col overflow-hidden text-xs text-[var(--ink)] w-72 max-w-[calc(100vw-2rem)] select-none">
            <div
                onclick={on_toggle}
                class="flex items-center justify-between px-3 py-2 bg-[#091018]/90 cursor-pointer hover:bg-[#12202f] transition-colors border-b border-[var(--line)]"
            >
                <div class="flex items-center gap-2 min-w-0">
                    <span class="jf-dot !mr-0 flex-shrink-0"></span>
                    <div class="jf-ct gap-2">
                        <span>{ "SALA COLABORATIVA" }</span>
                        <small>{ format!("{} EN LÍNEA", props.users.len()) }</small>
                    </div>
                </div>
                <button
                    type="button"
                    aria-label="Alternar panel de actividad"
                    class="text-[var(--mid)] hover:text-[var(--coral)] transition-colors focus:outline-none text-[10px] font-bold"
                >
                    if is_collapsed {
                        { "▲" }
                    } else {
                        { "▼" }
                    }
                </button>
            </div>

            if !is_collapsed {
                <div class="flex flex-col p-2.5 gap-3 max-h-[360px] overflow-y-auto">
                    <div>
                        <div class="jf-tiny mb-1.5 flex items-center justify-between">
                            <span>{ "INTEGRANTES EN LÍNEA" }</span>
                            <span>{ format!("{} ACTIVOS", props.users.len()) }</span>
                        </div>
                        if props.users.is_empty() {
                            <div class="text-[11px] text-[var(--mid)] italic py-1.5 px-2 rounded-lg bg-[#091018]/80 border border-[var(--line)]">
                                { "No hay otros usuarios en la sala" }
                            </div>
                        } else {
                            <div class="flex flex-col gap-1.5">
                                { for props.users.iter().map(|user| {
                                    html! {
                                        <div class="flex items-center justify-between p-1.5 rounded-lg bg-[#091018]/80 border border-[var(--line)]">
                                            <div class="flex items-center gap-1.5 min-w-0">
                                                <span class="jf-dot !mr-0 !w-1.5 !h-1.5 flex-shrink-0"></span>
                                                <span class="font-semibold text-[var(--ink)] truncate max-w-[110px]" title={user.user_name.clone()}>
                                                    { &user.user_name }
                                                </span>
                                            </div>
                                            <div class="flex items-center gap-1.5">
                                                if let Some(ctrl) = &user.last_control {
                                                    <span class="text-[9px] text-[var(--mid)] truncate max-w-[70px]" title={ctrl.clone()}>
                                                        { ctrl }
                                                    </span>
                                                }
                                                { render_role_badge(user.role) }
                                                { render_access_badge(user.access_mode) }
                                            </div>
                                        </div>
                                    }
                                }) }
                            </div>
                        }
                    </div>
                    <div>
                        <div class="jf-tiny mb-1.5 flex items-center justify-between">
                            <span>{ "REGISTRO DE OPERACIONES" }</span>
                            <span class="text-[9px] text-[var(--teal)] font-semibold">{ format!("{} EVENTOS", props.events.len()) }</span>
                        </div>
                        if props.events.is_empty() {
                            <div class="text-[11px] text-[var(--mid)] italic py-2 px-2 rounded-lg text-center bg-[#091018]/80 border border-[var(--line)]">
                                { "Esperando actividad en la sala..." }
                            </div>
                        } else {
                            <div class="flex flex-col gap-1.5 max-h-[180px] overflow-y-auto pr-0.5">
                                { for props.events.iter().map(|evt| {
                                    html! {
                                        <div class="flex flex-col gap-0.5 p-1.5 rounded-lg bg-[#091018]/80 border border-[var(--line)] text-[10.5px]">
                                            <div class="flex items-center justify-between text-[9.5px] text-[var(--mid)]">
                                                <span class="font-semibold text-[var(--coral)]">
                                                    { format!("[T={:.1}S]", evt.sim_time_s) }
                                                </span>
                                                <div class="flex items-center gap-1">
                                                    <span class="font-semibold text-[var(--ink)] truncate max-w-[80px]">
                                                        { &evt.user_name }
                                                    </span>
                                                    { render_role_badge(evt.role) }
                                                </div>
                                            </div>
                                            <div class="text-[var(--ink)] font-normal break-words mt-0.5">
                                                { format!("→ {}", evt.description) }
                                            </div>
                                        </div>
                                    }
                                }) }
                            </div>
                        }
                    </div>
                </div>
            }
        </aside>
    }
}
