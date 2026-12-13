use common::protocol::dto::{
    ActiveUserDto, BatchOpRequest, CreateRoomRequest, CreateRoomResponse, JoinRoomRequest,
    JoinRoomResponse, ReactorType, RoomControlState, RoomEvent, RoomInfoResponse, RoomSnapshot,
    SimSpeed, TelemetryResponse, TelemetrySample,
};

pub const MAX_HISTORY_SAMPLES: usize = 100_000;
const INITIAL_HISTORY_CAPACITY: usize = 1_024;

const API_ROOMS_BASE_PATH: &str = "/api/rooms";
const HEADER_CONTENT_TYPE: &str = "Content-Type";
const HEADER_USER_NAME: &str = "X-User-Name";
const MIME_JSON: &str = "application/json";

#[must_use]
pub fn encode_query_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push_str("%20"),
            _ => {
                use core::fmt::Write;
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

#[must_use]
pub fn build_api_url(base_url: &str, path: &str) -> String {
    let clean_base = base_url.trim().trim_end_matches('/');
    let clean_path = path.trim_start_matches('/');
    if clean_base.is_empty() {
        format!("/{clean_path}")
    } else {
        format!("{clean_base}/{clean_path}")
    }
}

pub struct Transport;

impl Transport {
    pub async fn fetch_telemetry_http(
        base_url: &str,
        room_id: &str,
        since_seq: u64,
        client_epoch: u64,
        user_name: Option<&str>,
    ) -> Result<TelemetryResponse, String> {
        use common::protocol::FromJson;
        let clean_user = user_name.map(str::trim).filter(|u| !u.is_empty());
        let path = match clean_user {
            Some(user) => {
                let encoded = encode_query_component(user);
                format!(
                    "{API_ROOMS_BASE_PATH}/{room_id}/telemetry?since={since_seq}&epoch={client_epoch}&user={encoded}"
                )
            }
            None => format!(
                "{API_ROOMS_BASE_PATH}/{room_id}/telemetry?since={since_seq}&epoch={client_epoch}"
            ),
        };
        let url = build_api_url(base_url, &path);
        let response = gloo_net::http::Request::get(&url)
            .send()
            .await
            .map_err(|err| format!("HTTP connection error: {err}"))?;

        if !response.ok() {
            return Err(format!(
                "HTTP request failed with status: {}",
                response.status()
            ));
        }

        let body = response
            .text()
            .await
            .map_err(|err| format!("Failed to read HTTP response body: {err}"))?;

        let json = common::json::Json::parse(&body)
            .map_err(|err| format!("Failed to parse telemetry JSON: {err:?}"))?;

        TelemetryResponse::from_json(&json)
            .map_err(|err| format!("Failed to decode TelemetryResponse: {err:?}"))
    }

    pub async fn send_command_with_user_http(
        base_url: &str,
        room_id: &str,
        command: &common::protocol::dto::CommandPayload,
        user_name: Option<&str>,
    ) -> Result<(), String> {
        use common::protocol::ToJson;
        let clean_user = user_name.map(str::trim).filter(|u| !u.is_empty());
        let path = match clean_user {
            Some(user) => {
                let encoded = encode_query_component(user);
                format!("{API_ROOMS_BASE_PATH}/{room_id}/command?user={encoded}")
            }
            None => format!("{API_ROOMS_BASE_PATH}/{room_id}/command"),
        };
        let url = build_api_url(base_url, &path);
        let body = command.to_json().to_string();

        let mut request =
            gloo_net::http::Request::post(&url).header(HEADER_CONTENT_TYPE, MIME_JSON);

        if let Some(user) = clean_user
            && user.is_ascii()
        {
            request = request.header(HEADER_USER_NAME, user);
        }

        let response = request
            .body(body)
            .map_err(|err| format!("Failed to serialize HTTP command payload: {err}"))?
            .send()
            .await
            .map_err(|err| format!("Failed to send HTTP command request: {err}"))?;

        if response.ok() {
            Ok(())
        } else {
            Err(format!(
                "Command request failed with status: {}",
                response.status()
            ))
        }
    }

    pub async fn create_room_http(
        base_url: &str,
        request_payload: &CreateRoomRequest,
    ) -> Result<CreateRoomResponse, String> {
        use common::protocol::{FromJson, ToJson};
        let url = build_api_url(base_url, API_ROOMS_BASE_PATH);
        let body = request_payload.to_json().to_string();

        let response = gloo_net::http::Request::post(&url)
            .header(HEADER_CONTENT_TYPE, MIME_JSON)
            .body(body)
            .map_err(|err| format!("Failed to serialize create room payload: {err}"))?
            .send()
            .await
            .map_err(|err| format!("Failed to connect to room service: {err}"))?;

        if !response.ok() {
            return Err(format!(
                "Create room request failed with status: {}",
                response.status()
            ));
        }

        let body_text = response
            .text()
            .await
            .map_err(|err| format!("Failed to read create room response body: {err}"))?;

        let json = common::json::Json::parse(&body_text)
            .map_err(|err| format!("Failed to parse create room JSON: {err:?}"))?;

        CreateRoomResponse::from_json(&json)
            .map_err(|err| format!("Failed to decode CreateRoomResponse: {err:?}"))
    }

    pub async fn join_room_http(
        base_url: &str,
        room_id: &str,
        request_payload: &JoinRoomRequest,
    ) -> Result<JoinRoomResponse, String> {
        use common::protocol::{FromJson, ToJson};
        let path = format!("{API_ROOMS_BASE_PATH}/{room_id}/join");
        let url = build_api_url(base_url, &path);
        let body = request_payload.to_json().to_string();

        let response = gloo_net::http::Request::post(&url)
            .header(HEADER_CONTENT_TYPE, MIME_JSON)
            .body(body)
            .map_err(|err| format!("Failed to serialize join room payload: {err}"))?
            .send()
            .await
            .map_err(|err| format!("Failed to connect to room join service: {err}"))?;

        if !response.ok() {
            return Err(format!(
                "Join room request failed with status: {}",
                response.status()
            ));
        }

        let body_text = response
            .text()
            .await
            .map_err(|err| format!("Failed to read join room response body: {err}"))?;

        let json = common::json::Json::parse(&body_text)
            .map_err(|err| format!("Failed to parse join room JSON: {err:?}"))?;

        JoinRoomResponse::from_json(&json)
            .map_err(|err| format!("Failed to decode JoinRoomResponse: {err:?}"))
    }

    #[must_use]
    pub fn leave_room_url(base_url: &str, room_id: &str, user_name: &str) -> String {
        let encoded_room = encode_query_component(room_id);
        let encoded_user = encode_query_component(user_name.trim());
        let path = format!("{API_ROOMS_BASE_PATH}/{encoded_room}/leave?user={encoded_user}");
        build_api_url(base_url, &path)
    }

    pub async fn leave_room_http(
        base_url: &str,
        room_id: &str,
        user_name: &str,
    ) -> Result<(), String> {
        let clean_user = user_name.trim();
        if clean_user.is_empty() {
            return Ok(());
        }
        let url = Self::leave_room_url(base_url, room_id, clean_user);
        let response = gloo_net::http::Request::post(&url)
            .send()
            .await
            .map_err(|err| format!("Failed to send leave room request: {err}"))?;

        if response.ok() {
            Ok(())
        } else {
            Err(format!(
                "Leave room request failed with status: {}",
                response.status()
            ))
        }
    }

    pub fn leave_room_beacon(base_url: &str, room_id: &str, user_name: &str) -> bool {
        let clean_user = user_name.trim();
        if clean_user.is_empty() {
            return false;
        }
        let url = Self::leave_room_url(base_url, room_id, clean_user);
        web_sys::window()
            .and_then(|win| win.navigator().send_beacon(&url).ok())
            .unwrap_or(false)
    }

    pub async fn fetch_room_info_http(
        base_url: &str,
        room_id: &str,
    ) -> Result<RoomInfoResponse, String> {
        use common::protocol::FromJson;
        let encoded_room = encode_query_component(room_id);
        let path = format!("{API_ROOMS_BASE_PATH}/{encoded_room}/info");
        let url = build_api_url(base_url, &path);
        let response = gloo_net::http::Request::get(&url)
            .send()
            .await
            .map_err(|err| format!("HTTP connection error: {err}"))?;

        if !response.ok() {
            return Err(format!(
                "Room info request failed with status: {}",
                response.status()
            ));
        }

        let body_text = response
            .text()
            .await
            .map_err(|err| format!("Failed to read room info response body: {err}"))?;

        let json = common::json::Json::parse(&body_text)
            .map_err(|err| format!("Failed to parse room info JSON: {err:?}"))?;

        RoomInfoResponse::from_json(&json)
            .map_err(|err| format!("Failed to decode RoomInfoResponse: {err:?}"))
    }

    pub async fn send_batch_op_with_user_http(
        base_url: &str,
        room_id: &str,
        request_payload: &BatchOpRequest,
        user_name: Option<&str>,
    ) -> Result<(), String> {
        use common::protocol::ToJson;
        let clean_user = user_name.map(str::trim).filter(|u| !u.is_empty());
        let path = match clean_user {
            Some(user) => {
                let encoded = encode_query_component(user);
                format!("{API_ROOMS_BASE_PATH}/{room_id}/batch_op?user={encoded}")
            }
            None => format!("{API_ROOMS_BASE_PATH}/{room_id}/batch_op"),
        };
        let url = build_api_url(base_url, &path);
        let body = request_payload.to_json().to_string();

        let mut request =
            gloo_net::http::Request::post(&url).header(HEADER_CONTENT_TYPE, MIME_JSON);

        if let Some(user) = clean_user
            && user.is_ascii()
        {
            request = request.header(HEADER_USER_NAME, user);
        }

        let response = request
            .body(body)
            .map_err(|err| format!("Failed to serialize batch operation payload: {err}"))?
            .send()
            .await
            .map_err(|err| format!("Failed to send batch operation request: {err}"))?;

        if response.ok() {
            Ok(())
        } else {
            Err(format!(
                "Batch operation failed with status: {}",
                response.status()
            ))
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClientState {
    pub room_id: String,
    pub reactor: ReactorType,
    pub epoch: u64,
    pub latest_seq_id: u64,
    pub speed: SimSpeed,
    pub history: Vec<TelemetrySample>,
    pub snapshot: Option<RoomSnapshot>,
    pub control_state: Option<RoomControlState>,
    pub active_users: Vec<ActiveUserDto>,
    pub recent_events: Vec<RoomEvent>,
}

impl ClientState {
    #[must_use]
    pub fn new(room_id: String, reactor: ReactorType) -> Self {
        Self {
            room_id,
            reactor,
            epoch: 1,
            latest_seq_id: 0,
            speed: SimSpeed::X1,
            history: Vec::with_capacity(INITIAL_HISTORY_CAPACITY),
            snapshot: None,
            control_state: None,
            active_users: Vec::new(),
            recent_events: Vec::new(),
        }
    }

    pub fn apply_snapshot(&mut self, snapshot: RoomSnapshot) {
        self.latest_seq_id = self.latest_seq_id.max(snapshot.latest_seq_id);
        self.active_users = snapshot.active_users.clone();
        if !snapshot.recent_events.is_empty() {
            self.recent_events = snapshot.recent_events.clone();
        }
        self.snapshot = Some(snapshot);
    }

    pub fn apply_telemetry_response(&mut self, response: TelemetryResponse) {
        if response.epoch < self.epoch {
            return;
        }

        if response.epoch > self.epoch {
            match response.rewound_to_sim_time_s {
                Some(target_sim_time) => {
                    self.history
                        .retain(|sample| sample.sim_time_s <= target_sim_time + 1e-9);
                }
                None => self.history.clear(),
            }
            self.epoch = response.epoch;
        }

        if let Some(snapshot) = response.snapshot {
            let snap_sample = snapshot.latest_sample.clone();
            self.apply_snapshot(snapshot);
            let should_push = self.history.is_empty()
                || (snap_sample.seq_id > 0
                    && self
                        .history
                        .last()
                        .is_none_or(|last| snap_sample.seq_id > last.seq_id));
            if should_push {
                self.history.push(snap_sample);
            }
        }

        for sample in response.samples {
            if sample.seq_id > self.latest_seq_id {
                self.latest_seq_id = sample.seq_id;
                if let Some(prev) = self.history.last_mut() {
                    prev.axial_ca = None;
                    prev.axial_t = None;
                }
                self.history.push(sample);
            }
        }

        if self.history.len() > MAX_HISTORY_SAMPLES {
            let excess_count = self.history.len() - MAX_HISTORY_SAMPLES;
            self.history.drain(..excess_count);
        }

        self.speed = response.speed;
        self.control_state = response.control_state.clone();
        if let (Some(snap), Some(ctrl)) = (self.snapshot.as_mut(), response.control_state.as_ref())
        {
            snap.speed = response.speed;
            snap.pid_auto = ctrl.pid_auto;
            snap.pid_sp_k = ctrl.pid_sp_k;
            snap.kp = ctrl.kp;
            snap.ti = ctrl.ti;
            snap.td = ctrl.td;
            snap.f = ctrl.f;
            snap.ca0 = ctrl.ca0;
            snap.cb0 = ctrl.cb0;
            snap.t0 = ctrl.t0;
            snap.tj0 = ctrl.tj0;
            snap.batch_phase = ctrl.batch_phase;
            snap.latest_sample.ca = ctrl.ca;
            snap.latest_sample.cb = ctrl.cb;
            snap.latest_sample.t_real = ctrl.t_real;
            snap.latest_sample.t_measured = ctrl.t_measured;
            snap.latest_sample.tj = ctrl.tj;
            snap.latest_sample.valve_cmd_pct = ctrl.valve_cmd_pct;
            snap.latest_sample.pid_sp = ctrl.pid_sp_k;
            snap.latest_sample.stiffness_warning = ctrl.stiffness_warning;
            snap.latest_sample.batch_phase = ctrl.batch_phase;
        }
        self.active_users = response.active_users;
        if !response.recent_events.is_empty() {
            self.recent_events = response.recent_events;
        }
    }

    #[must_use]
    pub fn latest_sample(&self) -> Option<&TelemetrySample> {
        self.history.last()
    }

    #[must_use]
    pub fn recent_history(&self, max_len: usize) -> Vec<TelemetrySample> {
        let start = self.history.len().saturating_sub(max_len);
        self.history[start..].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_api_url_handles_absolute_trailing_slash_and_relative_base() {
        assert_eq!(
            build_api_url("http://localhost:3000", "/api/rooms"),
            "http://localhost:3000/api/rooms"
        );
        assert_eq!(
            build_api_url("https://api.midominio.com", "/api/rooms/A1B2/join"),
            "https://api.midominio.com/api/rooms/A1B2/join"
        );
        assert_eq!(
            build_api_url(
                "https://api.midominio.com/",
                "/api/rooms/A1B2/telemetry?since=0&epoch=1"
            ),
            "https://api.midominio.com/api/rooms/A1B2/telemetry?since=0&epoch=1"
        );
        assert_eq!(build_api_url("", "/api/rooms"), "/api/rooms");
        assert_eq!(
            build_api_url("/", "/api/rooms/A1B2/command"),
            "/api/rooms/A1B2/command"
        );
    }

    #[test]
    fn test_apply_telemetry_response_updates_snapshot_from_control_state_when_paused() {
        let mut client = ClientState::new("RX-1000".to_string(), ReactorType::Cstr);
        let initial_sample = TelemetrySample {
            seq_id: 0,
            epoch: 1,
            sim_time_s: 0.0,
            ca: 1800.0,
            cb: 1800.0,
            t_real: 310.0,
            t_measured: 310.0,
            tj: 298.0,
            valve_cmd_pct: 50.0,
            pid_sp: 310.0,
            stiffness_warning: false,
            batch_phase: None,
            axial_ca: None,
            axial_t: None,
        };
        client.apply_snapshot(RoomSnapshot {
            room_id: "RX-1000".to_string(),
            reactor_type: ReactorType::Cstr,
            guest_policy: common::protocol::dto::GuestAccessPolicy::default(),
            batch_phase: None,
            epoch: 1,
            latest_seq_id: 0,
            sim_time_s: 0.0,
            speed: SimSpeed::Paused,
            pid_auto: false,
            pid_sp_k: 310.0,
            kp: 2.0,
            ti: 50.0,
            td: 0.0,
            f: 0.01,
            ca0: 2000.0,
            cb0: 2000.0,
            t0: 300.0,
            tj0: 290.0,
            latest_sample: initial_sample,
            active_users: Vec::new(),
            recent_events: Vec::new(),
        });

        let ctrl = RoomControlState {
            pid_auto: true,
            pid_sp_k: 345.0,
            valve_cmd_pct: 72.0,
            kp: 4.0,
            ti: 25.0,
            td: 2.0,
            flow_a: 0.015,
            flow_b: 0.005,
            f: 0.020,
            ca0: 3000.0,
            cb0: 1000.0,
            t0: 300.0,
            tj0: 290.0,
            batch_phase: None,
            t_real: 310.0,
            t_measured: 310.0,
            ca: 1800.0,
            cb: 1800.0,
            tj: 298.0,
            stiffness_warning: false,
        };

        client.apply_telemetry_response(TelemetryResponse {
            epoch: 1,
            speed: SimSpeed::Paused,
            rewound_to_sim_time_s: None,
            samples: Vec::new(),
            snapshot: None,
            control_state: Some(ctrl.clone()),
            active_users: Vec::new(),
            recent_events: Vec::new(),
        });

        assert_eq!(client.control_state, Some(ctrl));
        let snap = client.snapshot.expect("snapshot presente");
        assert!(snap.pid_auto);
        assert_eq!(snap.pid_sp_k, 345.0);
        assert_eq!((snap.kp, snap.ti, snap.td), (4.0, 25.0, 2.0));
        assert_eq!(snap.f, 0.020);
        assert_eq!(snap.ca0, 3000.0);
        assert_eq!(snap.cb0, 1000.0);
        assert_eq!(snap.latest_sample.valve_cmd_pct, 72.0);
    }

    #[test]
    fn test_client_state_rewind_and_stale_epoch_handling() {
        use common::protocol::dto::{CreateRoomRequest, GuestAccessPolicy};
        use room::Sala;

        let mut sala = Sala::new(
            "TEST".to_string(),
            CreateRoomRequest {
                reactor_type: ReactorType::Cstr,
                seed: 42,
                guest_policy: GuestAccessPolicy::default(),
            },
        );
        sala.speed = SimSpeed::X10;

        let mut client = ClientState::new("TEST".to_string(), ReactorType::Cstr);
        let init_snap = sala.snapshot();
        client.epoch = init_snap.epoch;
        client.latest_seq_id = init_snap.latest_seq_id;
        client.history.push(init_snap.latest_sample.clone());

        for _ in 0..5 {
            sala.tick();
            let resp = sala.telemetry_since(client.latest_seq_id, client.epoch);
            client.apply_telemetry_response(resp);
        }
        assert_eq!(client.epoch, 1);
        assert!((client.latest_sample().unwrap().sim_time_s - 5.0).abs() < 1e-6);

        let stale_resp = TelemetryResponse {
            epoch: 1,
            speed: SimSpeed::X10,
            rewound_to_sim_time_s: None,
            samples: Vec::new(),
            snapshot: None,
            control_state: None,
            active_users: Vec::new(),
            recent_events: Vec::new(),
        };

        let restored = sala.rewind_to(2.0);
        assert!((restored - 2.0).abs() < 1e-6);

        let rewind_resp = sala.telemetry_since(client.latest_seq_id, client.epoch);
        assert_eq!(rewind_resp.epoch, 2);
        assert!(rewind_resp.snapshot.is_some());
        client.apply_telemetry_response(rewind_resp);
        assert_eq!(client.epoch, 2);
        assert!(client.history.iter().all(|s| s.sim_time_s <= 2.0 + 1e-9));

        let history_len_before_stale = client.history.len();
        client.apply_telemetry_response(stale_resp);
        assert_eq!(client.epoch, 2);
        assert_eq!(client.history.len(), history_len_before_stale);

        sala.tick();
        let next_resp = sala.telemetry_since(client.latest_seq_id, client.epoch);
        assert!(next_resp.snapshot.is_none());
        assert_eq!(next_resp.samples.len(), 10);
        client.apply_telemetry_response(next_resp);
        assert!((client.latest_sample().unwrap().sim_time_s - 3.0).abs() < 1e-6);

        sala.rewind_to(0.0);
        let zero_resp = sala.telemetry_since(client.latest_seq_id, client.epoch);
        assert_eq!(zero_resp.epoch, 3);
        client.apply_telemetry_response(zero_resp);
        assert_eq!(client.epoch, 3);
        assert!(!client.history.is_empty());

        sala.tick();
        let after_zero_resp = sala.telemetry_since(client.latest_seq_id, client.epoch);
        assert!(after_zero_resp.snapshot.is_none());
        assert_eq!(after_zero_resp.samples.len(), 10);
        client.apply_telemetry_response(after_zero_resp);
        assert!((client.latest_sample().unwrap().sim_time_s - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_encode_query_component_handles_spaces_and_utf8() {
        assert_eq!(encode_query_component("Operador 1"), "Operador%201");
        assert_eq!(encode_query_component("Tomás"), "Tom%C3%A1s");
        assert_eq!(encode_query_component("RX-4829"), "RX-4829");
    }
}
