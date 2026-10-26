//! Definición de escenarios de simulación (arranque, servo, regulatorio)
use crate::types::{Inputs, State};

/// Tipo de escenario
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoEscenario {
    Arranque,
    Servo,
    Regulatorio,
}

#[derive(Debug, Clone, PartialEq)]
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

#[derive(Debug, Clone, PartialEq)]
pub enum Perturbacion {
    // perturbarciones posible del sistema
    TemperaturaAlimentacion { delta_k: f64 },
    CaudalAlimentacion { factor: f64 },
    ConcentracionAlimentacion { factor: f64 },
}

const F_NOMINAL: f64 = 0.01;
const CA0_NOMINAL: f64 = 2000.0;
const CB0_NOMINAL: f64 = 2000.0;
const T0_NOMINAL: f64 = 300.0;
const FJ_NOMINAL: f64 = 0.005;
const TJ0_NOMINAL: f64 = 290.0;
const T_AMBIENTE: f64 = 300.0;
const T_OPERACION: f64 = 350.0;

fn entradas_nominales() -> Inputs {
    Inputs::new(
        F_NOMINAL,
        CA0_NOMINAL,
        CB0_NOMINAL,
        T0_NOMINAL,
        FJ_NOMINAL,
        TJ0_NOMINAL,
    )
}

impl Escenario {
    pub fn arranque() -> Self {
        Self {
            tipo: TipoEscenario::Arranque,
            descripcion:
                "Arranque: reactor frío y de baja concentración, a calentar hasta la consigna"
                    .to_string(),
            estado_inicial: State {
                ca: 0.0,
                cb: 0.0,
                t: T_AMBIENTE,
                tj: T_AMBIENTE,
            },
            entradas_base: entradas_nominales(),
            consigna_inicial: T_OPERACION,
            modo_automatico_inicial: false,
            kp: 1.5,
            ti: 120.0,
            td: 0.0,
        }
    }

    pub fn servo() -> Self {
        let t_inicial = 340.0;
        Self {
            tipo: TipoEscenario::Servo,
            descripcion:
                "Servo: reactor caliente en automático, para evaluar seguimiento de consigna"
                    .to_string(),
            estado_inicial: State {
                ca: 1000.0,
                cb: 1000.0,
                t: t_inicial,
                tj: 320.0,
            },
            entradas_base: entradas_nominales(),
            consigna_inicial: t_inicial,
            modo_automatico_inicial: true,
            kp: 1.5,
            ti: 120.0,
            td: 0.0,
        }
    }

    pub fn regulatorio() -> Self {
        Self {
            tipo: TipoEscenario::Regulatorio,
            descripcion:
                "Regulatorio: reactor en su punto nominal, para evaluar rechazo de perturbaciones"
                    .to_string(),
            estado_inicial: State {
                ca: 1000.0,
                cb: 1000.0,
                t: T_OPERACION,
                tj: 330.0,
            },
            entradas_base: entradas_nominales(),
            consigna_inicial: T_OPERACION,
            modo_automatico_inicial: true,
            kp: 1.5,
            ti: 120.0,
            td: 0.0,
        }
    }
}

impl Perturbacion {
    pub fn buscar_por_nombre(nombre: &str) -> Option<Self> {
        match nombre {
            "T0_minus_10" => Some(Perturbacion::TemperaturaAlimentacion { delta_k: -10.0 }),
            "T0_plus_10" => Some(Perturbacion::TemperaturaAlimentacion { delta_k: 10.0 }),
            "F_minus_20" => Some(Perturbacion::CaudalAlimentacion { factor: 0.80 }),
            "F_plus_20" => Some(Perturbacion::CaudalAlimentacion { factor: 1.20 }),
            "CA0_minus_10" => Some(Perturbacion::ConcentracionAlimentacion { factor: 0.90 }),
            "CA0_plus_10" => Some(Perturbacion::ConcentracionAlimentacion { factor: 1.10 }),
            _ => None,
        }
    }

    pub fn aplicar(&self, inputs: &mut Inputs) {
        match self {
            Perturbacion::TemperaturaAlimentacion { delta_k } => inputs.t0 += delta_k,
            Perturbacion::CaudalAlimentacion { factor } => inputs.f *= factor,
            Perturbacion::ConcentracionAlimentacion { factor } => {
                inputs.ca0 *= factor;
                inputs.cb0 *= factor;
            }
        }
    }
}
