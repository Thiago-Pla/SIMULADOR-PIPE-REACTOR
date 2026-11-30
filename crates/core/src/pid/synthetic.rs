pub trait LoopProcess {
    fn step(&mut self, u: f64, dt: f64) -> f64;
    fn reset(&mut self);
}
