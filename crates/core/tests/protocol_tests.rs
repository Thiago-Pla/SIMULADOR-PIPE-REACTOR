use core::protocol::*;

#[test]
fn client_msg_unirse_serializa_y_deserializa() {
    let msg = ClientMsg::Unirse {
        sala: "sala_reactores_1".to_string(),
        nombre: "Tomas".to_string(),
    };

    let json = msg.to_json();
    assert!(json.contains(r#""tipo":"unirse""#));
    assert!(json.contains(r#""sala":"sala_reactores_1""#));
    assert!(json.contains(r#""nombre":"Tomas""#));

    let decoded = ClientMsg::from_json(&json).expect("Debe decodificar Unirse");
    assert_eq!(msg, decoded);
}

#[test]
fn client_msg_fijar_parametro_serializa_y_deserializa() {
    let msg = ClientMsg::FijarParametro {
        nombre: "kp".to_string(),
        valor: 2.5,
        seq: 42,
    };

    let json: String = msg.to_json();

    assert!(json.contains(r#""tipo":"fijar_parametro""#));
    assert!(json.contains(r#""nombre":"kp""#));
    assert!(json.contains(r#""valor":2.5"#));
    assert!(json.contains(r#""seq":42"#));

    let decoded = ClientMsg::from_json(&json).expect("Debe decodificar FijarParametro");
    assert_eq!(msg, decoded);
}

#[test]
fn test_client_msg_modo_serializa_y_deserializa() {
    let msg_auto = ClientMsg::Modo { automatico: true };
    let json_auto = msg_auto.to_json();

    assert_eq!(ClientMsg::from_json(&json_auto).unwrap(), msg_auto);

    let msg_manual = ClientMsg::Modo { automatico: false };
    let json_manual = msg_manual.to_json();
    assert_eq!(ClientMsg::from_json(&json_manual).unwrap(), msg_manual);
}

#[test]
fn test_client_msg_perturbar_serializa_y_deserializa() {
    let msg = ClientMsg::Perturbar {
        nombre: "T0_minus_10".to_string(),
    };
    let json = msg.to_json();
    assert!(json.contains(r#""tipo":"perturbar""#));
    assert!(json.contains(r#""nombre":"T0_minus_10""#));

    let decoded = ClientMsg::from_json(&json).expect("Debe decodificar Perturbar");
    assert_eq!(msg, decoded);
}

#[test]
fn test_client_msg_reloj_serializa_y_deserializa() {
    let msg_pausa = ClientMsg::Reloj {
        accion: AccionReloj::Pausar,
    };
    let json_pausa = msg_pausa.to_json();
    assert_eq!(ClientMsg::from_json(&json_pausa).unwrap(), msg_pausa);

    let msg_factor = ClientMsg::Reloj {
        accion: AccionReloj::Factor { valor: 50.0 },
    };
    let json_factor = msg_factor.to_json();
    assert_eq!(ClientMsg::from_json(&json_factor).unwrap(), msg_factor);
}

#[test]
fn test_server_msg_telemetria_serializa_y_deserializa() {
    let msg = ServerMsg::Telemetria {
        t_sim: 12.5,
        temp_real: 350.2,
        temp_medida: 350.5,
        ca: 450.0,
        salida_pid: 65.0,
        consigna: 350.0,
    };
    let json = msg.to_json();
    assert!(json.contains(r#""tipo":"telemetria""#));

    let decoded = ServerMsg::from_json(&json).expect("Debe decodificar Telemetria");
    assert_eq!(msg, decoded);
}

#[test]
fn test_server_msg_parametro_cambiado_serializa_y_deserializa() {
    let msg = ServerMsg::ParametroCambiado {
        nombre: "consigna".to_string(),
        valor: 345.0,
        autor: "Tomas".to_string(),
        seq: 15,
    };
    let json = msg.to_json();
    assert!(json.contains(r#""tipo":"parametro_cambiado""#));

    let decoded = ServerMsg::from_json(&json).expect("Debe decodificar ParametroCambiado");
    assert_eq!(msg, decoded);
}

#[test]
fn test_server_msg_snapshot_serializa_y_deserializa() {
    let msg = ServerMsg::Snapshot {
        estado: EstadoSala {
            t_sim: 100.0,
            modo_automatico: true,
            factor_reloj: 1.0,
            en_pausa: false,
            consigna: 350.0,
            temp_real: 349.9,
            temp_medida: 350.1,
            ca: 476.0,
            apertura_valvula: 52.3,
        },
        usuarios: vec!["Tomas".to_string(), "Thiago".to_string()],
    };
    let json = msg.to_json();
    assert!(json.contains(r#""tipo":"snapshot""#));

    let decoded = ServerMsg::from_json(&json).expect("Debe decodificar Snapshot");
    assert_eq!(msg, decoded);
}

#[test]
fn test_server_msg_error_serializa_y_deserializa() {
    let msg = ServerMsg::Error {
        motivo: "Parámetro 'kp' fuera de rango [0.0, 100.0]".to_string(),
    };
    let json = msg.to_json();
    assert!(json.contains(r#""tipo":"error""#));

    let decoded = ServerMsg::from_json(&json).expect("Debe decodificar Error");
    assert_eq!(msg, decoded);
}

// Tests de Errores Controlados (Sin pánicos)

#[test]
fn test_client_msg_rechaza_json_invalido() {
    let bad_json = "{ tipo: unirse, sala: ";
    let result = ClientMsg::from_json(bad_json);
    assert!(
        matches!(result, Err(ProtocolError::InvalidJson(_))),
        "JSON sintácticamente roto debe retornar InvalidJson"
    );
}

#[test]
fn test_client_msg_rechaza_mensaje_sin_tipo() {
    let json_no_type = r#"{"sala":"lab1","nombre":"Tomas"}"#;
    let result = ClientMsg::from_json(json_no_type);
    assert_eq!(
        result,
        Err(ProtocolError::MissingType),
        "Falta de campo 'tipo' debe retornar MissingType"
    );
}

#[test]
fn test_client_msg_rechaza_tipo_desconocido() {
    let json_unknown = r#"{"tipo":"destruir_reactor","fuerza":100}"#;
    let result = ClientMsg::from_json(json_unknown);
    assert_eq!(
        result,
        Err(ProtocolError::UnknownType("destruir_reactor".to_string())),
        "Tipo desconocido debe retornar UnknownType con el nombre recibido"
    );
}

#[test]
fn test_client_msg_rechaza_campo_obligatorio_ausente() {
    let json_missing_valor = r#"{"tipo":"fijar_parametro","nombre":"kp"}"#;
    let result = ClientMsg::from_json(json_missing_valor);
    assert!(
        matches!(result, Err(ProtocolError::MissingField(_))),
        "Falta de campo obligatorio debe retornar MissingField"
    );
}

#[test]
fn test_client_msg_rechaza_tipo_de_campo_invalido() {
    let json_wrong_type = r#"{"tipo":"fijar_parametro","nombre":"kp","valor":"mucho","seq":1}"#;
    let result = ClientMsg::from_json(json_wrong_type);
    assert!(
        matches!(result, Err(ProtocolError::InvalidFieldType(_))),
        "Tipo de dato incompatible debe retornar InvalidFieldType"
    );
}

#[test]
fn test_client_msg_decodifica_ejemplo_oficial_fijar_parametro() {
    let official_example = r#"{"tipo":"fijar_parametro","nombre":"kp","valor":2.5,"seq":12}"#;
    let msg = ClientMsg::from_json(official_example).expect("Ejemplo del Cuadro 1 debe ser válido");

    assert_eq!(
        msg,
        ClientMsg::FijarParametro {
            nombre: "kp".to_string(),
            valor: 2.5,
            seq: 12,
        }
    );
}

#[test]
fn test_json_escapes_y_unicode() {
    let msg = ClientMsg::Unirse {
        sala: "sala\"con\\comillas\ny\tsaltos".to_string(),
        nombre: "Tomás Ñandú 🧪".to_string(),
    };
    let json = msg.to_json();
    let decoded = ClientMsg::from_json(&json).expect("Debe soportar caracteres unicode y escapes");
    assert_eq!(msg, decoded);
}

#[test]
fn test_json_claves_duplicadas_gana_ultima() {
    let json = r#"{"tipo":"fijar_parametro","nombre":"kp","valor":1.0,"valor":3.5,"seq":10}"#;
    let msg = ClientMsg::from_json(json).expect("Debe decodificar con claves duplicadas");
    assert_eq!(
        msg,
        ClientMsg::FijarParametro {
            nombre: "kp".to_string(),
            valor: 3.5,
            seq: 10,
        }
    );
}

#[test]
fn test_client_msg_rechaza_numero_invalido_en_campo_u64() {
    // seq debe ser entero sin signo, si mandan negativo o con decimales debe fallar controlado
    let json_seq_negativo = r#"{"tipo":"fijar_parametro","nombre":"kp","valor":2.5,"seq":-5}"#;
    let result = ClientMsg::from_json(json_seq_negativo);
    assert!(matches!(result, Err(ProtocolError::InvalidFieldType(_))));

    let json_seq_float = r#"{"tipo":"fijar_parametro","nombre":"kp","valor":2.5,"seq":12.34}"#;
    let result2 = ClientMsg::from_json(json_seq_float);
    assert!(matches!(result2, Err(ProtocolError::InvalidFieldType(_))));
}
