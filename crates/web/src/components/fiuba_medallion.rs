//! Medallón metálico 3D de FIUBA.
//! Dueño: D (P0)

use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct FiubaMedallionProps {
    #[prop_or(56)]
    pub size: u32,
    #[prop_or_default]
    pub class_name: Classes,
}

#[function_component(FiubaMedallion)]
pub fn fiuba_medallion(props: &FiubaMedallionProps) -> Html {
    let size = props.size;
    let style = format!(
        "width: {size}px; height: {size}px; filter: drop-shadow(0 4px 12px rgba(0, 0, 0, 0.6)) drop-shadow(0 0 10px rgba(56, 189, 248, 0.25));"
    );

    html! {
        <div
            class={classes!(
                "relative",
                "inline-flex",
                "items-center",
                "justify-center",
                "rounded-full",
                "p-[2px]",
                "bg-gradient-to-br",
                "from-slate-200",
                "via-slate-400",
                "to-slate-600",
                "cursor-pointer",
                "select-none",
                "transition-transform",
                "duration-300",
                "hover:scale-105",
                "active:scale-95",
                props.class_name.clone()
            )}
            style={style}
            title="Facultad de Ingeniería · Universidad de Buenos Aires"
        >
            <div class="w-full h-full rounded-full bg-[#12161e] flex items-center justify-center overflow-hidden p-1.5 shadow-inner">
                <img
                    src="/assets/aistudio/fiuba_facultad_ingenieria.svg"
                    alt="FIUBA"
                    class="w-full h-full object-contain filter drop-shadow-[0_1px_2px_rgba(255,255,255,0.3)]"
                />
            </div>
        </div>
    }
}
