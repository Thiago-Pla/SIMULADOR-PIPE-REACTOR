use common::protocol::dto::{
    ActiveUserDto, BatchOpRequest, CreateRoomRequest, CreateRoomResponse, JoinRoomRequest,
    JoinRoomResponse, ReactorType, RoomEvent, RoomInfoResponse, RoomSnapshot, SimSpeed,
    TelemetryResponse, TelemetrySample,
};

pub const MAX_HISTORY_SAMPLES: usize = 3000;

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
    ) -> Result<TelemetryResponse, String> {
        use common::protocol::FromJson;
        let path = format!(
            "{API_ROOMS_BASE_PATH}/{room_id}/telemetry?since={since_seq}&epoch={client_epoch}"
        );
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
            history: Vec::with_capacity(MAX_HISTORY_SAMPLES),
            snapshot: None,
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
        if response.epoch != self.epoch {
            match response.rewound_to_sim_time_s {
                Some(target_sim_time) => {
                    self.history
                        .retain(|sample| sample.sim_time_s <= target_sim_time);
                }
                None => self.history.clear(),
            }
            self.epoch = response.epoch;
        }

        if let Some(snapshot) = response.snapshot {
            self.apply_snapshot(snapshot);
        }

        for sample in response.samples {
            if sample.seq_id > self.latest_seq_id {
                self.latest_seq_id = sample.seq_id;
                self.history.push(sample);
            }
        }

        if self.history.len() > MAX_HISTORY_SAMPLES {
            let excess_count = self.history.len() - MAX_HISTORY_SAMPLES;
            self.history.drain(..excess_count);
        }

        self.speed = response.speed;
        self.active_users = response.active_users;
        if !response.recent_events.is_empty() {
            self.recent_events = response.recent_events;
        }
    }

    #[must_use]
    pub fn latest_sample(&self) -> Option<&TelemetrySample> {
        self.history.last()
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
    fn test_encode_query_component_handles_spaces_and_utf8() {
        assert_eq!(encode_query_component("Operador 1"), "Operador%201");
        assert_eq!(encode_query_component("Tomás"), "Tom%C3%A1s");
        assert_eq!(encode_query_component("RX-4829"), "RX-4829");
    }
}
