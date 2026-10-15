use core::pid::{
    AntiWindupMode, ControlMode, ControllerType, DerivativeMode, FirstOrderPlusDeadTime,
    LoopProcess, PidConfig, PidController, SecondOrderSystem, TuningRule, ZieglerNichols,
};
use core::traits::Controller;

#[test]
fn test_synthetic_step_response_eliminates_steady_state_error() {
    let mut plant = FirstOrderPlusDeadTime::new(1.2, 3.0, 0.5, 0.0);
    let config = PidConfig::new(1.8, 4.0, 0.3)
        .with_limits(0.0, 100.0)
        .with_dt_nominal(1.0);
    let mut controller = PidController::new(config);

    let dt = 1.0;
    let setpoint = 40.0;
    let mut pv = 0.0;

    for _ in 0..120 {
        let u = controller.update(pv, setpoint, dt);
        pv = plant.step(u, dt);
    }

    let error = (setpoint - pv).abs();
    assert!(
        error < 0.2,
        "Error en régimen permanente excesivo: PV={pv}, SP={setpoint}"
    );
}

#[test]
fn test_saturation_without_windup_recovers_immediately() {
    let config = PidConfig::new(2.0, 5.0, 0.0)
        .with_limits(0.0, 100.0)
        .with_anti_windup(AntiWindupMode::Clamping);
    let mut controller = PidController::new(config);

    let dt = 1.0;
    for _ in 0..100 {
        let u = controller.update(0.0, 200.0, dt);
        assert_eq!(u, 100.0);
    }

    let state = controller.state();
    assert!(
        state.i_term <= 100.0,
        "Windup desmedido: i_term={}",
        state.i_term
    );

    let u_recovered = controller.update(10.0, 0.0, dt);
    assert!(
        u_recovered < 100.0,
        "No desaturó de inmediato: u={u_recovered}"
    );
}

#[test]
fn test_filtered_derivative_attenuates_high_frequency_noise() {
    let config = PidConfig::new(1.0, f64::INFINITY, 4.0)
        .with_filter_n(10.0)
        .with_limits(-500.0, 500.0);
    let mut controller = PidController::new(config);

    let dt = 1.0;
    let setpoint = 10.0;

    let mut d_magnitudes = Vec::new();
    for step in 0..50 {
        let t = step as f64 * dt;
        let noise = 0.5 * (2.0 * std::f64::consts::PI * 10.0 * t).sin();
        let pv_measured = 10.0 + noise;

        controller.update(pv_measured, setpoint, dt);
        d_magnitudes.push(controller.state().d_term.abs());
    }

    let max_d = d_magnitudes.iter().cloned().fold(0.0, f64::max);
    assert!(
        max_d < 5.0,
        "Derivada sobre señal ruidosa excedió filtro: max_d={max_d}"
    );
}

#[test]
fn test_derivative_kick_avoidance_on_setpoint_step() {
    let config = PidConfig::new(3.0, 10.0, 4.0).with_derivative_mode(DerivativeMode::OnMeasurement);
    let mut controller = PidController::new(config);

    let dt = 1.0;
    controller.update(50.0, 50.0, dt);
    assert_eq!(controller.state().d_term, 0.0);

    controller.update(50.0, 100.0, dt);

    assert_eq!(
        controller.state().d_term,
        0.0,
        "Se produjo derivative kick ante salto de SP"
    );
}

#[test]
fn test_bumpless_transfer_seamless_in_both_directions() {
    let config = PidConfig::new(2.5, 12.0, 1.0).with_limits(0.0, 100.0);
    let mut controller = PidController::new(config);

    let dt = 1.0;
    let pv = 25.0;
    let sp = 35.0;

    controller.set_mode(ControlMode::Manual);
    controller.set_manual_output(68.4);
    let u_man = controller.update(pv, sp, dt);
    assert_eq!(u_man, 68.4);

    controller.set_mode(ControlMode::Auto);
    let u_auto = controller.update(pv, sp, dt);
    assert!(
        (u_auto - 68.4).abs() < 1e-9,
        "Discontinuidad Manual -> Auto: esperada 68.4, obtenida {u_auto}"
    );

    controller.set_mode(ControlMode::Manual);
    assert_eq!(controller.manual_output(), u_auto);
    let u_man2 = controller.update(pv, sp, dt);
    assert_eq!(u_man2, u_auto);
}

#[test]
fn test_ziegler_nichols_fopdt_autotuning_and_control() {
    let mut plant = FirstOrderPlusDeadTime::new(1.0, 6.0, 2.0, 0.0);

    let critical = ZieglerNichols::find_ku_pu_relay(&mut plant, 0.0, 0.0, 4.0, 0.1, 90.0)
        .expect("Fallo Ku/Pu por relé");

    assert!(critical.ku > 0.0 && critical.ku.is_finite());
    assert!(critical.pu > 0.0 && critical.pu.is_finite());

    let tuning =
        ZieglerNichols::calculate_tuning(critical, TuningRule::TyreusLuyben, ControllerType::PID)
            .expect("Fallo sintonización");

    assert!(tuning.kp > 0.0);
    assert!(tuning.ti > 0.0);
    assert!(tuning.td > 0.0);

    let mut pid = PidController::new(tuning.with_limits(-100.0, 100.0));
    plant.reset();

    let target = 15.0;
    let dt = 0.1;
    let mut pv = 0.0;
    for _ in 0..700 {
        let u = pid.step(pv, target, dt);
        pv = plant.step(u, dt);
    }

    assert!(
        (pv - target).abs() < 1.0,
        "PID sintonizado no alcanzó consigna en FOPDT"
    );
}

#[test]
fn test_ziegler_nichols_second_order_autotuning() {
    let mut plant = SecondOrderSystem::new(1.5, 0.8, 0.25, 0.0);

    let critical = ZieglerNichols::find_ku_pu_relay(&mut plant, 5.0, 5.0, 3.0, 0.05, 70.0)
        .expect("Fallo oscilaciones en segundo orden");

    assert!(critical.ku > 0.0);
    assert!(critical.pu > 0.0);

    let tuning = ZieglerNichols::calculate_tuning(
        critical,
        TuningRule::ClassicZieglerNichols,
        ControllerType::PID,
    )
    .expect("Fallo cálculo ZN");

    assert!(tuning.kp > 0.0);
    assert!(tuning.ti > 0.0);
    assert!(tuning.td > 0.0);
}
