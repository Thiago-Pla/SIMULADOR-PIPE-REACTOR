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
    html! {
        <div class={classes!("inline-block", props.class_name.clone())}>
            <img
                src="/assets/aistudio/fiuba_facultad_ingenieria.svg"
                alt="FIUBA"
                width={props.size.to_string()}
                height={props.size.to_string()}
            />
        </div>
    }
}

