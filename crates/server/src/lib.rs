pub mod http;

use std::collections::HashMap;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use common::json::Json;
use common::protocol::dto::{
    BatchOpRequest, CommandPayload, CreateRoomRequest, CreateRoomResponse, GuestAccessPolicy,
    JoinRoomRequest, ReactorType, RoomInfoResponse,
};
use common::protocol::{FromJson, ToJson};
use room::Sala;

use crate::http::{HttpMethod, HttpParseError, HttpRequest, HttpResponse};

pub type SharedRooms = Arc<Mutex<HashMap<String, Sala>>>;

const HEALTH_PATH: &str = "/health";
const ROOMS_PATH: &str = "/api/rooms";
const ROOMS_PREFIX: &str = "/api/rooms/";
const STATUS_OK_JSON: &str = r#"{"status":"ok"}"#;
const USER_PRESENCE_TIMEOUT_TICKS: u64 = 100;

static ROOM_COUNTER: AtomicU64 = AtomicU64::new(1);

#[must_use]
pub fn new_shared_rooms() -> SharedRooms {
    let mut map = HashMap::new();
    let default_room = Sala::new(
        "A1B2".to_string(),
        CreateRoomRequest {
            reactor_type: ReactorType::Cstr,
            seed: 42,
            guest_policy: GuestAccessPolicy::EditorOrViewer,
        },
    );
    map.insert("A1B2".to_string(), default_room);
    Arc::new(Mutex::new(map))
}

fn generate_room_code(seed: u64) -> String {
    let seq = ROOM_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mix = (seed.wrapping_mul(1103515245).wrapping_add(12345) ^ (seq * 997)) % 9000 + 1000;
    format!("RX-{mix}")
}

pub fn spawn_clock_thread(rooms: SharedRooms) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let interval = Duration::from_millis(100);
        loop {
            thread::sleep(interval);
            if let Ok(mut guard) = rooms.lock() {
                for sala in guard.values_mut() {
                    let _ = sala.tick();
                    let _ = sala.advance_presence_clock(USER_PRESENCE_TIMEOUT_TICKS);
                }
            }
        }
    })
}

pub fn run_server(bind_addr: &str) -> std::io::Result<()> {
    let listener = TcpListener::bind(bind_addr)?;
    let rooms = new_shared_rooms();
    let _clock = spawn_clock_thread(Arc::clone(&rooms));

    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                let rooms_clone = Arc::clone(&rooms);
                thread::spawn(move || {
                    handle_client_connection(stream, &rooms_clone);
                });
            }
            Err(_) => continue,
        }
    }
    Ok(())
}

pub fn handle_client_connection(mut stream: TcpStream, rooms: &SharedRooms) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let response = match HttpRequest::read_from(&mut stream) {
        Ok(req) => route_request(&req, rooms),
        Err(HttpParseError::EmptyConnection) => return,
        Err(err) => HttpResponse::bad_request(&err.to_string()),
    };

    let _ = response.write_to(&mut stream);
}

#[must_use]
pub fn route_request(req: &HttpRequest, rooms: &SharedRooms) -> HttpResponse {
    if req.method == HttpMethod::Options {
        return HttpResponse::no_content();
    }

    let path = req.path.trim_end_matches('/');

    if path == HEALTH_PATH {
        if req.method != HttpMethod::Get {
            return HttpResponse::method_not_allowed("Se esperaba GET en /health");
        }
        return HttpResponse::ok_json(STATUS_OK_JSON.to_string());
    }

    if path == ROOMS_PATH {
        if req.method != HttpMethod::Post {
            return HttpResponse::method_not_allowed("Se esperaba POST en /api/rooms");
        }
        return handle_create_room(req, rooms);
    }

    if let Some(rest) = path.strip_prefix(ROOMS_PREFIX) {
        let mut segments = rest.split('/');
        let Some(raw_room_id) = segments.next() else {
            return HttpResponse::not_found("Falta el identificador de sala");
        };
        if raw_room_id.is_empty() {
            return HttpResponse::not_found("Identificador de sala vacío");
        }
        let room_id = raw_room_id.to_uppercase();
        let action = segments.next().unwrap_or("");

        if segments.next().is_some() {
            return HttpResponse::not_found("Ruta de sala no reconocida");
        }

        return match (req.method, action) {
            (HttpMethod::Get, "" | "info") => handle_get_room_info(&room_id, rooms),
            (HttpMethod::Post, "join") => handle_join_room(&room_id, req, rooms),
            (HttpMethod::Post, "leave") => handle_leave_room(&room_id, req, rooms),
            (HttpMethod::Get, "telemetry") => handle_get_telemetry(&room_id, req, rooms),
            (HttpMethod::Post, "command") => handle_post_command(&room_id, req, rooms),
            (HttpMethod::Post, "batch_op") => handle_post_batch_op(&room_id, req, rooms),
            (HttpMethod::Get, "export") => handle_get_export(&room_id, rooms),
            (
                _,
                "" | "info" | "join" | "leave" | "telemetry" | "command" | "batch_op" | "export",
            ) => HttpResponse::method_not_allowed("Método HTTP no válido para este endpoint"),
            _ => HttpResponse::not_found(&format!("Endpoint desconocido: {}", req.path)),
        };
    }

    HttpResponse::not_found(&format!("Ruta no encontrada: {}", req.path))
}

fn handle_create_room(req: &HttpRequest, rooms: &SharedRooms) -> HttpResponse {
    let json = match Json::parse(&req.body) {
        Ok(j) => j,
        Err(e) => return HttpResponse::bad_request(&format!("JSON inválido: {e}")),
    };
    let create_req = match CreateRoomRequest::from_json(&json) {
        Ok(r) => r,
        Err(e) => return HttpResponse::bad_request(&format!("CreateRoomRequest inválido: {e:?}")),
    };

    let Ok(mut guard) = rooms.lock() else {
        return HttpResponse::bad_request("Error interno de bloqueo de salas");
    };

    let mut room_id = generate_room_code(create_req.seed);
    while guard.contains_key(&room_id) {
        room_id = generate_room_code(create_req.seed.wrapping_add(1));
    }

    let sala = Sala::new(room_id.clone(), create_req);
    let creator_token = Some(sala.creator_token.clone());
    guard.insert(room_id.clone(), sala);

    let resp = CreateRoomResponse {
        room_id,
        creator_token,
    };
    HttpResponse::created_json(resp.to_json().to_string())
}

fn handle_get_room_info(room_id: &str, rooms: &SharedRooms) -> HttpResponse {
    let Ok(guard) = rooms.lock() else {
        return HttpResponse::bad_request("Error interno de bloqueo de salas");
    };

    let Some(sala) = guard.get(room_id) else {
        return HttpResponse::not_found(&format!("La sala '{room_id}' no existe"));
    };

    let info = RoomInfoResponse {
        room_id: sala.room_id.clone(),
        reactor_type: sala.reactor_type,
        guest_policy: sala.guest_policy,
    };
    HttpResponse::ok_json(info.to_json().to_string())
}

fn command_error_response(msg: &str) -> HttpResponse {
    if let Some(detail) = msg.strip_prefix("FORBIDDEN:") {
        HttpResponse::forbidden(detail.trim())
    } else {
        HttpResponse::bad_request(msg)
    }
}

fn handle_join_room(room_id: &str, req: &HttpRequest, rooms: &SharedRooms) -> HttpResponse {
    let json = match Json::parse(&req.body) {
        Ok(j) => j,
        Err(e) => return HttpResponse::bad_request(&format!("JSON inválido: {e}")),
    };
    let join_req = match JoinRoomRequest::from_json(&json) {
        Ok(r) => r,
        Err(e) => return HttpResponse::bad_request(&format!("JoinRoomRequest inválido: {e:?}")),
    };

    let Ok(mut guard) = rooms.lock() else {
        return HttpResponse::bad_request("Error interno de bloqueo de salas");
    };

    let Some(sala) = guard.get_mut(room_id) else {
        return HttpResponse::not_found(&format!("La sala '{room_id}' no existe"));
    };

    let join_resp = sala.join(join_req);
    HttpResponse::ok_json(join_resp.to_json().to_string())
}

fn handle_leave_room(room_id: &str, req: &HttpRequest, rooms: &SharedRooms) -> HttpResponse {
    let parsed_json = if req.body.trim().is_empty() {
        Json::Null
    } else {
        Json::parse(&req.body).unwrap_or(Json::Null)
    };

    let Some(user_name) = extract_user_name(req, &parsed_json) else {
        return HttpResponse::bad_request("Falta el nombre de usuario para salir de la sala");
    };

    let Ok(mut guard) = rooms.lock() else {
        return HttpResponse::bad_request("Error interno de bloqueo de salas");
    };

    let Some(sala) = guard.get_mut(room_id) else {
        return HttpResponse::not_found(&format!("La sala '{room_id}' no existe"));
    };

    let _ = sala.leave(&user_name);
    HttpResponse::ok_json(STATUS_OK_JSON.to_string())
}

fn handle_get_telemetry(room_id: &str, req: &HttpRequest, rooms: &SharedRooms) -> HttpResponse {
    let since_seq = req
        .query_param("since")
        .or_else(|| req.query_param("since_seq"))
        .unwrap_or("0")
        .parse::<u64>()
        .ok();

    let Some(since) = since_seq else {
        return HttpResponse::bad_request("El parámetro 'since' debe ser un entero u64");
    };

    let Ok(mut guard) = rooms.lock() else {
        return HttpResponse::bad_request("Error interno de bloqueo de salas");
    };

    let Some(sala) = guard.get_mut(room_id) else {
        return HttpResponse::not_found(&format!("La sala '{room_id}' no existe"));
    };

    if let Some(user_name) = extract_user_name(req, &Json::Null) {
        sala.touch_user(&user_name);
    }

    let current_epoch = sala.log.current_epoch();
    let client_epoch = match req.query_param("epoch") {
        Some(ep_str) => match ep_str.parse::<u64>() {
            Ok(ep) => ep,
            Err(_) => {
                return HttpResponse::bad_request("El parámetro 'epoch' debe ser un entero u64");
            }
        },
        None => current_epoch,
    };

    let telemetry = sala.telemetry_since(since, client_epoch);
    HttpResponse::ok_json(telemetry.to_json().to_string())
}

fn handle_post_command(room_id: &str, req: &HttpRequest, rooms: &SharedRooms) -> HttpResponse {
    let json = match Json::parse(&req.body) {
        Ok(j) => j,
        Err(e) => return HttpResponse::bad_request(&format!("JSON inválido: {e}")),
    };
    let cmd = match CommandPayload::from_json(&json) {
        Ok(c) => c,
        Err(e) => return HttpResponse::bad_request(&format!("Comando inválido: {e:?}")),
    };

    let user_name = extract_user_name(req, &json);

    let Ok(mut guard) = rooms.lock() else {
        return HttpResponse::bad_request("Error interno de bloqueo de salas");
    };

    let Some(sala) = guard.get_mut(room_id) else {
        return HttpResponse::not_found(&format!("La sala '{room_id}' no existe"));
    };

    match sala.apply_command(user_name.as_deref(), cmd) {
        Ok(()) => HttpResponse::ok_json(STATUS_OK_JSON.to_string()),
        Err(msg) => command_error_response(&msg),
    }
}

fn handle_post_batch_op(room_id: &str, req: &HttpRequest, rooms: &SharedRooms) -> HttpResponse {
    let json = match Json::parse(&req.body) {
        Ok(j) => j,
        Err(e) => return HttpResponse::bad_request(&format!("JSON inválido: {e}")),
    };
    let batch_req = match BatchOpRequest::from_json(&json) {
        Ok(b) => b,
        Err(e) => return HttpResponse::bad_request(&format!("BatchOpRequest inválido: {e:?}")),
    };

    let user_name = extract_user_name(req, &json);

    let Ok(mut guard) = rooms.lock() else {
        return HttpResponse::bad_request("Error interno de bloqueo de salas");
    };

    let Some(sala) = guard.get_mut(room_id) else {
        return HttpResponse::not_found(&format!("La sala '{room_id}' no existe"));
    };

    match sala.apply_batch_op(user_name.as_deref(), batch_req) {
        Ok(new_phase) => {
            let body = Json::Obj(vec![
                ("status".to_string(), Json::string("ok")),
                ("batch_phase".to_string(), new_phase.to_json()),
            ]);
            HttpResponse::ok_json(body.to_string())
        }
        Err(msg) => command_error_response(&msg),
    }
}

fn handle_get_export(room_id: &str, rooms: &SharedRooms) -> HttpResponse {
    let Ok(guard) = rooms.lock() else {
        return HttpResponse::bad_request("Error interno de bloqueo de salas");
    };

    let Some(sala) = guard.get(room_id) else {
        return HttpResponse::not_found(&format!("La sala '{room_id}' no existe"));
    };

    HttpResponse::ok_csv(sala.export_csv())
}

fn extract_user_name(req: &HttpRequest, json: &Json) -> Option<String> {
    if let Some(u) = req.query_param("user")
        && !u.trim().is_empty()
    {
        return Some(u.trim().to_string());
    }
    if let Some(u) = req.header("x-user-name")
        && !u.trim().is_empty()
    {
        return Some(u.trim().to_string());
    }
    if let Json::Obj(fields) = json {
        for (k, v) in fields {
            if k == "user_name"
                && let Json::Str(s) = v
                && !s.trim().is_empty()
            {
                return Some(s.trim().to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::protocol::dto::{JoinRoomResponse, TelemetryResponse};
    use std::io::Cursor;

    fn parse_raw_req(raw: &str) -> HttpRequest {
        let mut cursor = Cursor::new(raw.as_bytes());
        HttpRequest::read_from(&mut cursor).expect("Request de prueba válido")
    }

    #[test]
    fn test_full_rest_lifecycle_create_join_command_telemetry_export() {
        let rooms = new_shared_rooms();

        let create_body = r#"{"reactor_type":"cstr","seed":99}"#;
        let create_req = parse_raw_req(&format!(
            "POST /api/rooms HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            create_body.len(),
            create_body
        ));
        let create_resp = route_request(&create_req, &rooms);
        assert_eq!(create_resp.status_code, 201);
        assert_eq!(create_resp.reason_phrase, "Created");
        let created_json = Json::parse(&create_resp.body).expect("JSON válido");
        let created = CreateRoomResponse::from_json(&created_json).expect("CreateRoomResponse");
        assert!(created.room_id.starts_with("RX-"));

        let join_body = r#"{"user_name":"Docente FIUBA","role":"teacher"}"#;
        let join_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/join HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            join_body.len(),
            join_body
        ));
        let join_resp = route_request(&join_req, &rooms);
        assert_eq!(join_resp.status_code, 200);
        let join_dto =
            JoinRoomResponse::from_json(&Json::parse(&join_resp.body).expect("JSON")).expect("DTO");
        assert_eq!(join_dto.snapshot.active_users.len(), 1);
        assert_eq!(join_dto.snapshot.active_users[0].user_name, "Docente FIUBA");

        {
            let mut guard = rooms.lock().expect("lock");
            let sala = guard.get_mut(&created.room_id).expect("sala existe");
            let _ = sala.tick();
            let _ = sala.tick();
        }

        let cmd_body =
            r#"{"command":"set_pid_mode","auto":true,"setpoint_k":345.0,"client_seq":1}"#;
        let cmd_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/command?user=Docente%20FIUBA HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            cmd_body.len(),
            cmd_body
        ));
        let cmd_resp = route_request(&cmd_req, &rooms);
        assert_eq!(cmd_resp.status_code, 200);

        let tel_req = parse_raw_req(&format!(
            "GET /api/rooms/{}/telemetry?since=0&epoch=1 HTTP/1.1\r\n\r\n",
            created.room_id
        ));
        let tel_resp = route_request(&tel_req, &rooms);
        assert_eq!(tel_resp.status_code, 200);
        let tel_dto =
            TelemetryResponse::from_json(&Json::parse(&tel_resp.body).expect("JSON")).expect("DTO");
        assert_eq!(tel_dto.samples.len(), 2);
        assert_eq!(
            tel_dto.active_users[0].last_control.as_deref(),
            Some("SetPidMode")
        );

        let exp_req = parse_raw_req(&format!(
            "GET /api/rooms/{}/export HTTP/1.1\r\n\r\n",
            created.room_id
        ));
        let exp_resp = route_request(&exp_req, &rooms);
        assert_eq!(exp_resp.status_code, 200);
        assert_eq!(exp_resp.content_type, "text/csv; charset=utf-8");
        assert!(exp_resp.body.starts_with("seq_id,epoch,sim_time_s,"));
    }

    #[test]
    fn test_error_handling_400_and_404_without_panic() {
        let rooms = new_shared_rooms();

        let not_found_req =
            parse_raw_req("GET /api/rooms/NO-EXISTE/telemetry?since=0 HTTP/1.1\r\n\r\n");
        let resp_404 = route_request(&not_found_req, &rooms);
        assert_eq!(resp_404.status_code, 404);

        let bad_cmd = r#"{"command":"set_valve_manual","opening_pct":150.0,"client_seq":1}"#;
        let bad_req = parse_raw_req(&format!(
            "POST /api/rooms/A1B2/command HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            bad_cmd.len(),
            bad_cmd
        ));
        let resp_400 = route_request(&bad_req, &rooms);
        assert_eq!(resp_400.status_code, 400);
    }

    #[test]
    fn test_health_endpoint_and_cors_preflight() {
        let rooms = new_shared_rooms();

        let health_req = parse_raw_req("GET /health HTTP/1.1\r\nHost: localhost:3000\r\n\r\n");
        let health_resp = route_request(&health_req, &rooms);
        assert_eq!(health_resp.status_code, 200);
        assert_eq!(health_resp.body, STATUS_OK_JSON);

        let health_post_req = parse_raw_req("POST /health HTTP/1.1\r\nContent-Length: 0\r\n\r\n");
        let health_post_resp = route_request(&health_post_req, &rooms);
        assert_eq!(health_post_resp.status_code, 405);

        let preflight_req = parse_raw_req(
            "OPTIONS /api/rooms HTTP/1.1\r\n\
             Origin: https://frontend.midominio.com\r\n\
             Access-Control-Request-Method: POST\r\n\
             Access-Control-Request-Headers: Content-Type, X-User-Name\r\n\r\n",
        );
        let preflight_resp = route_request(&preflight_req, &rooms);
        assert_eq!(preflight_resp.status_code, 204);
        let wire = String::from_utf8(preflight_resp.to_bytes()).expect("UTF-8 válido");
        assert!(wire.contains("Access-Control-Allow-Origin: *\r\n"));
        assert!(wire.contains("Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n"));
        assert!(wire.contains("Access-Control-Allow-Headers: Content-Type, X-User-Name\r\n"));
    }

    #[test]
    fn test_online_room_syncs_pid_and_feed_controls_across_clients() {
        let rooms = new_shared_rooms();

        let create_body = r#"{"reactor_type":"cstr","seed":42}"#;
        let create_req = parse_raw_req(&format!(
            "POST /api/rooms HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            create_body.len(),
            create_body
        ));
        let created = CreateRoomResponse::from_json(
            &Json::parse(&route_request(&create_req, &rooms).body).expect("JSON"),
        )
        .expect("CreateRoomResponse");

        let pause_body = r#"{"command":"set_sim_speed","speed":"paused"}"#;
        let pause_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/command HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            pause_body.len(),
            pause_body
        ));
        assert_eq!(route_request(&pause_req, &rooms).status_code, 200);

        let feed_body = r#"{"command":"set_feed","f":0.02,"ca0":3000.0,"cb0":1000.0,"t0":300.0,"client_seq":1}"#;
        let feed_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/command HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            feed_body.len(),
            feed_body
        ));
        assert_eq!(route_request(&feed_req, &rooms).status_code, 200);

        let params_body =
            r#"{"command":"set_pid_params","kp":5.5,"ti":18.0,"td":2.5,"client_seq":2}"#;
        let params_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/command HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            params_body.len(),
            params_body
        ));
        assert_eq!(route_request(&params_req, &rooms).status_code, 200);

        let sp_body = r#"{"command":"set_pid_mode","auto":true,"setpoint_k":348.0,"client_seq":3}"#;
        let sp_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/command HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            sp_body.len(),
            sp_body
        ));
        assert_eq!(route_request(&sp_req, &rooms).status_code, 200);

        let valve_body = r#"{"command":"set_valve_manual","opening_pct":81.0,"client_seq":4}"#;
        let valve_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/command HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            valve_body.len(),
            valve_body
        ));
        assert_eq!(route_request(&valve_req, &rooms).status_code, 200);

        let tel_req = parse_raw_req(&format!(
            "GET /api/rooms/{}/telemetry?since=0&epoch=1 HTTP/1.1\r\n\r\n",
            created.room_id
        ));
        let tel_resp = route_request(&tel_req, &rooms);
        assert_eq!(tel_resp.status_code, 200);
        let tel_dto =
            TelemetryResponse::from_json(&Json::parse(&tel_resp.body).expect("JSON")).expect("DTO");
        let ctrl = tel_dto
            .control_state
            .expect("control_state presente en respuesta HTTP");
        assert!(!ctrl.pid_auto);
        assert!((ctrl.pid_sp_k - 348.0).abs() < 1e-9);
        assert!((ctrl.valve_cmd_pct - 81.0).abs() < 1e-9);
        assert_eq!((ctrl.kp, ctrl.ti, ctrl.td), (5.5, 18.0, 2.5));
        assert!((ctrl.flow_a - 0.015).abs() < 1e-9);
        assert!((ctrl.flow_b - 0.005).abs() < 1e-9);
    }

    #[test]
    fn test_viewer_only_room_info_and_403_enforcement() {
        let rooms = new_shared_rooms();

        let create_body = r#"{"reactor_type":"batch","seed":77,"guest_policy":"viewer_only"}"#;
        let create_req = parse_raw_req(&format!(
            "POST /api/rooms HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            create_body.len(),
            create_body
        ));
        let create_resp = route_request(&create_req, &rooms);
        assert_eq!(create_resp.status_code, 201);
        let created = CreateRoomResponse::from_json(&Json::parse(&create_resp.body).expect("JSON"))
            .expect("CreateRoomResponse");
        let token = created.creator_token.expect("creator_token presente");

        let info_req = parse_raw_req(&format!(
            "GET /api/rooms/{}/info HTTP/1.1\r\n\r\n",
            created.room_id
        ));
        let info_resp = route_request(&info_req, &rooms);
        assert_eq!(info_resp.status_code, 200);
        let info = RoomInfoResponse::from_json(&Json::parse(&info_resp.body).expect("JSON"))
            .expect("RoomInfoResponse");
        assert_eq!(info.guest_policy, GuestAccessPolicy::ViewerOnly);
        assert_eq!(info.reactor_type, ReactorType::Batch);

        let creator_join_body = format!(
            r#"{{"user_name":"Creador","role":"teacher","access_mode":"viewer","creator_token":"{token}"}}"#
        );
        let creator_join_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/join HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            creator_join_body.len(),
            creator_join_body
        ));
        let creator_join_resp = route_request(&creator_join_req, &rooms);
        assert_eq!(creator_join_resp.status_code, 200);
        let creator_dto =
            JoinRoomResponse::from_json(&Json::parse(&creator_join_resp.body).expect("JSON"))
                .expect("JoinRoomResponse");
        assert_eq!(
            creator_dto.assigned_access,
            common::protocol::dto::AccessMode::Editor
        );

        let guest_join_body = r#"{"user_name":"Invitado","role":"student","access_mode":"editor"}"#;
        let guest_join_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/join HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            guest_join_body.len(),
            guest_join_body
        ));
        let guest_join_resp = route_request(&guest_join_req, &rooms);
        assert_eq!(guest_join_resp.status_code, 200);
        let guest_dto =
            JoinRoomResponse::from_json(&Json::parse(&guest_join_resp.body).expect("JSON"))
                .expect("JoinRoomResponse");
        assert_eq!(
            guest_dto.assigned_access,
            common::protocol::dto::AccessMode::Viewer
        );

        let viewer_cmd = r#"{"command":"set_sim_speed","speed":"x10"}"#;
        let viewer_cmd_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/command?user=Invitado HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            viewer_cmd.len(),
            viewer_cmd
        ));
        let viewer_cmd_resp = route_request(&viewer_cmd_req, &rooms);
        assert_eq!(viewer_cmd_resp.status_code, 403);

        let viewer_batch = r#"{"op":"charge","client_seq":1}"#;
        let viewer_batch_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/batch_op?user=Invitado HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            viewer_batch.len(),
            viewer_batch
        ));
        let viewer_batch_resp = route_request(&viewer_batch_req, &rooms);
        assert_eq!(viewer_batch_resp.status_code, 403);

        let creator_batch_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/batch_op?user=Creador HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            viewer_batch.len(),
            viewer_batch
        ));
        let creator_batch_resp = route_request(&creator_batch_req, &rooms);
        assert_eq!(creator_batch_resp.status_code, 200);
    }

    #[test]
    fn test_editor_or_viewer_room_http_permissions() {
        let rooms = new_shared_rooms();

        let create_body = r#"{"reactor_type":"cstr","seed":11,"guest_policy":"editor_or_viewer"}"#;
        let create_req = parse_raw_req(&format!(
            "POST /api/rooms HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            create_body.len(),
            create_body
        ));
        let created = CreateRoomResponse::from_json(
            &Json::parse(&route_request(&create_req, &rooms).body).expect("JSON"),
        )
        .expect("CreateRoomResponse");

        let join_viewer = r#"{"user_name":"Ana","role":"student","access_mode":"viewer"}"#;
        let join_viewer_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/join HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            join_viewer.len(),
            join_viewer
        ));
        assert_eq!(route_request(&join_viewer_req, &rooms).status_code, 200);

        let join_editor = r#"{"user_name":"Beto","role":"student","access_mode":"editor"}"#;
        let join_editor_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/join HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            join_editor.len(),
            join_editor
        ));
        assert_eq!(route_request(&join_editor_req, &rooms).status_code, 200);

        let cmd = r#"{"command":"set_valve_manual","opening_pct":55.0,"client_seq":1}"#;
        let cmd_ana = parse_raw_req(&format!(
            "POST /api/rooms/{}/command?user=Ana HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            cmd.len(),
            cmd
        ));
        assert_eq!(route_request(&cmd_ana, &rooms).status_code, 403);

        let cmd_beto = parse_raw_req(&format!(
            "POST /api/rooms/{}/command?user=Beto HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            cmd.len(),
            cmd
        ));
        assert_eq!(route_request(&cmd_beto, &rooms).status_code, 200);
    }

    #[test]
    fn test_leave_room_endpoint_removes_user_with_query_or_json_body() {
        let rooms = new_shared_rooms();

        let create_body = r#"{"reactor_type":"cstr","seed":55}"#;
        let create_req = parse_raw_req(&format!(
            "POST /api/rooms HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            create_body.len(),
            create_body
        ));
        let created = CreateRoomResponse::from_json(
            &Json::parse(&route_request(&create_req, &rooms).body).expect("JSON"),
        )
        .expect("CreateRoomResponse");

        let join_ana = r#"{"user_name":"Ana","role":"student","access_mode":"editor"}"#;
        let join_ana_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/join HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            join_ana.len(),
            join_ana
        ));
        assert_eq!(route_request(&join_ana_req, &rooms).status_code, 200);

        let join_beto = r#"{"user_name":"Beto","role":"teacher","access_mode":"editor"}"#;
        let join_beto_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/join HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            join_beto.len(),
            join_beto
        ));
        assert_eq!(route_request(&join_beto_req, &rooms).status_code, 200);

        // Beacon-style empty body POST with ?user=Ana
        let leave_ana_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/leave?user=Ana HTTP/1.1\r\nContent-Length: 0\r\n\r\n",
            created.room_id
        ));
        assert_eq!(route_request(&leave_ana_req, &rooms).status_code, 200);

        let tel_req = parse_raw_req(&format!(
            "GET /api/rooms/{}/telemetry?since=0&epoch=1&user=Beto HTTP/1.1\r\n\r\n",
            created.room_id
        ));
        let tel_dto = TelemetryResponse::from_json(
            &Json::parse(&route_request(&tel_req, &rooms).body).expect("JSON"),
        )
        .expect("DTO");
        assert_eq!(tel_dto.active_users.len(), 1);
        assert_eq!(tel_dto.active_users[0].user_name, "Beto");

        // JSON-body POST leave for Beto
        let leave_beto_body = r#"{"user_name":"Beto"}"#;
        let leave_beto_req = parse_raw_req(&format!(
            "POST /api/rooms/{}/leave HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            created.room_id,
            leave_beto_body.len(),
            leave_beto_body
        ));
        assert_eq!(route_request(&leave_beto_req, &rooms).status_code, 200);

        let tel_after = TelemetryResponse::from_json(
            &Json::parse(&route_request(&tel_req, &rooms).body).expect("JSON"),
        )
        .expect("DTO");
        assert!(tel_after.active_users.is_empty());
    }
}
