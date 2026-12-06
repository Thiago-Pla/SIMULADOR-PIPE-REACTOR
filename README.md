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

## Cómo usar el proyecto

### Requisitos previos

- **Rust estable** (edition 2024) con `rustup`, `cargo`, `rustfmt` y `clippy`.
- Target de WebAssembly:
  ```bash
  rustup target add wasm32-unknown-unknown
  ```
- **[Trunk](https://trunkrs.dev/)** para compilar y servir el frontend en WebAssembly:
  ```bash
  cargo install trunk
  ```

> **Tip:** Si usás `make run` o `make front`, el `Makefile` agrega automáticamente el target `wasm32-unknown-unknown` e instala `trunk` si todavía no los tenés.

---

### Ejecución local (modo offline en WebAssembly)

En modo local toda la física, el controlador PID y los *checkpoints* corren íntegramente en tu navegador mediante WebAssembly, sin necesidad de levantar el servidor backend.

**Opción recomendada (con `Makefile`):**

```bash
make run
# equivalente a:
make front
```

**Opción manual (con `trunk`):**

```bash
cd crates/web
trunk serve --open
```

Esto compila `crates/web` a WASM, levanta el servidor de desarrollo en `http://127.0.0.1:8080` y abre automáticamente el navegador. En el Lobby dejá seleccionada la pestaña **Simulación Local**, elegí el reactor (**CSTR**, **Batch** o **PFR**) y hacé clic en **Iniciar Simulación Local**.

---

### Ejecución para probar el modo online (multiusuario)

Para probar salas colaborativas en tiempo real necesitás levantar **dos procesos** en terminales separadas: el servidor HTTP/1.1 (`crates/server`) y el frontend WebAssembly (`crates/web`).

**Terminal 1 — Servidor HTTP/1.1 de salas:**

```bash
cargo run -p server
```

Por defecto escucha en `http://0.0.0.0:3000` (el frontend se conecta a `http://localhost:3000`) y crea automáticamente una sala inicial lista para usar: **`#A1B2`** (reactor CSTR, semilla `42`).

Si necesitás cambiar el puerto del servidor, podés pasar la variable `PORT`:

```bash
PORT=3000 cargo run -p server
```

**Terminal 2 — Frontend WebAssembly:**

```bash
make run
# o manualmente:
cd crates/web && trunk serve --open
```

Para simular varios operadores en simultáneo en la misma máquina, abrí dos o más pestañas en `http://127.0.0.1:8080` (o `http://localhost:8080`), ingresá con distintos nombres/roles y conectate a la misma sala.

---

### Cómo configurar y usar las salas

#### Desde el Lobby web

1. **Elegí el reactor** en el carrusel 3D (**CSTR**, **Batch** o **PFR**).
2. **Configurá tu identidad:** completá el **Nombre de operador** y elegí el **Rol** (`Alumno` o `Docente`, visible en el panel de usuarios activos y en la bitácora de eventos de la sala).
3. **Elegí el modo de ingreso:**
   - **Simulación Local:** inicia una sala local aislada en WebAssembly (`LOCAL`), sin conexión al servidor.
   - **Crear Sala Online:** solicita al servidor crear una sala nueva con el reactor seleccionado (`POST /api/rooms`), recibe un código único con formato `RX-XXXX` y entra a operar en pausa para que puedas configurar condiciones iniciales o compartir la sala.
   - **Unirse a Sala Online:** ingresá el código de una sala existente (por defecto viene precargado **`A1B2`**, la sala que crea el servidor al iniciar) y hacé clic en **Unirse a Sala Online** para sincronizar telemetría, usuarios activos y bitácora.

> **Enlace directo de invitación:** dentro de una sala online, el botón de compartir de la barra superior copia una URL con el formato `http://127.0.0.1:8080/?room=RX-XXXX` (o `/?room=A1B2`). Al abrir ese enlace en otro navegador o pestaña, el Lobby selecciona automáticamente **Unirse a Sala Online** con el código ya completado.
>
> **Fallback automático:** si intentás crear o unirte a una sala online cuando `crates/server` no está ejecutándose en `:3000`, la aplicación pasa automáticamente a modo local para que puedas seguir simulando sin interrupciones.

#### Configuración y pruebas de salas vía API HTTP (`curl`)

El servidor expone una API REST HTTP/1.1 propia (sin dependencias externas) sobre `http://localhost:3000`:

| Método y ruta | Descripción |
|---|---|
| `GET /health` | Healthcheck liviano que responde `200 OK` (`{"status":"ok"}`). |
| `POST /api/rooms` | Crea una nueva sala (`reactor_type`: `"cstr"`, `"batch"` o `"pfr"`, y `seed` entero). Devuelve `room_id`. |
| `POST /api/rooms/:id/join` | Une un usuario a la sala (`user_name` y `role`: `"student"` o `"teacher"`). Devuelve el *snapshot* inicial. |
| `GET /api/rooms/:id/telemetry?since=0&epoch=0` | Obtiene telemetría incremental y eventos desde una secuencia/época dada. |
| `POST /api/rooms/:id/command` | Envía un comando de control a la sala (identifica al usuario vía `?user=...` o header `x-user-name`). |
| `POST /api/rooms/:id/batch_op` | Ejecuta una operación del secuenciador Batch sobre la sala. |
| `GET /api/rooms/:id/export` | Descarga el historial de telemetría de la sala en formato CSV. |

Ejemplo rápido para crear una sala PFR y unirte desde terminal:

```bash
# Crear sala PFR con semilla 42
curl -X POST http://localhost:3000/api/rooms \
  -H "Content-Type: application/json" \
  -d '{"reactor_type":"pfr","seed":42}'

# Unirse a la sala por defecto A1B2 como Docente
curl -X POST http://localhost:3000/api/rooms/A1B2/join \
  -H "Content-Type: application/json" \
  -d '{"user_name":"Docente 1","role":"teacher"}'

# Exportar telemetría en CSV
curl http://localhost:3000/api/rooms/A1B2/export
```

---

## Ejecución con Docker

Si preferís probar el proyecto completo (modo local y salas online) **sin instalar Rust ni `trunk`** en tu máquina, podés levantar el backend y el frontend directamente con Docker Compose desde la raíz del repositorio:

```bash
docker compose up --build
```

Una vez compiladas las imágenes, los servicios quedan disponibles localmente en:

- **Simulador Web (Nginx + WASM):** `http://localhost:8080`
- **Servidor de salas (HTTP/1.1):** `http://localhost:3000`

Para correrlo en segundo plano agregá `-d` (`docker compose up --build -d`), y para detener y limpiar los contenedores junto con la red creada ejecutá:

```bash
docker compose down
```

<details>
<summary><strong>Opcional: levantar contenedores individuales por separado</strong></summary>

Si solo querés correr uno de los dos servicios en contenedor (por ejemplo, levantar únicamente el servidor con Docker mientras corrés el frontend con `make run`):

```bash
# Solo el servidor de salas (puerto 3000)
docker build -f Dockerfile.server -t pipesplash-server .
docker run --rm -p 3000:3000 pipesplash-server

# Solo el frontend web conectado al backend local (puerto 8080)
docker build -f Dockerfile.web --build-arg PIPESPLASH_API_URL=http://localhost:3000 -t pipesplash-web .
docker run --rm -p 8080:80 pipesplash-web
```

</details>

---

## Verificación, tests y calidad de código

El repositorio incluye un [Makefile](Makefile) alineado con el workflow de [CI](.github/workflows/ci.yml) para validar formato, *linting*, compilación nativa, compilación WebAssembly y tests.

### Atajos con `make`

```bash
# Ejecutar TODAS las verificaciones (formato + clippy + build + wasm + tests)
make all

# Verificar formato, clippy, compilación del workspace y target WASM (sin tests)
make check

# Ejecutar todos los tests del workspace
make test

# Formatear automáticamente todo el código del proyecto
make format
```

### Comandos individuales de `cargo`

Si preferís correr cada verificación por separado:

```bash
# 1. Formatear el código
cargo fmt --all

# 2. Verificar formato sin modificar archivos (como en CI)
cargo fmt --all -- --check

# 3. Análisis estático con Clippy (trata cualquier warning como error)
cargo clippy --workspace --all-targets -- -D warnings

# 4. Compilar todos los crates del workspace
cargo build --workspace

# 5. Verificar que el frontend compila a WebAssembly
cargo check -p web --target wasm32-unknown-unknown

# 6. Ejecutar toda la suite de tests del workspace
cargo test --workspace
```

Para correr los tests de un crate puntual:

```bash
cargo test -p core     # Motor físico, integradores RK4/Euler, PID y reactores
cargo test -p common   # Parser/serializador JSON, DTOs y protocolo
cargo test -p room     # Lógica de salas, checkpoints, rebobinado y eventos
cargo test -p server   # Parser HTTP/1.1, router y endpoints de salas
cargo test -p web      # Lógica auxiliar y helpers del frontend Yew
```

## Licencia

Publicado bajo licencia [MIT](Cargo.toml).

## Desarrollado por

Proyecto desarrollado para **Taller de Programación (95.08)** en la **Facultad de Ingeniería de la Universidad de Buenos Aires (FIUBA)**:

- **Thiago Pla** ([@Thiago-Pla](https://github.com/Thiago-Pla))
- **Nehuen Kendziura** ([@Nehuenkend](https://github.com/Nehuenkend))
- **Tomás Díaz Landaburu** ([@TomasDiazLandaburu-FIUBA](https://github.com/TomasDiazLandaburu-FIUBA))
- **Marco Bollini** ([@Marco-Bollini](https://github.com/Marco-Bollini))

