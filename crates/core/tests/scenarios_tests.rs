use core::scenarios::*;
use core::types::Inputs;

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
fn test_escenario_serializacion_json_roundtrip() {
    let esc = Escenario::servo();
    let json = serde_json::to_string(&esc).expect("Escenario debe ser serializable a JSON");
    let deserialized: Escenario =
        serde_json::from_str(&json).expect("Escenario debe deserializarse");
    assert_eq!(esc, deserialized);
}

#[test]
fn test_buscar_perturbacion_por_nombre() {
    assert!(Perturbacion::buscar_por_nombre("T0_minus_10").is_some());
    assert!(Perturbacion::buscar_por_nombre("T0_plus_10").is_some());
    assert!(Perturbacion::buscar_por_nombre("F_plus_20").is_some());
    assert!(Perturbacion::buscar_por_nombre("CA0_plus_10").is_some());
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
