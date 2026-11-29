#[derive(Debug, Clone, PartialEq)]
pub struct FirstOrder {
    tau: f64,
    y: f64,
}

impl FirstOrder {
    pub fn new(tau: f64, y0: f64) -> Self {
        Self {
            tau: tau.max(0.0),
            y: y0,
        }
    }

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

    pub fn value(&self) -> f64 {
        self.y
    }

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
        let tau = 2.0; 
        let mut filter = FirstOrder::new(tau, 0.0);
        let dt = 0.05;
        let mut t = 0.0;
        let u = 100.0; 

        while t < tau - 1e-9 {
            filter.step(u, dt);
            t += dt;
        }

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

        for _ in 0..100 {
            filter.step(u, dt);
        }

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
