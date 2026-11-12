//! Estado reactivo del cliente web.
//!
//! Capa de estado del cliente: recibe `TelemetryResponse` (tanto del motor local
//! en WASM como del servidor HTTP en red) y gestiona el historial incremental
//! que consumen los gráficos SVG en tiempo real.

use common::protocol::dto::{
    ActiveUserDto, BatchOpRequest, CreateRoomRequest, CreateRoomResponse, JoinRoomRequest,
    JoinRoomResponse, ReactorType, RoomEvent, RoomSnapshot, SimSpeed, TelemetryResponse,
    TelemetrySample,
};
use room::Sala;

/// Máximo de muestras retenidas en memoria WASM (~5 min a 10 Hz o 10 min a 5 Hz).
pub const MAX_HISTORIAL: usize = 3000;

/// Transporte de comunicación con la simulación.
/// Permite ejecutar en modo local dentro de WASM o en modo remoto vía HTTP/REST.
pub enum Transporte {
    Local(Box<Sala>),
    Http { base_url: String, room_id: String },
}

impl Transporte {
    /// Consulta asíncrona de telemetría vía REST contra el servidor HTTP (`crates/server`).
    pub async fn fetch_telemetry_http(
        base_url: &str,
        room_id: &str,
        since_seq: u64,
        client_epoch: u64,
    ) -> Result<TelemetryResponse, String> {
        use common::protocol::FromJson;
        let url = format!(
            "{base_url}/api/rooms/{room_id}/telemetry?since={since_seq}&epoch={client_epoch}"
        );
        let response = gloo_net::http::Request::get(&url)
            .send()
            .await
            .map_err(|e| format!("Error en conexión HTTP: {e}"))?;

        if !response.ok() {
            return Err(format!("Error en respuesta HTTP: {}", response.status()));
        }

        let body = response
            .text()
            .await
            .map_err(|e| format!("Error leyendo respuesta HTTP: {e}"))?;

        let json = common::json::Json::parse(&body)
            .map_err(|e| format!("Error parseando JSON de telemetría: {e:?}"))?;

        TelemetryResponse::from_json(&json)
            .map_err(|e| format!("Error decodificando TelemetryResponse: {e:?}"))
    }

    /// Envío asíncrono de un comando vía POST contra el servidor HTTP.
    pub async fn send_command_http(
        base_url: &str,
        room_id: &str,
        cmd: &common::protocol::dto::CommandPayload,
    ) -> Result<(), String> {
        use common::protocol::ToJson;
        let url = format!("{base_url}/api/rooms/{room_id}/command");
        let body = cmd.to_json().to_string();

        let response = gloo_net::http::Request::post(&url)
            .header("Content-Type", "application/json")
            .body(body)
            .map_err(|e| format!("Error serializando comando HTTP: {e}"))?
            .send()
            .await
            .map_err(|e| format!("Error enviando comando HTTP: {e}"))?;

        if response.ok() {
            Ok(())
        } else {
            Err(format!(
                "Error en respuesta de comando: {}",
                response.status()
            ))
        }
    }

    /// Creacion de sala - POST /api/rooms.
    pub async fn create_room_http(
        base_url: &str,
        req: &CreateRoomRequest,
    ) -> Result<CreateRoomResponse, String> {
        use common::protocol::{FromJson, ToJson};
        let url = format!("{base_url}/api/rooms");
        let body = req.to_json().to_string();

        let response = gloo_net::http::Request::post(&url)
            .header("Content-Type", "application/json")
            .body(body)
            .map_err(|e| format!("Error en solicitud de creación de sala: {e}"))?
            .send()
            .await
            .map_err(|e| format!("Error en conexión al crear sala: {e}"))?;

        if !response.ok() {
            return Err(format!(
                "Error en respuesta al crear sala: {}",
                response.status()
            ));
        }

        let body_text = response
            .text()
            .await
            .map_err(|e| format!("Error leyendo respuesta al crear sala: {e}"))?;

        let json = common::json::Json::parse(&body_text)
            .map_err(|e| format!("Error parseando JSON de creacion de sala: {e:?}"))?;

        CreateRoomResponse::from_json(&json)
            .map_err(|e| format!("Error decodificando CreateRoomResponse: {e:?}"))
    }

    /// Ingreso a sala - POST /api/rooms/{room_id}/join.
    pub async fn join_room_http(
        base_url: &str,
        room_id: &str,
        req: &JoinRoomRequest,
    ) -> Result<JoinRoomResponse, String> {
        use common::protocol::{FromJson, ToJson};
        let url = format!("{base_url}/api/rooms/{room_id}/join");
        let body = req.to_json().to_string();

        let response = gloo_net::http::Request::post(&url)
            .header("Content-Type", "application/json")
            .body(body)
            .map_err(|e| format!("Error solicitud de unión: {e}"))?
            .send()
            .await
            .map_err(|e| format!("Error conectando para unirse a sala: {e}"))?;

        if !response.ok() {
            return Err(format!(
                "Error en respuesta al unirse: {}",
                response.status()
            ));
        }

        let body_text = response
            .text()
            .await
            .map_err(|e| format!("Error leyendo respuesta de unión: {e}"))?;

        let json = common::json::Json::parse(&body_text)
            .map_err(|e| format!("Error parseando JSON de unión: {e:?}"))?;

        JoinRoomResponse::from_json(&json)
            .map_err(|e| format!("Error decodificando JoinRoomResponse: {e:?}"))
    }

    /// Envio de operación batch - POST /api/rooms/{room_id}/batch_op.
    pub async fn send_batch_op_http(
        base_url: &str,
        room_id: &str,
        req: &BatchOpRequest,
    ) -> Result<(), String> {
        use common::protocol::ToJson;
        let url = format!("{base_url}/api/rooms/{room_id}/batch_op");
        let body = req.to_json().to_string();

        let response = gloo_net::http::Request::post(&url)
            .header("Content-Type", "application/json")
            .body(body)
            .map_err(|e| format!("Error operación batch: {e}"))?
            .send()
            .await
            .map_err(|e| format!("Error enviando operación batch: {e}"))?;

        if response.ok() {
            Ok(())
        } else {
            Err(format!(
                "Error en respuesta de operación batch: {}",
                response.status()
            ))
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EstadoCliente {
    pub room_id: String,
    pub reactor: ReactorType,
    pub epoch: u64,
    pub ultimo_seq: u64,
    pub speed: SimSpeed,
    pub historial: Vec<TelemetrySample>,
    pub snapshot: Option<RoomSnapshot>,
    pub usuarios: Vec<ActiveUserDto>,
    pub eventos: Vec<RoomEvent>,
}

impl EstadoCliente {
    /// Inicializa el estado para una sala y tipo de reactor dados.
    #[must_use]
    pub fn nuevo(room_id: String, reactor: ReactorType) -> Self {
        Self {
            room_id,
            reactor,
            epoch: 1,
            ultimo_seq: 0,
            speed: SimSpeed::X1,
            historial: Vec::with_capacity(MAX_HISTORIAL),
            snapshot: None,
            usuarios: Vec::new(),
            eventos: Vec::new(),
        }
    }

    /// Sincroniza el estado local a partir de una foto completa de la sala.
    pub fn aplicar_snapshot(&mut self, snap: RoomSnapshot) {
        self.ultimo_seq = self.ultimo_seq.max(snap.latest_seq_id);
        self.usuarios = snap.active_users.clone();
        if !snap.recent_events.is_empty() {
            self.eventos = snap.recent_events.clone();
        }
        self.snapshot = Some(snap);
    }

    /// Integra una respuesta de polling incremental al estado local.
    pub fn aplicar_respuesta(&mut self, resp: TelemetryResponse) {
        // 1. Cambio de época (rebobinado): descartamos la línea temporal abandonada.
        if resp.epoch != self.epoch {
            match resp.rewound_to_sim_time_s {
                Some(t) => self.historial.retain(|s| s.sim_time_s <= t),
                None => self.historial.clear(),
            }
            self.epoch = resp.epoch;
        }

        // 2. Desfase: el servidor adjunta un snapshot completo para resincronizar.
        if let Some(snap) = resp.snapshot {
            self.aplicar_snapshot(snap);
        }

        // 3. Muestras nuevas, descartando duplicados (seq_id ya visto).
        for s in resp.samples {
            if s.seq_id > self.ultimo_seq {
                self.ultimo_seq = s.seq_id;
                self.historial.push(s);
            }
        }

        // 4. Cota de memoria: drain elimina el tramo viejo en una sola operación continua.
        if self.historial.len() > MAX_HISTORIAL {
            let sobrante = self.historial.len() - MAX_HISTORIAL;
            self.historial.drain(..sobrante);
        }

        self.speed = resp.speed;
        self.usuarios = resp.active_users;
        if !resp.recent_events.is_empty() {
            self.eventos = resp.recent_events;
        }
    }

    /// Retorna una referencia a la última muestra registrada, si existe.
    #[must_use]
    pub fn ultima_muestra(&self) -> Option<&TelemetrySample> {
        self.historial.last()
    }
}

/// Sesión local integrada que vincula el motor físico (`Sala`) con el gestor reactivo (`EstadoCliente`).
pub struct SesionLocal {
    pub sala: Sala,
    pub estado: EstadoCliente,
}

impl SesionLocal {
    /// Crea una nueva sesión local para el reactor e inicializa su primer snapshot y muestra.
    #[must_use]
    pub fn nueva(room_id: String, reactor: ReactorType, seed: u64) -> Self {
        let sala = Sala::new(
            room_id.clone(),
            common::protocol::dto::CreateRoomRequest {
                reactor_type: reactor,
                seed,
            },
        );
        let snap = sala.snapshot();
        let mut estado = EstadoCliente::nuevo(room_id, reactor);
        estado.historial.push(snap.latest_sample.clone());
        estado.snapshot = Some(snap);
        Self { sala, estado }
    }

    /// Avanza `ticks` pasos del reloj de la sala y sincroniza las muestras con `EstadoCliente`.
    pub fn avanzar(&mut self, ticks: usize) {
        for _ in 0..ticks {
            let _ = self.sala.tick();
        }
        let resp = self
            .sala
            .telemetry_since(self.estado.ultimo_seq, self.estado.epoch);
        self.estado.aplicar_respuesta(resp);
    }

    /// Aplica un comando de operador a la sala y refresca el snapshot.
    pub fn comando(&mut self, cmd: common::protocol::dto::CommandPayload) -> Result<(), String> {
        self.sala.apply_command(None, cmd)?;
        self.estado.aplicar_snapshot(self.sala.snapshot());
        Ok(())
    }

    /// Ejecuta una operación de lote (Batch) y refresca el snapshot.
    pub fn operar_lote(
        &mut self,
        op: common::protocol::dto::BatchOpDto,
    ) -> Result<common::protocol::dto::BatchPhaseDto, String> {
        let phase = self.sala.apply_batch_op(
            None,
            common::protocol::dto::BatchOpRequest { op, client_seq: 1 },
        )?;
        self.estado.aplicar_snapshot(self.sala.snapshot());
        Ok(phase)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn muestra(seq_id: u64, epoch: u64, t: f64) -> TelemetrySample {
        TelemetrySample {
            seq_id,
            epoch,
            sim_time_s: t,
            ca: 1.0,
            cb: 1.0,
            t_real: 350.0,
            t_measured: 350.0,
            tj: 295.0,
            valve_cmd_pct: 50.0,
            pid_sp: 350.0,
            stiffness_warning: false,
            batch_phase: None,
            axial_ca: None,
            axial_t: None,
        }
    }

    fn respuesta(
        epoch: u64,
        rewound: Option<f64>,
        samples: Vec<TelemetrySample>,
    ) -> TelemetryResponse {
        TelemetryResponse {
            epoch,
            speed: SimSpeed::X1,
            rewound_to_sim_time_s: rewound,
            samples,
            snapshot: None,
            active_users: Vec::new(),
            recent_events: Vec::new(),
        }
    }

    fn estado() -> EstadoCliente {
        EstadoCliente::nuevo("sala-1".to_string(), ReactorType::Cstr)
    }

    #[test]
    fn test_acumula_muestras_incrementales() {
        let mut e = estado();
        e.aplicar_respuesta(respuesta(
            1,
            None,
            vec![muestra(1, 1, 0.1), muestra(2, 1, 0.2)],
        ));
        e.aplicar_respuesta(respuesta(1, None, vec![muestra(3, 1, 0.3)]));
        assert_eq!(e.historial.len(), 3);
        assert_eq!(e.ultimo_seq, 3);
        assert_eq!(e.ultima_muestra().map(|s| s.seq_id), Some(3));
    }

    #[test]
    fn test_descarta_duplicados() {
        let mut e = estado();
        e.aplicar_respuesta(respuesta(
            1,
            None,
            vec![muestra(1, 1, 0.1), muestra(2, 1, 0.2)],
        ));
        e.aplicar_respuesta(respuesta(
            1,
            None,
            vec![muestra(2, 1, 0.2), muestra(3, 1, 0.3)],
        ));
        assert_eq!(e.historial.len(), 3);
    }

    #[test]
    fn test_rebobinado_recorta_historial_y_actualiza_epoca() {
        let mut e = estado();
        let iniciales = (1..=5).map(|i| muestra(i, 1, i as f64)).collect();
        e.aplicar_respuesta(respuesta(1, None, iniciales));

        e.aplicar_respuesta(respuesta(2, Some(2.0), vec![muestra(6, 2, 2.5)]));
        assert_eq!(e.epoch, 2);
        let tiempos: Vec<f64> = e.historial.iter().map(|s| s.sim_time_s).collect();
        assert_eq!(tiempos, vec![1.0, 2.0, 2.5]);
    }

    #[test]
    fn test_historial_acotado_a_max() {
        let mut e = estado();
        let lote = (1..=(MAX_HISTORIAL as u64 + 50))
            .map(|i| muestra(i, 1, i as f64 * 0.1))
            .collect();
        e.aplicar_respuesta(respuesta(1, None, lote));
        assert_eq!(e.historial.len(), MAX_HISTORIAL);
        assert_eq!(e.historial[0].seq_id, 51);
    }

    #[test]
    fn test_resincronizacion_por_snapshot_desfase() {
        let mut e = estado();
        let snap = RoomSnapshot {
            room_id: "sala-1".to_string(),
            reactor_type: ReactorType::Cstr,
            batch_phase: None,
            epoch: 1,
            latest_seq_id: 150,
            sim_time_s: 15.0,
            speed: SimSpeed::X5,
            pid_auto: true,
            pid_sp_k: 320.0,
            kp: 2.0,
            ti: 50.0,
            td: 0.0,
            f: 0.01,
            ca0: 2000.0,
            cb0: 2000.0,
            t0: 300.0,
            tj0: 290.0,
            latest_sample: muestra(150, 1, 15.0),
            active_users: Vec::new(),
            recent_events: Vec::new(),
        };

        let mut resp = respuesta(1, None, vec![muestra(151, 1, 15.1)]);
        resp.snapshot = Some(snap);
        e.aplicar_respuesta(resp);

        assert_eq!(e.ultimo_seq, 151);
        assert!(e.snapshot.is_some());
        assert_eq!(e.speed, SimSpeed::X1);
    }

    #[test]
    fn test_sesion_local_avanzar_sin_duplicados() {
        let mut sesion = SesionLocal::nueva("A1B2".to_string(), ReactorType::Cstr, 42);
        sesion.avanzar(2);
        assert_eq!(sesion.estado.ultimo_seq, 2);
        assert_eq!(sesion.estado.historial.len(), 3); // muestra inicial (seq 0) + 2 ticks
        sesion.avanzar(3);
        assert_eq!(sesion.estado.ultimo_seq, 5);
        assert_eq!(sesion.estado.historial.len(), 6);
    }

    #[test]
    fn test_sincronizacion_eventos_telemetria_y_snapshot() {
        let mut e = estado();
        assert!(e.eventos.is_empty());

        let event = RoomEvent {
            event_id: 1,
            sim_time_s: 1.0,
            user_name: "Docente".to_string(),
            role: common::protocol::dto::Role::Teacher,
            description: "activó PID AUTO".to_string(),
        };

        let mut resp = respuesta(1, None, vec![muestra(1, 1, 0.1)]);
        resp.recent_events = vec![event];
        e.aplicar_respuesta(resp);

        assert_eq!(e.eventos.len(), 1);
        assert_eq!(e.eventos[0].event_id, 1);
        assert_eq!(e.eventos[0].description, "activó PID AUTO");
    }
}
