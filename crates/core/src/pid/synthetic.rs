/// Proceso dinámico en bucle cerrado para pruebas y sintonización.
pub trait LoopProcess {
    /// Avanza un paso con señal de control `u` y paso `dt`. Retorna la medición PV.
    fn step(&mut self, u: f64, dt: f64) -> f64;

    /// Reinicia a condición inicial.
    fn reset(&mut self);
}
