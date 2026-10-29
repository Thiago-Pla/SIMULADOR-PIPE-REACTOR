//! Layout maestro y enrutamiento entre Galería y Operando.
//! Dueño: D (P0)

use yew::prelude::*;

#[function_component(App)]
pub fn app() -> Html {
    html! {
        <div class="relative w-screen h-screen overflow-hidden bg-[var(--bg)] text-[var(--ink)] flex flex-col font-sans-custom select-none">
            <header class="p-4 border-b border-[var(--line)] bg-[var(--panel)]">
                <h1 class="text-xl font-bold">{ "PipeSplash · Simulador de Reactores Químicos FIUBA" }</h1>
            </header>
            <main class="flex-1 flex items-center justify-center">
                <p class="text-[var(--muted)]">{ "Entorno de desarrollo WASM inicializado." }</p>
            </main>
        </div>
    }
}

