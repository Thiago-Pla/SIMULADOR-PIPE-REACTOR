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
    TemperaturaRefrigerante { delta_tj0_k: f64 },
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
            "Tj0_plus_8" | "delta_tj0" => {
                Some(Perturbacion::TemperaturaRefrigerante { delta_tj0_k: 8.0 })
            }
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
            Perturbacion::TemperaturaRefrigerante { delta_tj0_k } => {
                inputs.tj0 = (inputs.tj0 + delta_tj0_k).max(1.0);
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_escenario_arranque_consistencia() {
        let esc = Escenario::arranque();
        assert_eq!(esc.tipo, TipoEscenario::Arranque);

        // En el arranque el reactor arranca a temperatura ambiente (300 K) y baja concentración
        assert!(
            esc.estado_inicial.t <= 300.0,
            "Temperatura inicial debe ser fría"
        );
        assert!(
            esc.estado_inicial.ca >= 0.0,
            "Concentración no puede ser negativa"
        );
        assert!(
            esc.consigna_inicial > esc.estado_inicial.t,
            "Consigna debe buscar calentar"
        );
        assert!(
            esc.entradas_base.f > 0.0,
            "Caudal de entrada debe ser positivo"
        );
        assert!(
            esc.entradas_base.fj > 0.0,
            "Caudal de refrigerante debe ser positivo"
        );
    }

    #[test]
    fn test_escenario_servo_consistencia() {
        let esc = Escenario::servo();
        assert_eq!(esc.tipo, TipoEscenario::Servo);

        // En el servo el reactor ya está caliente y en control automático
        assert!(
            esc.modo_automatico_inicial,
            "Servo debe iniciar en modo automático"
        );
        assert!(
            esc.estado_inicial.t > 320.0,
            "Debe arrancar en estado caliente/operativo"
        );
        assert!(esc.kp != 0.0, "Kp del PID debe estar sintonizado");
        assert!(esc.ti > 0.0, "Ti del PID debe ser positivo");
    }

    #[test]
    fn test_escenario_regulatorio_consistencia() {
        let esc = Escenario::regulatorio();
        assert_eq!(esc.tipo, TipoEscenario::Regulatorio);

        // En regulatorio el reactor está en su punto de trabajo nominal listo para perturbaciones
        assert!(
            esc.modo_automatico_inicial,
            "Regulatorio debe iniciar en modo automático"
        );
        assert_eq!(
            esc.estado_inicial.t, esc.consigna_inicial,
            "Debe arrancar en el setpoint"
        );
    }

    #[test]
    fn test_buscar_perturbacion_por_nombre() {
        assert!(Perturbacion::buscar_por_nombre("T0_minus_10").is_some());
        assert!(Perturbacion::buscar_por_nombre("T0_plus_10").is_some());
        assert!(Perturbacion::buscar_por_nombre("F_plus_20").is_some());
        assert!(Perturbacion::buscar_por_nombre("CA0_plus_10").is_some());
        assert!(Perturbacion::buscar_por_nombre("Tj0_plus_8").is_some());
        assert!(Perturbacion::buscar_por_nombre("delta_tj0").is_some());
        assert!(Perturbacion::buscar_por_nombre("perturbacion_inexistente").is_none());
    }

    #[test]
    fn test_aplicar_perturbacion_temperatura_t0() {
        let mut inputs = Inputs::new(0.01, 2000.0, 2000.0, 300.0, 0.005, 290.0);
        let pert = Perturbacion::TemperaturaAlimentacion { delta_k: -10.0 };
        pert.aplicar(&mut inputs);

        assert_eq!(inputs.t0, 290.0, "T0 debió reducirse en 10 K");
        assert_eq!(inputs.f, 0.01, "Caudal F no debió cambiar");
    }

    #[test]
    fn test_aplicar_perturbacion_caudal_f() {
        let mut inputs = Inputs::new(0.01, 2000.0, 2000.0, 300.0, 0.005, 290.0);
        let pert = Perturbacion::CaudalAlimentacion { factor: 1.20 }; // +20%
        pert.aplicar(&mut inputs);

        assert!(
            (inputs.f - 0.012).abs() < 1e-9,
            "F debió incrementarse un 20%"
        );
        assert_eq!(inputs.t0, 300.0, "T0 no debió cambiar");
    }

    #[test]
    fn test_aplicar_perturbacion_concentracion() {
        let mut inputs = Inputs::new(0.01, 2000.0, 2000.0, 300.0, 0.005, 290.0);
        let pert = Perturbacion::ConcentracionAlimentacion { factor: 1.10 }; // +10%
        pert.aplicar(&mut inputs);

        assert!((inputs.ca0 - 2200.0).abs() < 1e-9, "CA0 debió subir un 10%");
        assert!((inputs.cb0 - 2200.0).abs() < 1e-9, "CB0 debió subir un 10%");
    }

    #[test]
    fn test_aplicar_perturbacion_temperatura_refrigerante_tj0() {
        let mut inputs = Inputs::new(0.01, 2000.0, 2000.0, 300.0, 0.005, 290.0);
        let pert = Perturbacion::TemperaturaRefrigerante { delta_tj0_k: 8.0 };
        pert.aplicar(&mut inputs);

        assert_eq!(inputs.tj0, 298.0, "Tj0 debió incrementarse en 8 K");
        assert_eq!(inputs.t0, 300.0, "T0 no debió cambiar");
        assert_eq!(inputs.f, 0.01, "F no debió cambiar");
        assert_eq!(inputs.ca0, 2000.0, "CA0 no debió cambiar");
    }
}
