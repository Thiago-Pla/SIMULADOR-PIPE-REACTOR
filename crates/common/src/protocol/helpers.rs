use crate::json::{Fields, Json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    InvalidJson(String),
    MissingType,
    UnknownType(String),
    MissingField(String),
    InvalidFieldType(String),
    InvalidValue(String),
}

pub fn bad_type(key: &str, esperado: &str) -> ProtocolError {
    ProtocolError::InvalidFieldType(format!("El campo '{}' debe ser {}", key, esperado))
}

pub fn as_object(json: &Json) -> Result<&Fields, ProtocolError> {
    match json {
        Json::Obj(f) => Ok(f),
        _ => Err(ProtocolError::InvalidJson(
            "Se esperaba un objeto JSON".to_string(),
        )),
    }
}

pub fn field<'a>(obj: &'a Fields, key: &str) -> Result<&'a Json, ProtocolError> {
    obj.iter()
        .rev()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
        .ok_or_else(|| ProtocolError::MissingField(key.to_string()))
}

pub fn opt_field<'a>(obj: &'a Fields, key: &str) -> Option<&'a Json> {
    obj.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v)
}

pub fn get_str(obj: &Fields, key: &str) -> Result<String, ProtocolError> {
    match field(obj, key)? {
        Json::Str(s) => Ok(s.clone()),
        _ => Err(bad_type(key, "un string")),
    }
}

pub fn get_f64(obj: &Fields, key: &str) -> Result<f64, ProtocolError> {
    match field(obj, key)? {
        Json::Number(n) => n.parse::<f64>().map_err(|_| bad_type(key, "un número")),
        _ => Err(bad_type(key, "un número")),
    }
}

pub fn get_u64(obj: &Fields, key: &str) -> Result<u64, ProtocolError> {
    match field(obj, key)? {
        Json::Number(n) => n
            .parse::<u64>()
            .map_err(|_| bad_type(key, "un entero sin signo")),
        _ => Err(bad_type(key, "un entero sin signo")),
    }
}

pub fn get_bool(obj: &Fields, key: &str) -> Result<bool, ProtocolError> {
    match field(obj, key)? {
        Json::Bool(b) => Ok(*b),
        _ => Err(bad_type(key, "un booleano")),
    }
}

pub fn get_opt_f64(obj: &Fields, key: &str) -> Result<Option<f64>, ProtocolError> {
    match opt_field(obj, key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Number(n)) => n
            .parse::<f64>()
            .map(Some)
            .map_err(|_| bad_type(key, "un número")),
        Some(_) => Err(bad_type(key, "un número o null")),
    }
}

pub fn get_opt_str(obj: &Fields, key: &str) -> Result<Option<String>, ProtocolError> {
    match opt_field(obj, key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Str(s)) => Ok(Some(s.clone())),
        Some(_) => Err(bad_type(key, "un string o null")),
    }
}

pub fn get_f64_vec(obj: &Fields, key: &str) -> Result<Vec<f64>, ProtocolError> {
    match field(obj, key)? {
        Json::Arr(items) => items
            .iter()
            .map(|it| match it {
                Json::Number(n) => n.parse::<f64>().map_err(|_| bad_type(key, "un número")),
                _ => Err(bad_type(key, "un número")),
            })
            .collect(),
        _ => Err(bad_type(key, "un arreglo de números")),
    }
}

pub fn get_opt_f64_vec(obj: &Fields, key: &str) -> Result<Option<Vec<f64>>, ProtocolError> {
    match opt_field(obj, key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Arr(items)) => {
            let vec = items
                .iter()
                .map(|it| match it {
                    Json::Number(n) => n.parse::<f64>().map_err(|_| bad_type(key, "un número")),
                    _ => Err(bad_type(key, "un número")),
                })
                .collect::<Result<Vec<f64>, _>>()?;
            Ok(Some(vec))
        }
        Some(_) => Err(bad_type(key, "un arreglo de números o null")),
    }
}
