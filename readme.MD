# PipeSplash — Sprint 1: núcleo del modelo y PID

Simulador de reactor CSTR (Taller de Programación 95.08). Este sprint cubre el
modelo, la instrumentación y el PID, validados por línea de comandos, **sin
dependencias externas**. Sin frontend ni red.

## Estructura

```
crates/
├── pipesplash-core/   # contracts, model (A), sim (B), pid (C), instrumentation (D)
└── pipesplash-cli/    # composition root: escalón, barrido y Ziegler–Nichols
docs/                  # contratos, modelo, plantilla de rustdoc, decisiones, minutas
```

| Módulo            | Responsable | Rustdoc de entrada |
|-------------------|-------------|--------------------|
| `model`           | A: ________ | `model/mod.rs`     |
| `sim`             | B: ________ | `sim/mod.rs`       |
| `pid`             | C: ________ | `pid/mod.rs`       |
| `instrumentation` | D: ________ | `instrumentation/mod.rs` |

Regla de dependencias: `model`, `pid` e `instrumentation` solo dependen de
`contracts` y no se conocen entre sí. `sim` es genérico sobre los traits.

## Comandos

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                 # los tests pendientes están en #[ignore]
cargo test --workspace -- --ignored    # lista lo que falta implementar
cargo doc --workspace --no-deps --open
cargo run -p pipesplash-cli -- step --sp 350
```