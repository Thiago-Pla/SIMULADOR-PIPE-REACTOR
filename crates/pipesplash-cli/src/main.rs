//! Ejecutable de línea de comandos de PipeSplash.
//!
//! ```text
//! pipesplash-cli step  --sp 350 --kp 2.0 --ti 60 --td 5 --seed 42
//! pipesplash-cli sweep --from 0.0 --to 1.0 --rate 1e-4
//! pipesplash-cli zn
//! ```
//!
//! Es el *composition root*: el único lugar que conoce los tipos concretos
//! (`Cstr`, `Valve`, `NoisySensor`, `Pid`). El core solo conoce traits.

mod args;
mod wiring;

use args::Command;

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    match args::parse(&argv) {
        Ok(Command::Step) => wiring::run_step(),
        Ok(Command::Sweep) => wiring::run_sweep(),
        Ok(Command::Zn) => wiring::run_zn(),
        Err(msg) => {
            eprintln!("{msg}\n\n{}", args::USAGE);
            std::process::exit(2);
        }
    }
}
