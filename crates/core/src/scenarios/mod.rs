//! Definición de escenarios de simulación (arranque, servo, regulatorio)
use crate::types::{Inputs, State};
use serde::{Deserialize, Serialize};

/// Tipo de escenario
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoEscenario {
    Arranque,
    Servo,
    Regulatorio,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Escenario {
    pub tipo: TipoEscenario,
    pub descripcion: String,
    pub estado_inicial: State,
    pub entradas_base: Inputs,
    pub consigna_inicial: f64,
    pub modo_automatico_inicial: bool,
    pub kp: f64,
    pub ti: f64,
    pub td: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Perturbacion {
    // perturbarciones posible del sistema
    TemperaturaAlimentacion { delta_k: f64 },
    CaudalAlimentacion { factor: f64 },
    ConcentracionAlimentacion { factor: f64 },
}

impl Escenario {
    pub fn arranque() -> Self {
        unimplemented!()
    }

    pub fn servo() -> Self {
        unimplemented!()
    }

    // reactor en estado estacionario para evaluar rechazo de perturbaciones.
    pub fn regulatorio() -> Self {
        unimplemented!()
    }
}

impl Perturbacion {
    /// Busca una perturbación en el catálogo estándar por su nombre clave.
    pub fn buscar_por_nombre(_nombre: &str) -> Option<Self> {
        unimplemented!()
    }

    // Aplica la perturbación alterando las entradas operativas de forma determinista.
    pub fn aplicar(&self, _inputs: &mut Inputs) {
        unimplemented!()
    }
}
