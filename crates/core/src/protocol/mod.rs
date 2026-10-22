mod json;
use json::{Fields, Json};

const KNOWN_CLIENT_TYPES: &[&str] = &["unirse", "fijar_parametro", "modo", "perturbar", "reloj"];
const KNOWN_SERVER_TYPES: &[&str] = &["snapshot", "telemetria", "parametro_cambiado", "error"];

#[derive(Debug, PartialEq, Eq)]
pub enum ProtocolError {
    InvalidJson(String),
    MissingType,
    UnknownType(String),
    MissingField(String),
    InvalidFieldType(String),
}

fn field<'a>(obj: &'a Fields, key: &str) -> Result<&'a Json, ProtocolError> {
    // Si hay claves duplicadas, gana la última (como serde_json)
    obj.iter()
        .rev()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
        .ok_or_else(|| ProtocolError::MissingField(key.to_string()))
}

fn bad_type(key: &str, esperado: &str) -> ProtocolError {
    ProtocolError::InvalidFieldType(format!("El campo '{}' debe ser {}", key, esperado))
}

fn get_str(obj: &Fields, key: &str) -> Result<String, ProtocolError> {
    match field(obj, key)? {
        Json::Str(s) => Ok(s.clone()),
        _ => Err(bad_type(key, "un string")),
    }
}

fn get_f64(obj: &Fields, key: &str) -> Result<f64, ProtocolError> {
    match field(obj, key)? {
        Json::Number(n) => n.parse::<f64>().map_err(|_| bad_type(key, "un número")),
        _ => Err(bad_type(key, "un número")),
    }
}

fn get_u64(obj: &Fields, key: &str) -> Result<u64, ProtocolError> {
    match field(obj, key)? {
        Json::Number(n) => n
            .parse::<u64>()
            .map_err(|_| bad_type(key, "un entero sin signo")),
        _ => Err(bad_type(key, "un entero sin signo")),
    }
}

fn get_bool(obj: &Fields, key: &str) -> Result<bool, ProtocolError> {
    match field(obj, key)? {
        Json::Bool(b) => Ok(*b),
        _ => Err(bad_type(key, "un booleano")),
    }
}

fn get_obj<'a>(obj: &'a Fields, key: &str) -> Result<&'a Fields, ProtocolError> {
    match field(obj, key)? {
        Json::Obj(o) => Ok(o),
        _ => Err(bad_type(key, "un objeto")),
    }
}

fn get_str_vec(obj: &Fields, key: &str) -> Result<Vec<String>, ProtocolError> {
    match field(obj, key)? {
        Json::Arr(items) => items
            .iter()
            .map(|it| match it {
                Json::Str(s) => Ok(s.clone()),
                _ => Err(bad_type(key, "un arreglo de strings")),
            })
            .collect(),
        _ => Err(bad_type(key, "un arreglo")),
    }
}

fn validation(json_str: &str, known_types: &[&str]) -> Result<(Fields, String), ProtocolError> {
    let root = Json::parse(json_str).map_err(ProtocolError::InvalidJson)?;

    let fields = match root {
        Json::Obj(f) => f,
        _ => {
            return Err(ProtocolError::InvalidJson(
                "Se esperaba un objeto JSON".to_string(),
            ));
        }
    };

    let tipo = match fields.iter().rev().find(|(k, _)| k == "tipo") {
        None => return Err(ProtocolError::MissingType),
        Some((_, Json::Str(s))) => s.clone(),
        Some(_) => {
            return Err(ProtocolError::InvalidFieldType(
                "El campo 'tipo' debe ser un string".to_string(),
            ));
        }
    };

    if !known_types.contains(&tipo.as_str()) {
        return Err(ProtocolError::UnknownType(tipo));
    }
    Ok((fields, tipo))
}

fn obj(tipo: &str, mut rest: Vec<(&str, Json)>) -> Json {
    // constructor auxiliar que arma un objeto JSON de mensaje, poniendo siempre el campo "tipo" primero
    let mut fields: Fields = vec![("tipo".to_string(), Json::string(tipo))];
    fields.extend(rest.drain(..).map(|(k, v)| (k.to_string(), v)));
    Json::Obj(fields)
}

// ───────────────────────────── Mensajes ─────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum AccionReloj {
    Pausar,
    Reanudar,
    Factor { valor: f64 },
}

impl AccionReloj {
    fn to_json_value(&self) -> Json {
        match self {
            AccionReloj::Pausar => obj("pausar", vec![]),
            AccionReloj::Reanudar => obj("reanudar", vec![]),
            AccionReloj::Factor { valor } => obj("factor", vec![("valor", Json::from_f64(*valor))]),
        }
    }

    fn from_fields(f: &Fields) -> Result<Self, ProtocolError> {
        let tipo = get_str(f, "tipo")?;
        match tipo.as_str() {
            "pausar" => Ok(AccionReloj::Pausar),
            "reanudar" => Ok(AccionReloj::Reanudar),
            "factor" => Ok(AccionReloj::Factor {
                valor: get_f64(f, "valor")?,
            }),
            _ => Err(ProtocolError::UnknownType(tipo)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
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
#[derive(Debug, Clone, PartialEq)]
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

impl EstadoSala {
    fn to_json_value(&self) -> Json {
        Json::Obj(vec![
            ("t_sim".into(), Json::from_f64(self.t_sim)),
            ("modo_automatico".into(), Json::Bool(self.modo_automatico)),
            ("factor_reloj".into(), Json::from_f64(self.factor_reloj)),
            ("en_pausa".into(), Json::Bool(self.en_pausa)),
            ("consigna".into(), Json::from_f64(self.consigna)),
            ("temp_real".into(), Json::from_f64(self.temp_real)),
            ("temp_medida".into(), Json::from_f64(self.temp_medida)),
            ("ca".into(), Json::from_f64(self.ca)),
            (
                "apertura_valvula".into(),
                Json::from_f64(self.apertura_valvula),
            ),
        ])
    }

    fn from_fields(f: &Fields) -> Result<Self, ProtocolError> {
        Ok(EstadoSala {
            t_sim: get_f64(f, "t_sim")?,
            modo_automatico: get_bool(f, "modo_automatico")?,
            factor_reloj: get_f64(f, "factor_reloj")?,
            en_pausa: get_bool(f, "en_pausa")?,
            consigna: get_f64(f, "consigna")?,
            temp_real: get_f64(f, "temp_real")?,
            temp_medida: get_f64(f, "temp_medida")?,
            ca: get_f64(f, "ca")?,
            apertura_valvula: get_f64(f, "apertura_valvula")?,
        })
    }
}

/// Mensajes enviados desde el servidor hacia uno o todos los clientes.
#[derive(Debug, Clone, PartialEq)]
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
        let v = match self {
            ClientMsg::Unirse { sala, nombre } => obj(
                "unirse",
                vec![
                    ("sala", Json::string(sala)),
                    ("nombre", Json::string(nombre)),
                ],
            ),
            ClientMsg::FijarParametro { nombre, valor, seq } => obj(
                "fijar_parametro",
                vec![
                    ("nombre", Json::string(nombre)),
                    ("valor", Json::from_f64(*valor)),
                    ("seq", Json::from_u64(*seq)),
                ],
            ),
            ClientMsg::Modo { automatico } => {
                obj("modo", vec![("automatico", Json::Bool(*automatico))])
            }
            ClientMsg::Perturbar { nombre } => {
                obj("perturbar", vec![("nombre", Json::string(nombre))])
            }
            ClientMsg::Reloj { accion } => obj("reloj", vec![("accion", accion.to_json_value())]),
        };
        v.to_string()
    }

    /// Decodifica un string JSON a ClientMsg con validación y errores controlados.
    pub fn from_json(json_str: &str) -> Result<Self, ProtocolError> {
        let (f, tipo) = validation(json_str, KNOWN_CLIENT_TYPES)?;
        match tipo.as_str() {
            "unirse" => Ok(ClientMsg::Unirse {
                sala: get_str(&f, "sala")?,
                nombre: get_str(&f, "nombre")?,
            }),
            "fijar_parametro" => Ok(ClientMsg::FijarParametro {
                nombre: get_str(&f, "nombre")?,
                valor: get_f64(&f, "valor")?,
                seq: get_u64(&f, "seq")?,
            }),
            "modo" => Ok(ClientMsg::Modo {
                automatico: get_bool(&f, "automatico")?,
            }),
            "perturbar" => Ok(ClientMsg::Perturbar {
                nombre: get_str(&f, "nombre")?,
            }),
            "reloj" => Ok(ClientMsg::Reloj {
                accion: AccionReloj::from_fields(get_obj(&f, "accion")?)?,
            }),
            _ => Err(ProtocolError::UnknownType(tipo)), // inalcanzable por validation()
        }
    }
}

impl ServerMsg {
    /// Codifica el mensaje del servidor a formato JSON string.
    pub fn to_json(&self) -> String {
        let v = match self {
            ServerMsg::Snapshot { estado, usuarios } => obj(
                "snapshot",
                vec![
                    ("estado", estado.to_json_value()),
                    (
                        "usuarios",
                        Json::Arr(usuarios.iter().map(|u| Json::string(u)).collect()),
                    ),
                ],
            ),
            ServerMsg::Telemetria {
                t_sim,
                temp_real,
                temp_medida,
                ca,
                salida_pid,
                consigna,
            } => obj(
                "telemetria",
                vec![
                    ("t_sim", Json::from_f64(*t_sim)),
                    ("temp_real", Json::from_f64(*temp_real)),
                    ("temp_medida", Json::from_f64(*temp_medida)),
                    ("ca", Json::from_f64(*ca)),
                    ("salida_pid", Json::from_f64(*salida_pid)),
                    ("consigna", Json::from_f64(*consigna)),
                ],
            ),
            ServerMsg::ParametroCambiado {
                nombre,
                valor,
                autor,
                seq,
            } => obj(
                "parametro_cambiado",
                vec![
                    ("nombre", Json::string(nombre)),
                    ("valor", Json::from_f64(*valor)),
                    ("autor", Json::string(autor)),
                    ("seq", Json::from_u64(*seq)),
                ],
            ),
            ServerMsg::Error { motivo } => obj("error", vec![("motivo", Json::string(motivo))]),
        };
        v.to_string()
    }

    /// Decodifica un string JSON a ServerMsg con validación y errores controlados.
    pub fn from_json(json_str: &str) -> Result<Self, ProtocolError> {
        let (f, tipo) = validation(json_str, KNOWN_SERVER_TYPES)?;
        match tipo.as_str() {
            "snapshot" => Ok(ServerMsg::Snapshot {
                estado: EstadoSala::from_fields(get_obj(&f, "estado")?)?,
                usuarios: get_str_vec(&f, "usuarios")?,
            }),
            "telemetria" => Ok(ServerMsg::Telemetria {
                t_sim: get_f64(&f, "t_sim")?,
                temp_real: get_f64(&f, "temp_real")?,
                temp_medida: get_f64(&f, "temp_medida")?,
                ca: get_f64(&f, "ca")?,
                salida_pid: get_f64(&f, "salida_pid")?,
                consigna: get_f64(&f, "consigna")?,
            }),
            "parametro_cambiado" => Ok(ServerMsg::ParametroCambiado {
                nombre: get_str(&f, "nombre")?,
                valor: get_f64(&f, "valor")?,
                autor: get_str(&f, "autor")?,
                seq: get_u64(&f, "seq")?,
            }),
            "error" => Ok(ServerMsg::Error {
                motivo: get_str(&f, "motivo")?,
            }),
            _ => Err(ProtocolError::UnknownType(tipo)), // inalcanzable por validation()
        }
    }
}
