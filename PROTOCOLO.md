# Protocolo de Comunicación Web - PipeSplash

## 1. Reglas Generales de Comunicación

1. **Orden Determinista:** El servidor (actor de sala) procesa los mensajes de los clientes de forma secuencial en orden de llegada (FIFO).
2. **Resolución de Conflictos:** Si dos comandos modifican el mismo parámetro, prevalece el último recibido por el actor.
3. **Número de Secuencia (`seq`):** Cada cliente incluye un entero correlativo incremental (`seq: 1, 2, 3...`) en los comandos que modifican parámetros. El servidor hace eco de este número en `parametro_cambiado`, permitiendo al cliente emisor descartar ecos viejos y evitar el parpadeo de los controles (*flickering*).
4. **Resistencia a Errores:** Si un cliente envía un mensaje con JSON malformado, tipo desconocido o campos fuera de rango, el servidor responde con un mensaje de `"tipo": "error"` dirigido únicamente a ese cliente emisor, sin interrumpir la simulación ni desconectar al resto de los usuarios.

---

## 2. Mensajes del Cliente hacia el Servidor (`ClientMsg`)

### 2.1. `unirse`
Solicita el ingreso a una sala de simulación específica identificando al usuario por su nombre.

```json
{
  "tipo": "unirse",
  "sala": "sala-101",
  "nombre": "Usuario1"
}
```

* **Respuesta del servidor:** Envía un `snapshot` inicial con el estado completo de la sala y la lista actualizada de usuarios conectados.

---

### 2.2. `fijar_parametro`
Aplica un nuevo valor a una variable editable del reactor o del controlador.

```json
{
  "tipo": "fijar_parametro",
  "nombre": "kp",
  "valor": 2.5,
  "seq": 12
}
```

* **Parámetros válidos:**
  * `kp`: Ganancia proporcional del PID $[-1000.0, 1000.0]$.
  * `ti`: Tiempo integral en segundos $[0.1, 10000.0]$.
  * `td`: Tiempo derivativo en segundos $[0.0, 1000.0]$.
  * `consigna`: Temperatura objetivo del reactor en Kelvin $[290.0, 420.0]$.
  * `apertura`: Apertura manual de la válvula de refrigerante en porcentaje $[0.0, 100.0]$.
  * `caudal`: Caudal de alimentación al reactor $F$ en $\text{m}^3/\text{s}$ $[0.0001, 0.1]$.
* **Efecto:** Si el valor es válido, el actor actualiza el reactor y difunde un `parametro_cambiado` a todos los clientes. Si está fuera de rango, responde con `error`.

---

### 2.3. `modo`
Conmuta el lazo de control entre manual y automático (PID) aplicando transferencia suave (*bumpless transfer* sin saltos en la apertura de la válvula).

```json
{
  "tipo": "modo",
  "automatico": true
}
```

* `automatico: true`: El PID modula la válvula para mantener la consigna.
* `automatico: false`: El operador modula directamente la apertura manual.

---

### 2.4. `perturbar`
Inyecta una perturbación predefinida en las condiciones de contorno para evaluar la estabilidad del lazo de control.

```json
{
  "tipo": "perturbar",
  "nombre": "T0_minus_10"
}
```

* **Perturbaciones estándar:**
  * `"T0_minus_10"`: Salto de escalón reduciendo la temperatura de entrada en $10\text{ K}$ ($T_0 = 290\text{ K}$).
  * `"T0_plus_10"`: Salto de escalón aumentando la temperatura de entrada en $10\text{ K}$ ($T_0 = 310\text{ K}$).
  * `"F_plus_20"`: Aumento del caudal de entrada en un $20\%$.
  * `"CA0_plus_10"`: Aumento de la concentración de alimentación en un $10\%$.

---

### 2.5. `reloj`
Modifica el flujo del tiempo de la simulación en el servidor.

* **Pausar:**
  ```json
  {
    "tipo": "reloj",
    "accion": {
      "tipo": "pausar"
    }
  }
  ```
* **Reanudar:**
  ```json
  {
    "tipo": "reloj",
    "accion": {
      "tipo": "reanudar"
    }
  }
  ```
* **Cambiar factor de aceleración:**
  ```json
  {
    "tipo": "reloj",
    "accion": {
      "tipo": "factor",
      "valor": 10.0
    }
  }
  ```
  * Factores permitidos: `1.0` ($\times 1$), `5.0` ($\times 5$), `10.0` ($\times 10$), `50.0` ($\times 50$).

---

## 3. Mensajes del Servidor hacia los Clientes (`ServerMsg`)

### 3.1. `snapshot`
Enviado individualmente a un cliente apenas se une a la sala o cuando necesita resincronizarse tras una desconexión.

```json
{
  "tipo": "snapshot",
  "estado": {
    "t_sim": 125.4,
    "modo_automatico": true,
    "factor_reloj": 1.0,
    "en_pausa": false,
    "consigna": 350.0,
    "temp_real": 349.85,
    "temp_medida": 350.12,
    "ca": 476.3,
    "apertura_valvula": 52.4
  },
  "usuarios": ["Tomas", "Thiago", "Marcos", "Nehuen"]
}
```

---

### 3.2. `telemetria`
Transmitido periódicamente por broadcast a todos los clientes (hasta 10 mensajes por segundo en tiempo real).

```json
{
  "tipo": "telemetria",
  "t_sim": 126.0,
  "temp_real": 350.02,
  "temp_medida": 349.95,
  "ca": 475.9,
  "salida_pid": 53.1,
  "consigna": 350.0
}
```

---

### 3.3. `parametro_cambiado`
Difundido a todos los clientes cuando un parámetro cambia (sirve de confirmación para el emisor y de notificación para los demás usuarios).

```json
{
  "tipo": "parametro_cambiado",
  "nombre": "kp",
  "valor": 2.5,
  "autor": "Tomas",
  "seq": 12
}
```

---

### 3.4. `error`
Enviado de forma privada al emisor si un comando no pudo ejecutarse.

```json
{
  "tipo": "error",
  "motivo": "El valor 150.0 para 'apertura' excede el rango permitido [0.0, 100.0]"
}
```