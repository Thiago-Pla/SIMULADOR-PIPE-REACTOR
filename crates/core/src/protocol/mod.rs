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

/// Acción a ejecutar sobre el reloj de simulación.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum AccionReloj {
    Pausar,
    Reanudar,
    Factor { valor: f64 },
}

/// Mensajes enviados desde un cliente hacia el servidor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum ClientMsg {
    Unirse {
        // A DEFINIR COMO VA A FUNCIONAR EL FORMATO DE UNIRSE A OTRA SALA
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

impl ClientMsg {
    /// Codifica el mensaje del cliente a formato JSON string.
    pub fn to_json(&self) -> String {
        unimplemented!()
    }

    /// Decodifica un string JSON a ClientMsg con errores controlados.
    pub fn from_json(_json_str: &str) -> Result<Self, ProtocolError> {
        unimplemented!()
    }
}

impl ServerMsg {
    /// Codifica el mensaje del servidor a formato JSON string.
    pub fn to_json(&self) -> String {
        unimplemented!()
    }

    /// Decodifica un string JSON a ServerMsg con errores controlados.
    pub fn from_json(_json_str: &str) -> Result<Self, ProtocolError> {
        unimplemented!()
    }
}
