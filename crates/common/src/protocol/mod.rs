pub mod dto;
pub mod helpers;
pub mod traits;

pub use dto::*;
pub use helpers::ProtocolError;
pub use traits::{FromJson, ToJson};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Json;

    #[test]
    fn test_create_room_roundtrip() {
        let req = CreateRoomRequest {
            reactor_type: ReactorType::Cstr,
            seed: 12345,
            guest_policy: GuestAccessPolicy::ViewerOnly,
        };
        let json = req.to_json();
        let parsed = CreateRoomRequest::from_json(&json).unwrap();
        assert_eq!(req, parsed);

        let legacy_json = Json::Obj(vec![
            ("reactor_type".to_string(), Json::string("pfr")),
            ("seed".to_string(), Json::from_u64(7)),
        ]);
        let parsed_legacy = CreateRoomRequest::from_json(&legacy_json).unwrap();
        assert_eq!(
            parsed_legacy.guest_policy,
            GuestAccessPolicy::EditorOrViewer
        );

        let res = CreateRoomResponse {
            room_id: "room-abc-123".to_string(),
            creator_token: Some("ct-deadbeef01234567".to_string()),
        };
        let parsed_res = CreateRoomResponse::from_json(&res.to_json()).unwrap();
        assert_eq!(res, parsed_res);

        let info = RoomInfoResponse {
            room_id: "room-abc-123".to_string(),
            reactor_type: ReactorType::Batch,
            guest_policy: GuestAccessPolicy::ViewerOnly,
        };
        let parsed_info = RoomInfoResponse::from_json(&info.to_json()).unwrap();
        assert_eq!(info, parsed_info);
    }

    #[test]
    fn test_join_room_roundtrip() {
        let req = JoinRoomRequest {
            user_name: "Docente".to_string(),
            role: Role::Teacher,
            access_mode: AccessMode::Viewer,
            creator_token: Some("ct-0011223344556677".to_string()),
        };
        let parsed = JoinRoomRequest::from_json(&req.to_json()).unwrap();
        assert_eq!(req, parsed);

        let legacy_req_json = Json::Obj(vec![
            ("user_name".to_string(), Json::string("Alumno")),
            ("role".to_string(), Json::string("student")),
        ]);
        let parsed_legacy = JoinRoomRequest::from_json(&legacy_req_json).unwrap();
        assert_eq!(parsed_legacy.access_mode, AccessMode::Editor);
        assert_eq!(parsed_legacy.creator_token, None);
    }

    #[test]
    fn test_access_mode_and_guest_policy_validation() {
        assert_eq!(
            AccessMode::from_json(&Json::string("editor")).unwrap(),
            AccessMode::Editor
        );
        assert_eq!(
            AccessMode::from_json(&Json::string("viewer")).unwrap(),
            AccessMode::Viewer
        );
        assert_eq!(
            AccessMode::from_json(&Json::string("visualizador")).unwrap(),
            AccessMode::Viewer
        );
        assert!(matches!(
            AccessMode::from_json(&Json::string("admin")),
            Err(ProtocolError::InvalidValue(_))
        ));
        assert!(matches!(
            AccessMode::from_json(&Json::Bool(true)),
            Err(ProtocolError::InvalidFieldType(_))
        ));

        assert_eq!(
            GuestAccessPolicy::from_json(&Json::string("editor_or_viewer")).unwrap(),
            GuestAccessPolicy::EditorOrViewer
        );
        assert_eq!(
            GuestAccessPolicy::from_json(&Json::string("viewer_only")).unwrap(),
            GuestAccessPolicy::ViewerOnly
        );
        assert!(matches!(
            GuestAccessPolicy::from_json(&Json::string("invalid")),
            Err(ProtocolError::InvalidValue(_))
        ));
        assert!(matches!(
            GuestAccessPolicy::from_json(&Json::from_u64(1)),
            Err(ProtocolError::InvalidFieldType(_))
        ));
    }

    #[test]
    fn test_batch_op_roundtrip() {
        let req = BatchOpRequest {
            op: BatchOpDto::StartReaction,
            client_seq: 42,
        };
        let parsed = BatchOpRequest::from_json(&req.to_json()).unwrap();
        assert_eq!(req, parsed);
    }

    #[test]
    fn test_command_payload_roundtrip() {
        let commands = vec![
            CommandPayload::SetValveManual {
                opening_pct: 65.5,
                client_seq: 1,
            },
            CommandPayload::SetPidMode {
                auto: true,
                setpoint_k: 350.0,
                client_seq: 2,
            },
            CommandPayload::SetPidParams {
                kp: 2.5,
                ti: 12.0,
                td: 0.8,
                client_seq: 3,
            },
            CommandPayload::SetFeed {
                f: 0.05,
                ca0: 1.0,
                cb0: 1.2,
                t0: 300.0,
                client_seq: 4,
            },
            CommandPayload::InjectPerturbation {
                kind: PerturbationKind::FeedTempStep { delta_t0_k: 10.0 },
                client_seq: 5,
            },
            CommandPayload::SetSimSpeed {
                speed: SimSpeed::X5,
            },
            CommandPayload::Rewind {
                target_sim_time_s: 15.0,
            },
            CommandPayload::ApplyScenario {
                scenario: ScenarioKind::Startup,
                client_seq: 6,
            },
        ];

        for cmd in commands {
            let json = cmd.to_json();
            let parsed = CommandPayload::from_json(&json).unwrap();
            assert_eq!(cmd, parsed);
        }
    }

    #[test]
    fn test_telemetry_and_snapshot_roundtrip() {
        let sample = TelemetrySample {
            seq_id: 10,
            epoch: 1,
            sim_time_s: 1.0,
            ca: 0.8,
            cb: 0.9,
            t_real: 310.5,
            t_measured: 310.4,
            tj: 295.0,
            valve_cmd_pct: 45.0,
            pid_sp: 310.0,
            stiffness_warning: false,
            batch_phase: Some(BatchPhaseDto::Reacting),
            axial_ca: Some(vec![1.0, 0.9, 0.8]),
            axial_t: Some(vec![300.0, 305.0, 310.0]),
        };

        let active_user = ActiveUserDto {
            user_name: "Alumno1".to_string(),
            role: Role::Student,
            access_mode: AccessMode::Viewer,
            last_control: Some("valve".to_string()),
        };

        let event = RoomEvent {
            event_id: 1,
            sim_time_s: 1.0,
            user_name: "Alumno1".to_string(),
            role: Role::Student,
            description: "abrió válvula al 45%".to_string(),
        };

        let snapshot = RoomSnapshot {
            room_id: "test-room".to_string(),
            reactor_type: ReactorType::Pfr,
            guest_policy: GuestAccessPolicy::ViewerOnly,
            batch_phase: None,
            epoch: 1,
            latest_seq_id: 10,
            sim_time_s: 1.0,
            speed: SimSpeed::X1,
            pid_auto: true,
            pid_sp_k: 310.0,
            kp: 2.0,
            ti: 10.0,
            td: 0.5,
            f: 0.1,
            ca0: 1.0,
            cb0: 1.0,
            t0: 300.0,
            tj0: 295.0,
            latest_sample: sample.clone(),
            active_users: vec![active_user.clone()],
            recent_events: vec![event.clone()],
        };

        let join_res = JoinRoomResponse {
            snapshot: snapshot.clone(),
            assigned_user_name: "Alumno1".to_string(),
            assigned_access: AccessMode::Viewer,
        };
        let parsed_join = JoinRoomResponse::from_json(&join_res.to_json()).unwrap();
        assert_eq!(join_res, parsed_join);

        let control_state = RoomControlState {
            pid_auto: false,
            pid_sp_k: 335.0,
            valve_cmd_pct: 62.5,
            kp: 3.2,
            ti: 24.0,
            td: 1.5,
            flow_a: 0.012,
            flow_b: 0.004,
            f: 0.016,
            ca0: 3000.0,
            cb0: 1000.0,
            t0: 302.0,
            tj0: 291.0,
            batch_phase: Some(BatchPhaseDto::Charging),
            t_real: 311.0,
            t_measured: 310.8,
            ca: 2950.0,
            cb: 950.0,
            tj: 296.0,
            stiffness_warning: false,
        };

        let telemetry_res = TelemetryResponse {
            epoch: 1,
            speed: SimSpeed::X1,
            rewound_to_sim_time_s: None,
            samples: vec![sample],
            snapshot: Some(snapshot),
            control_state: Some(control_state),
            active_users: vec![active_user],
            recent_events: vec![event],
        };

        let parsed_telemetry = TelemetryResponse::from_json(&telemetry_res.to_json()).unwrap();
        assert_eq!(telemetry_res, parsed_telemetry);

        let telemetry_none_ctrl = TelemetryResponse {
            control_state: None,
            ..telemetry_res
        };
        let parsed_none = TelemetryResponse::from_json(&telemetry_none_ctrl.to_json()).unwrap();
        assert_eq!(telemetry_none_ctrl, parsed_none);
    }

    #[test]
    fn test_corrupt_and_invalid_inputs_no_panic() {
        let corrupt_json = "{ reactor_type: ";
        assert!(Json::parse(corrupt_json).is_err());

        // Faltan campos
        let empty_obj = Json::Obj(vec![]);
        assert!(matches!(
            CreateRoomRequest::from_json(&empty_obj),
            Err(ProtocolError::MissingField(_))
        ));

        // Tipo de campo inválido
        let bad_field = Json::Obj(vec![
            ("reactor_type".to_string(), Json::string("cstr")),
            ("seed".to_string(), Json::string("not_a_number")),
        ]);
        assert!(matches!(
            CreateRoomRequest::from_json(&bad_field),
            Err(ProtocolError::InvalidFieldType(_))
        ));

        // Enum desconocido
        let bad_enum = Json::Obj(vec![
            ("reactor_type".to_string(), Json::string("nuclear")),
            ("seed".to_string(), Json::from_u64(10)),
        ]);
        assert!(matches!(
            CreateRoomRequest::from_json(&bad_enum),
            Err(ProtocolError::InvalidValue(_))
        ));

        // Comando desconocido
        let bad_cmd = Json::Obj(vec![("command".to_string(), Json::string("auto_destruct"))]);
        assert!(matches!(
            CommandPayload::from_json(&bad_cmd),
            Err(ProtocolError::UnknownType(_))
        ));
    }

    #[test]
    fn test_room_event_roundtrip() {
        let evt = RoomEvent {
            event_id: 42,
            sim_time_s: 12.3,
            user_name: "Docente".to_string(),
            role: Role::Teacher,
            description: "ajustó PID a 345.0 K (AUTO)".to_string(),
        };
        let json = evt.to_json();
        let parsed = RoomEvent::from_json(&json).unwrap();
        assert_eq!(evt, parsed);
    }
}
