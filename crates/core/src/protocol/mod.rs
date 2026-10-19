//! Protocolo de comunicación JSON entre clientes y servidor para el simulador CSTR.
use serde::{Deserialize, Serialize};

/// Errores posibles al decodificar un mensaje del protocolo.
#[derive(Debug, PartialEq, Eq)]
pub enum ProtocolError {
    /// JSON malformado o con error de sintaxis
    InvalidJson(String),
    /// Falta el campo discriminador `"tipo"`
    MissingType,
    /// El valor del campo `"tipo"` no corresponde a ningún mensaje conocido
    UnknownType(String),
    /// Falta un campo obligatorio para el tipo de mensaje recibido
    MissingField(String),
    /// Un campo tiene un tipo de dato incompatible
    InvalidFieldType(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum AccionReloj {
    Pausar,
    Reanudar,
    Factor { valor: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum ClientMsg {
    Unirse {
        sala: String,
        nombre: String,
    },
    FijarParametro {
        nombre: String,
        valor: f64,
        seq: u64,
    },
    Modo {
        automatico: bool,
    },
    Perturbar {
        nombre: String,
    },
    Reloj {
        accion: AccionReloj,
    },
}

/// Estado compacto de la sala para el snapshot inicial.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EstadoSala {
    pub t_sim: f64,
    pub modo_automatico: bool,
    pub factor_reloj: f64,
    pub en_pausa: bool,
    pub consigna: f64,
    pub temp_real: f64,
    pub temp_medida: f64,
    pub ca: f64,
    pub apertura_valvula: f64,
}

/// Mensajes enviados desde el servidor hacia uno o todos los clientes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum ServerMsg {
    Snapshot {
        estado: EstadoSala,
        usuarios: Vec<String>,
    },
    Telemetria {
        t_sim: f64,
        temp_real: f64,
        temp_medida: f64,
        ca: f64,
        salida_pid: f64,
        consigna: f64,
    },
    ParametroCambiado {
        nombre: String,
        valor: f64,
        autor: String,
        seq: u64,
    },
    Error {
        motivo: String,
    },
}

const KNOWN_CLIENT_TYPES: &[&str] = &["unirse", "fijar_parametro", "modo", "perturbar", "reloj"];
const KNOWN_SERVER_TYPES: &[&str] = &["snapshot", "telemetria", "parametro_cambiado", "error"];

fn map_serde_error(err: &serde_json::Error) -> ProtocolError {
    let msg = err.to_string();

    if msg.contains("missing field") {
        ProtocolError::MissingField(msg)
    } else if msg.contains("invalid type") {
        ProtocolError::InvalidFieldType(msg)
    } else {
        ProtocolError::InvalidJson(msg)
    }
}

fn validation(json_str: &str, known_types: &[&str]) -> Result<serde_json::Value, ProtocolError> {
    let validation: serde_json::Value =
        serde_json::from_str(json_str).map_err(|e| ProtocolError::InvalidJson(e.to_string()))?;

    let obj = validation
        .as_object()
        .ok_or_else(|| ProtocolError::InvalidJson("Se esperaba un objeto JSON".to_string()))?;

    let tipo_validation = obj.get("tipo").ok_or(ProtocolError::MissingType)?;

    let tipo_str = tipo_validation.as_str().ok_or_else(|| {
        ProtocolError::InvalidFieldType("El campo 'tipo' debe ser un string".to_string())
    })?;

    if !known_types.contains(&tipo_str) {
        return Err(ProtocolError::UnknownType(tipo_str.to_string()));
    }

    Ok(validation)
}

impl ClientMsg {
    /// Codifica el mensaje del cliente a formato JSON string.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("ClientMsg siempre es serializable a JSON")
    }

    pub fn from_json(json_str: &str) -> Result<Self, ProtocolError> {
        let validation = validation(json_str, KNOWN_CLIENT_TYPES)?;
        serde_json::from_value(validation).map_err(|e| map_serde_error(&e))
    }
}

impl ServerMsg {
    /// Codifica el mensaje del servidor a formato JSON string.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("ServerMsg siempre es serializable a JSON")
    }

    /// Decodifica un string JSON a ServerMsg con validación y errores controlados.
    pub fn from_json(json_str: &str) -> Result<Self, ProtocolError> {
        let validation = validation(json_str, KNOWN_SERVER_TYPES)?;

        serde_json::from_value(validation).map_err(|e| map_serde_error(&e))
    }
}
