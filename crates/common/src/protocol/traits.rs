use crate::json::Json;
use crate::protocol::helpers::ProtocolError;

pub trait ToJson {
    fn to_json(&self) -> Json;
}

pub trait FromJson: Sized {
    fn from_json(json: &Json) -> Result<Self, ProtocolError>;
}
