<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/pipesplash-horizontal-dark.svg">
    <img src="docs/brand/pipesplash-horizontal-light.svg" alt="REACTORES QUIMICOS 3D FIUBA" width="380" />
  </picture>
</p>

<p align="center">
  <strong>Simulación de reactores químicos en 3D, directo en el navegador.</strong><br>
  Laboratorio virtual interactivo en Rust y WebAssembly para CSTR, Batch y PFR.<br>
  Cero instalaciones en modo local, física determinista y operación colaborativa en tiempo real.
</p>


<p align="center">
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License MIT"></a>
</p>

<p align="center">
  <img src="docs/screenshots/lobby.gif" alt="Lobby interactivo 3D del simulador mostrando los reactores CSTR, Batch y PFR" width="100%" />
</p>

<p align="center">
  <img src="docs/screenshots/cstr-room.jpg" alt="Sala de simulación de Reactor CSTR con visor 3D interactivo, telemetría en vivo, lazo PID y corrientes de entrada" width="100%" />
</p>

---



Esto es un simulador web interactivo de reactores químicos ideales que corre en cualquier navegador moderno. Te permite configurar corrientes de entrada, sintonizar lazos de control PID, inyectar perturbaciones térmicas o de concentración, rebobinar la corrida y analizar la respuesta en 2D y 3D. El motor numérico está escrito en **Rust** y compilado a **WebAssembly**, por lo que podés simular íntegramente en tu propia máquina sin depender de servidores externos, o bien compartir salas multiusuario sobre un servidor HTTP/1.1 propio.

Nació en la materia **Taller de Programación (95.08)** en [FIUBA](http://www.fi.uba.ar/) (Universidad de Buenos Aires), y conserva ese espíritu didáctico: además de calcular la evolución del reactor, **muestra el porqué físico detrás de cada curva**: la multiplicidad térmica $Q_g(T)$ vs. $Q_r(T)$ en el diagrama de van Heerden, la formación de puntos calientes axiales (*hot-spot*) en lechos tubulares, el retardo del sensor RTD y la actuación de la válvula con inercia mecánica.

Toda la interfaz está diseñada en **español**.

## Los reactores y modos

| Reactor / Modo | Estado | Qué hace |
|---|---|---|
| **CSTR** | Disponible | Tanque agitado continuo con reacción exotérmica de 2.º orden ($A + B \to C$). Incluye alimentación bicomponente $F_A / F_B$, lazo PID térmico automático/manual, escenarios preconfigurados (*Arranque en Frío*, *Control Servo*, *Regulatorio*) y **Diagrama de Estabilidad de van Heerden** ($Q_g$ vs. $Q_r$ con los 3 puntos de equilibrio). |
| **Batch** | Disponible | Reactor discontinuo por lotes con máquina de estados (`En Reposo → Cargando → Reaccionando → Descargando`). Modela la carga inicial por volúmenes de reactivos A/B, el mezclado mecánico acoplado al nivel de líquido, la reacción exotérmica y el vaciado inferior desde el **Secuenciador por Lotes**. |
| **PFR** | Disponible | Reactor tubular de flujo pistón discretizado en **20 celdas axiales** dentro de un haz multitubular refrigerado por carcasa. Calcula perfiles espaciales $T(z)$, $C_A(z)$ y $C_B(z)$ en vivo, detecta el **punto caliente axial** y dispara alertas ante riesgo de embalamiento térmico (*runaway*). |

## Como surge

Muchos simuladores de ingeniería química industriales requieren licencias costosas, instalaciones pesadas dependientes del sistema operativo o scripts en consola sin retroalimentación visual inmediata sobre qué ocurre físicamente dentro del equipo.

- **Cómputo local en WebAssembly.** Abrís el navegador, elegís el reactor y simulás en tu máquina a través de WASM, sin cuentas ni configuraciones previas.
- **Cero dependencias externas en el núcleo.** El motor físico ([crates/core](crates/core)), el serializador JSON/CSV ([crates/common](crates/common)), la lógica de salas ([crates/room](crates/room)) y el servidor HTTP/1.1 ([crates/server](crates/server)) están escritos íntegramente sobre la librería estándar de Rust (`std`).
- **Rebobinado determinista bit-a-bit.** Cada `1 s` simulado se guardan *checkpoints* completos del estado físico, el controlador PID y la semilla PRNG (`Pcg32`), permitiendo retroceder a cualquier instante pasado manteniendo reproducibilidad exacta.
- **Visor 3D conectado a la física.** La escena Three.js responde en tiempo real al nivel de líquido, agitación, apertura de válvula, temperatura medida vs. consigna y ubicación exacta del punto caliente axial, con modo de corte longitudinal (*Visión Interna*) e inspector de componentes por clic.

## Licencia

Publicado bajo licencia [MIT](Cargo.toml).

## Desarrollado por

Proyecto desarrollado para **Taller de Programación (95.08)** en la **Facultad de Ingeniería de la Universidad de Buenos Aires (FIUBA)**:

- **Thiago Pla** ([@Thiago-Pla](https://github.com/Thiago-Pla))
- **Nehuen Kendziura** ([@Nehuenkend](https://github.com/Nehuenkend))
- **Tomás Díaz Landaburu** ([@TomasDiazLandaburu-FIUBA](https://github.com/TomasDiazLandaburu-FIUBA))
- **Marco Bollini** ([@Marco-Bollini](https://github.com/Marco-Bollini))

