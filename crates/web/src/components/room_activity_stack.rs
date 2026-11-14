//! Panel de integrantes online y pila de actividad en tiempo real.

use common::protocol::dto::{ActiveUserDto, Role, RoomEvent};
use yew::prelude::*;

/// Propiedades del componente [`RoomActivityStack`].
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
        Role::Teacher => (
            "Docente",
            "bg-indigo-500/20 text-indigo-300 border-indigo-500/30",
        ),
        Role::Student => ("Operador", "bg-sky-500/20 text-sky-300 border-sky-500/30"),
    }
}

fn render_role_badge(role: Role) -> Html {
    let (label, color_classes) = role_badge_info(role);
    html! {
        <span class={classes!("px-1.5", "py-0.5", "text-[10px]", "font-semibold", "rounded", "border", color_classes)}>
            { label }
        </span>
    }
}

/// Panel con integrantes activos y pila de eventos.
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
        <aside class="flex flex-col bg-[var(--panel)] border border-[var(--line)] rounded-xl shadow-lg overflow-hidden text-xs text-[var(--ink)] w-72 max-w-[calc(100vw-2rem)] select-none">
            <div
                onclick={on_toggle}
                class="flex items-center justify-between px-3 py-2 bg-[var(--chip)] cursor-pointer hover:bg-[var(--line)] transition-colors border-b border-[var(--line)]"
            >
                <div class="flex items-center gap-2">
                    <span class="w-2 h-2 rounded-full bg-emerald-400 animate-pulse"></span>
                    <span class="font-semibold text-[var(--ink)] tracking-wide">
                        { "Sala Colaborativa" }
                    </span>
                    <span class="px-1.5 py-0.5 text-[10px] bg-emerald-500/20 text-emerald-300 font-bold rounded-full">
                        { props.users.len() }
                    </span>
                </div>
                <button
                    type="button"
                    aria-label="Alternar panel de actividad"
                    class="text-[var(--muted)] hover:text-[var(--ink)] transition-colors focus:outline-none"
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
                    // 1. Integrantes Online
                    <div>
                        <div class="text-[10px] uppercase font-bold tracking-wider text-[var(--muted)] mb-1.5 flex items-center justify-between">
                            <span>{ "Integrantes Online" }</span>
                            <span>{ format!("{} activos", props.users.len()) }</span>
                        </div>
                        if props.users.is_empty() {
                            <div class="text-[11px] text-[var(--muted)] italic py-1 px-2 bg-[var(--bg)] rounded border border-[var(--line)]/50">
                                { "No hay otros usuarios en la sala" }
                            </div>
                        } else {
                            <div class="flex flex-col gap-1.5">
                                { for props.users.iter().map(|user| {
                                    html! {
                                        <div class="flex items-center justify-between p-1.5 rounded bg-[var(--bg)] border border-[var(--line)]/60">
                                            <div class="flex items-center gap-1.5 min-w-0">
                                                <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 flex-shrink-0"></span>
                                                <span class="font-medium truncate max-w-[110px]" title={user.user_name.clone()}>
                                                    { &user.user_name }
                                                </span>
                                            </div>
                                            <div class="flex items-center gap-1.5">
                                                if let Some(ctrl) = &user.last_control {
                                                    <span class="text-[9px] text-[var(--muted)] truncate max-w-[70px]" title={ctrl.clone()}>
                                                        { ctrl }
                                                    </span>
                                                }
                                                { render_role_badge(user.role) }
                                            </div>
                                        </div>
                                    }
                                }) }
                            </div>
                        }
                    </div>
                    <div>
                        <div class="text-[10px] uppercase font-bold tracking-wider text-[var(--muted)] mb-1.5 flex items-center justify-between">
                            <span>{ "Eventos" }</span>
                            <span class="text-[9px] text-[var(--sage)] font-mono">{ format!("{} evts", props.events.len()) }</span>
                        </div>
                        if props.events.is_empty() {
                            <div class="text-[11px] text-[var(--muted)] italic py-2 px-2 text-center bg-[var(--bg)] rounded border border-[var(--line)]/50">
                                { "Esperando actividad en la sala..." }
                            </div>
                        } else {
                            <div class="flex flex-col gap-1.5 max-h-[180px] overflow-y-auto pr-0.5">
                                // `Sala` ya entrega `recent_events` en orden LIFO (push_front), por lo que iteramos directo sin `.rev()`.
                                { for props.events.iter().map(|evt| {
                                    html! {
                                        <div class="flex flex-col gap-0.5 p-1.5 rounded bg-[var(--bg)] border border-[var(--line)]/60 text-[11px]">
                                            <div class="flex items-center justify-between text-[10px] text-[var(--muted)]">
                                                <span class="font-mono text-[var(--sage)]">
                                                    { format!("[t = {:.1}s]", evt.sim_time_s) }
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
