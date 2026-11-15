//! Medallón técnico de FIUBA adaptado a estética Medusa JF-4.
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
        "width: {size}px; height: {size}px; box-shadow: 0 4px 14px rgba(14, 58, 61, 0.14);"
    );

    html! {
        <div
            class={classes!(
                "relative",
                "inline-flex",
                "items-center",
                "justify-center",
                "rounded-xl",
                "p-[2px]",
                "bg-[#0c141d]/90",
                "border",
                "border-[var(--line)]",
                "cursor-pointer",
                "select-none",
                "transition-transform",
                "duration-200",
                "hover:scale-105",
                "active:scale-95",
                props.class_name.clone()
            )}
            style={style}
            title="Facultad de Ingeniería · Universidad de Buenos Aires"
        >
            <div class="w-full h-full rounded-[10px] bg-[#080d14] flex items-center justify-center overflow-hidden p-1.5">
                <img
                    src="/assets/logo.png"
                    alt="FIUBA"
                    class="w-full h-full object-contain"
                />
            </div>
        </div>
    }
}
