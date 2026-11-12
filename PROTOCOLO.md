# Protocolo de Comunicación REST - PipeSplash

Este documento especifica la API REST HTTP/1.1 y el modelo de sincronización utilizado por el simulador de reactores químicos (CSTR, Batch y PFR). Sustituye los mensajes basados en WebSockets (`ClientMsg` y `ServerMsg`) por un esquema puro de petición-respuesta y polling incremental implementado sobre sockets TCP con Tokio y serialización JSON propia sin dependencias externas.

---

## 1. Principios de Diseño y Concurrencia

1. **Servidor Autoritativo y Actor por Sala:** Cada sala de simulación posee el estado físico del reactor y corre en un hilo dedicado. Las peticiones de comando (`POST`) se encolan mediante un canal `mpsc` y se aplican secuencialmente (FIFO) de manera determinista.
2. **Resolución de Conflictos:** Si dos comandos modifican la misma variable de operación, prevalece el último en llegar. Cada comando incluye un identificador correlativo `client_seq: u64` que permite al cliente emisor descartar ecos viejos y evitar parpadeos (*flickering*) en la interfaz.
3. **Sincronización por Polling Incremental:** El cliente no mantiene una conexión persistente por sala; realiza consultas periódicas a 5 Hz (cada 200 ms) solicitando muestras nuevas con `GET /api/rooms/{id}/telemetry?since_seq=N`.
4. **Manejo de Rebobinado y Épocas:** Cada comando de rebobinado restaura un punto de control previo e incrementa el contador de `epoch`. Los números de secuencia `seq_id` continúan creciendo de forma monótona, y el cliente descarta de sus gráficos las muestras posteriores al instante restaurado.
5. **Detección de Desfase:** Si un cliente se retrasó o reconectó y el `since_seq` solicitado ya fue purgado del buffer circular de la sala, el servidor envía un `snapshot` completo para forzar la resincronización.
6. **Manejo de Errores HTTP:** Peticiones malformadas o campos con tipos incorrectos retornan `400 Bad Request` con un mensaje descriptivo sin producir `panic` en el servidor. Salas inexistentes retornan `404 Not Found`.

---

## 2. Resumen de Endpoints de la API REST

| Método | Ruta | Cuerpo de Petición (JSON) | Respuesta (JSON) / Efecto |
| :--- | :--- | :--- | :--- |
| **`POST`** | `/api/rooms` | `CreateRoomRequest` | `CreateRoomResponse` (código `room_id`). |
| **`POST`** | `/api/rooms/{id}/join` | `JoinRoomRequest` | `JoinRoomResponse` (`snapshot` inicial del estado y usuarios). |
| **`GET`** | `/api/rooms/{id}/telemetry` | Query: `?since_seq=N` | `TelemetryResponse` (muestras nuevas, usuarios y reloj). |
| **`POST`** | `/api/rooms/{id}/command` | `CommandPayload` | `200 OK` (encola el comando en el canal `mpsc` de la sala). |
| **`POST`** | `/api/rooms/{id}/batch_op` | `BatchOpRequest` | `200 OK` (exclusivo de Batch: carga, reacción, descarga). |
| **`GET`** | `/api/rooms/{id}/export` | *Sin parámetros* | `text/csv` (descarga el historial en formato tabular). |

---

## 3. Especificación de DTOs y Cuerpos JSON

Todas las cadenas enumeradas utilizan la convención `snake_case`.

### 3.1. Creación de Sala (`POST /api/rooms`)

#### Petición (`CreateRoomRequest`):
```json
{
  "reactor_type": "cstr",
  "seed": 12345
}
```
* `reactor_type`: `"cstr"`, `"batch"` o `"pfr"`.
* `seed`: Semilla entera de 64 bits para inicializar el generador de ruido pseudoaleatorio determinista.

#### Respuesta (`CreateRoomResponse`):
```json
{
  "room_id": "sala-a1b2c3"
}
```

---

### 3.2. Ingreso a la Sala (`POST /api/rooms/{id}/join`)

#### Petición (`JoinRoomRequest`):
```json
{
  "user_name": "Docente1",
  "role": "teacher"
}
```
* `role`: `"teacher"` o `"student"`.

#### Respuesta (`JoinRoomResponse`):
Retorna el `snapshot` completo con el estado de la planta, variables operativas y usuarios activos:
```json
{
  "snapshot": {
    "room_id": "sala-a1b2c3",
    "reactor_type": "cstr",
    "batch_phase": null,
    "epoch": 1,
    "latest_seq_id": 45,
    "sim_time_s": 4.5,
    "speed": "x1",
    "pid_auto": true,
    "pid_sp_k": 350.0,
    "kp": 2.5,
    "ti": 12.0,
    "td": 0.8,
    "f": 0.05,
    "ca0": 1.0,
    "cb0": 1.2,
    "t0": 300.0,
    "tj0": 295.0,
    "latest_sample": {
      "seq_id": 45,
      "epoch": 1,
      "sim_time_s": 4.5,
      "ca": 0.45,
      "cb": 0.65,
      "t_real": 349.8,
      "t_measured": 350.1,
      "tj": 295.4,
      "valve_cmd_pct": 52.3,
      "pid_sp": 350.0,
      "stiffness_warning": false,
      "batch_phase": null,
      "axial_ca": null,
      "axial_t": null
    },
    "active_users": [
      {
        "user_name": "Docente1",
        "role": "teacher",
        "last_control": null
      }
    ],
    "recent_events": [
      {
        "event_id": 1,
        "sim_time_s": 0.0,
        "user_name": "Docente1",
        "role": "teacher",
        "description": "ingresó a la sala como Docente"
      }
    ]
  }
}
```

---

### 3.3. Consulta de Telemetría (`GET /api/rooms/{id}/telemetry?since_seq=N`)

Devuelve el vector de muestras registradas desde la secuencia `since_seq`. Si el cliente está al día, `samples` es una lista vacía.

#### Respuesta (`TelemetryResponse`):
```json
{
  "epoch": 1,
  "speed": "x1",
  "rewound_to_sim_time_s": null,
  "samples": [
    {
      "seq_id": 46,
      "epoch": 1,
      "sim_time_s": 4.6,
      "ca": 0.448,
      "cb": 0.648,
      "t_real": 349.85,
      "t_measured": 350.08,
      "tj": 295.42,
      "valve_cmd_pct": 52.4,
      "pid_sp": 350.0,
      "stiffness_warning": false,
      "batch_phase": null,
      "axial_ca": null,
      "axial_t": null
    }
  ],
  "snapshot": null,
  "active_users": [
    {
      "user_name": "Docente1",
      "role": "teacher",
      "last_control": "set_valve_manual"
    }
  ],
  "recent_events": [
    {
      "event_id": 2,
      "sim_time_s": 4.6,
      "user_name": "Docente1",
      "role": "teacher",
      "description": "fijó apertura manual de válvula al 52.4%"
    }
  ]
}
```
* **En caso de reactor PFR:** Los campos `axial_ca` y `axial_t` contienen arreglos de 20 números de coma flotante representando los perfiles axiales de concentración y temperatura a lo largo del tubo.
* **En caso de rebobinado:** `rewound_to_sim_time_s` indica el instante temporal al que se retornó y `epoch` se incrementa.

---

### 3.4. Comandos de Operación (`POST /api/rooms/{id}/command`)

El cuerpo es un objeto `CommandPayload` identificado mediante el discriminante `"command"` (o `"tipo"`).

#### 1. Apertura manual de válvula (`set_valve_manual`):
```json
{
  "command": "set_valve_manual",
  "opening_pct": 65.0,
  "client_seq": 101
}
```

#### 2. Modo y consigna del PID (`set_pid_mode`):
```json
{
  "command": "set_pid_mode",
  "auto": true,
  "setpoint_k": 355.0,
  "client_seq": 102
}
```

#### 3. Sintonía del controlador PID (`set_pid_params`):
Alineado con `core::pid::PidConfig`:
```json
{
  "command": "set_pid_params",
  "kp": 3.0,
  "ti": 10.0,
  "td": 0.5,
  "client_seq": 103
}
```

#### 4. Alimentación del reactor (`set_feed`):
```json
{
  "command": "set_feed",
  "f": 0.06,
  "ca0": 1.0,
  "cb0": 1.0,
  "t0": 305.0,
  "client_seq": 104
}
```

#### 5. Inyección de perturbación (`inject_perturbation`):
```json
{
  "command": "inject_perturbation",
  "kind": {
    "kind": "feed_temp_step",
    "delta_t0_k": 10.0
  },
  "client_seq": 105
}
```
* Variantes de `kind`:
  * `{"kind": "feed_temp_step", "delta_t0_k": 10.0}`: Salto en temperatura de alimentación.
  * `{"kind": "feed_flow_step", "delta_f": 0.01}`: Salto en caudal de alimentación.
  * `{"kind": "feed_conc_step", "delta_ca0": 0.2, "delta_cb0": 0.1}`: Salto en concentración.
  * `{"kind": "jacket_temp_step", "delta_tj0_k": -5.0}`: Salto en temperatura de camisa.

#### 6. Velocidad del reloj simulado (`set_sim_speed`):
```json
{
  "command": "set_sim_speed",
  "speed": "x5"
}
```
* Valores permitidos: `"paused"`, `"x1"`, `"x5"`, `"x10"`, `"x50"`.

#### 7. Rebobinado temporal (`rewind`):
```json
{
  "command": "rewind",
  "target_sim_time_s": 25.0
}
```

#### 8. Aplicación de escenario didáctico (`apply_scenario`):
```json
{
  "command": "apply_scenario",
  "scenario": "arranque",
  "client_seq": 106
}
```
* Variantes de `scenario`: `"arranque"`, `"servo"`, `"regulatorio"`.

---

### 3.5. Operaciones de Reactor Batch (`POST /api/rooms/{id}/batch_op`)

Exclusivo para salas creadas con `reactor_type: "batch"`. Controla la máquina de estados secuencial del lote (`idle` $\to$ `charging` $\to$ `reacting` $\to$ `draining` $\to$ `idle`):

```json
{
  "op": "start_reaction",
  "client_seq": 201
}
```
* `op`: `"charge"`, `"start_reaction"` o `"drain"`.

---

### 3.6. Exportación de Datos (`GET /api/rooms/{id}/export`)

Descarga todo el registro de telemetría de la sala como archivo plano `text/csv`:

```csv
seq_id,epoch,sim_time_s,ca,cb,t_real,t_measured,tj,valve_cmd_pct,pid_sp,stiffness_warning,batch_phase
1,1,0.1,1.0,1.0,300.0,300.02,295.0,0.0,350.0,false,
2,1,0.2,0.99,0.99,300.2,300.19,295.0,15.0,350.0,false,
```

---

### 3.7. Pila de Eventos de Maniobra (`RoomEvent`)

Representa una acción ejecutada en la sala (cambio de modo, cambio PID, perturbación, rebobinado o avance de batch) registrada con orden monótono y tiempo de simulación:

```json
{
  "event_id": 14,
  "sim_time_s": 23.4,
  "user_name": "Docente1",
  "role": "teacher",
  "description": "ajustó Consigna PID a 345.0 K (AUTO)"
}
```
* `event_id`: Identificador entero de 64 bits incremental por sala.
* `sim_time_s`: Tiempo físico del reactor en segundos al momento de la maniobra.
* `user_name`: Nombre del operador o docente que originó el comando.
* `role`: `"teacher"` o `"student"`.
* `description`: Texto explicativo en español de la acción realizada.

