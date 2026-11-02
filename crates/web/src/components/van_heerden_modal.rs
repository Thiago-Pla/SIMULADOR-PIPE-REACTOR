//! Modal SVG interactivo de curvas de van Heerden (Qg vs Qr).
//! Dueño: A (P2)

use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct VanHeerdenModalProps {
    pub on_close: Callback<()>,
}

#[function_component(VanHeerdenModal)]
pub fn van_heerden_modal(props: &VanHeerdenModalProps) -> Html {
    let on_close = props.on_close.clone();
    html! {
        <div class="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4">
            <div class="bg-[var(--panel)] border border-[var(--line)] rounded-xl p-6 max-w-xl w-full shadow-2xl">
                <div class="flex items-center justify-between mb-4">
                    <h3 class="text-lg font-bold text-white">{ "Diagrama de van Heerden (Qg vs Qr)" }</h3>
                    <button
                        onclick={Callback::from(move |_| on_close.emit(()))}
                        class="text-[var(--muted)] hover:text-white text-lg font-bold cursor-pointer"
                    >
                        { "✕" }
                    </button>
                </div>
                <p class="text-xs text-[var(--muted)] leading-relaxed">
                    { "Evaluación de multiplicidad de estados estacionarios y sensibilidad térmica en CSTR." }
                </p>
            </div>
        </div>
    }
}
