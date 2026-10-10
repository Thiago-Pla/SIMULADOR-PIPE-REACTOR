// crates/core/src/instrumentation/first_order.rs

/// Bloque dinámico de primer orden: tau * dy/dt + y = u.
///
/// Resuelto analíticamente con discretización exacta:
/// alpha = 1 - exp(-dt / tau),  y_{k+1} = y_k + alpha * (u - y_k)
#[derive(Debug, Clone, PartialEq)]
pub struct FirstOrder {
    tau: f64,
    y: f64,
}

impl FirstOrder {
    /// Crea un nuevo bloque de primer orden.
    ///
    /// # Parámetros
    /// - `tau`: Constante de tiempo [s]. Si `tau <= 0.0`, la respuesta es instantánea.
    /// - `y0`: Estado inicial.
    pub fn new(tau: f64, y0: f64) -> Self {
        Self {
            tau: tau.max(0.0), // Aseguramos que tau no sea negativo
            y: y0,
        }
    }

    /// Avanza la dinámica un paso `dt` [s] ante la entrada `u` y retorna el nuevo estado `y`.
    pub fn step(&mut self, u: f64, dt: f64) -> f64 {
        if dt <= 0.0 {
            return self.y;
        }

        if self.tau <= 0.0 {
            self.y = u;
            return self.y;
        }

        let alpha = 1.0 - (-dt / self.tau).exp();
        self.y += alpha * (u - self.y);

        self.y
    }

    /// Retorna el valor actual del estado `y`.
    pub fn value(&self) -> f64 {
        self.y
    }

    /// Reinicia o fuerza el estado `y` a un valor específico.
    pub fn reset(&mut self, y0: f64) {
        self.y = y0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_first_order_tau_zero_instantaneous() {
        let mut filter = FirstOrder::new(0.0, 10.0);
        let out = filter.step(50.0, 0.1);
        assert_eq!(out, 50.0);
        assert_eq!(filter.value(), 50.0);
    }

    #[test]
    fn test_first_order_step_63_percent_at_tau() {
        let tau = 2.0; // constante de tiempo de prueba en segundos
        let mut filter = FirstOrder::new(tau, 0.0);
        let dt = 0.05;
        let mut t = 0.0;
        let u = 100.0; // escalón a 100

        while t < tau - 1e-9 {
            filter.step(u, dt);
            t += dt;
        }

        // En t = tau, la respuesta teórica exacta es u * (1 - e^-1) = 63.2120558... %
        let expected = u * (1.0 - (-1.0_f64).exp());
        assert!(
            (filter.value() - expected).abs() < 1e-6,
            "En t = tau el valor {} difiere del 63.2 % esperado ({})",
            filter.value(),
            expected
        );
    }

    #[test]
    fn test_first_order_convergence() {
        let tau = 1.0;
        let mut filter = FirstOrder::new(tau, 0.0);
        let dt = 0.1;
        let u = 42.0;

        // Simulamos 10 constantes de tiempo (10 s)
        for _ in 0..100 {
            filter.step(u, dt);
        }

        // El error residual tras 10*tau es u * e^-10 = 42 * 4.54e-5 = 0.0019
        // Usamos una tolerancia de 0.002 (2e-3)
        assert!(
            (filter.value() - u).abs() < 2e-3,
            "Debe converger al valor final tras 10*tau"
        );
    }

    #[test]
    fn test_first_order_no_overshoot() {
        let mut filter = FirstOrder::new(1.5, 0.0);
        let dt = 0.1;
        let u = 1.0;
        let mut prev = 0.0;

        for _ in 0..50 {
            let val = filter.step(u, dt);
            assert!(
                val >= prev,
                "La respuesta debe ser monótona creciente: {val} < {prev}"
            );
            assert!(
                val <= u + 1e-12,
                "No debe haber sobrepaso (overshoot): {val} > {u}"
            );
            prev = val;
        }
    }
}
