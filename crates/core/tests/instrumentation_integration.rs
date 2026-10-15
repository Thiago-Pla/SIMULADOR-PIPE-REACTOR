use core::instrumentation::{Pcg32, Sensor, Valve};
use core::traits::{Actuator, Sensor as SensorTrait};

#[test]
fn test_valve_and_sensor_chained_step_reproducibility() {
    // Función auxiliar para correr una simulación de 20 segundos
    let run_simulation = |seed: u64| -> Vec<f64> {
        let dt: f64 = 0.1; // 100 ms de paso de simulación
        let total_time: f64 = 20.0;
        let steps = (total_time / dt).round() as usize;

        // Válvula con tau_v = 1.0 s, caudal entre 0.0 y 0.05 m^3/s, arrancando cerrada (0 %)
        let mut valve = Valve::new(1.0, 0.0, 0.05, 0.0);

        // Sensor con tau_s = 2.0 s, 5 pasos de retardo (0.5 s), sigma = 0.2 K, T inicial = 350 K
        let rng = Pcg32::new(seed, 10);
        let mut sensor = Sensor::new(2.0, 5, 0.2, rng, 350.0);

        let mut measurements = Vec::with_capacity(steps);

        // En t = 1.0 s se abre la válvula al 75 %
        for step in 0..steps {
            let t = step as f64 * dt;
            let cmd = if t >= 1.0 { 75.0 } else { 0.0 };

            // 1. Actuador modula caudal
            let fj = valve.step(cmd, dt);

            // 2. Proceso ficticio: la temperatura cae proporcionalmente al caudal de refrigerante
            // T_verdad = 350 K - (fj / fj_max) * 50 K
            let temp_truth = 350.0 - (fj / 0.05) * 50.0;

            // 3. Sensor mide la temperatura con lag + delay + ruido
            let measured = sensor.measure(temp_truth, dt);
            measurements.push(measured);
        }

        measurements
    };

    // Corridas con la misma semilla deben producir exactamente la misma trayectoria
    let run1 = run_simulation(12345);
    let run2 = run_simulation(12345);
    assert_eq!(run1.len(), run2.len());
    for i in 0..run1.len() {
        assert_eq!(run1[i], run2[i], "Discrepancia determinista en el paso {i}");
    }

    // Corridas con semillas distintas deben diferir por el ruido estocástico
    let run3 = run_simulation(54321);
    let mut any_diff = false;
    for i in 0..run1.len() {
        if (run1[i] - run3[i]).abs() > 1e-9 {
            any_diff = true;
            break;
        }
    }
    assert!(
        any_diff,
        "Semillas distintas deben producir secuencias con ruido distinto"
    );

    // Validación fenomenológica:
    // Antes del escalón (t < 1.0 s), la medición promedio debe fluctuar cerca de 350 K
    let initial_mean: f64 = run1[0..10].iter().sum::<f64>() / 10.0;
    assert!((initial_mean - 350.0).abs() < 0.5);

    // Hacia el final (t = 20 s), tras la apertura al 75 %, T debe haber caído ~37.5 K (a ~312.5 K)
    let final_mean: f64 = run1[180..200].iter().sum::<f64>() / 20.0;
    let expected_final_temp = 350.0 - 0.75 * 50.0; // 312.5 K
    assert!(
        (final_mean - expected_final_temp).abs() < 1.0,
        "La temperatura final promedio {final_mean} debe aproximarse a {expected_final_temp}"
    );
}
