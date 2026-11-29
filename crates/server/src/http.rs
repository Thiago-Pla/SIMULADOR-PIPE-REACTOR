//! Parser y serializador HTTP/1.1 incremental sin dependencias externas para el simulador.

use std::collections::HashMap;
use std::fmt;
use std::io::{Read, Write};

/// Tamaño máximo permitido para la sección de cabeceras HTTP (16 KiB).
pub const MAX_HEADER_BYTES: usize = 16 * 1024;
/// Tamaño máximo permitido para el cuerpo de una petición HTTP (1 MiB).
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

/// Métodos HTTP soportados por el protocolo REST del simulador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
    Options,
}

impl HttpMethod {
    /// Parsea el método desde el token inicial de la request line.
    pub fn parse(token: &str) -> Result<Self, HttpParseError> {
        match token {
            "GET" => Ok(Self::Get),
            "POST" => Ok(Self::Post),
            "OPTIONS" => Ok(Self::Options),
            other => Err(HttpParseError::UnsupportedMethod(other.to_string())),
        }
    }
}

/// Errores posibles durante la lectura y el parseo de una petición HTTP/1.1.
#[derive(Debug)]
pub enum HttpParseError {
    /// El cliente cerró el socket antes de enviar datos.
    EmptyConnection,
    /// Error de entrada/salida en el socket TCP subyacente.
    Io(std::io::Error),
    /// Las cabeceras superan el límite de seguridad o no son UTF-8 válido.
    MalformedHeaders(String),
    /// La primera línea (`METHOD /path HTTP/1.1`) es inválida.
    InvalidRequestLine(String),
    /// El método HTTP no está soportado.
    UnsupportedMethod(String),
    /// El valor de `Content-Length` es inválido o excede el máximo permitido.
    InvalidContentLength(String),
    /// El cuerpo no es texto UTF-8 válido o quedó truncado al cerrarse el stream.
    InvalidBody(String),
}

impl fmt::Display for HttpParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyConnection => write!(f, "Conexión cerrada sin datos"),
            Self::Io(e) => write!(f, "Error de E/S en socket TCP: {e}"),
            Self::MalformedHeaders(msg) => write!(f, "Cabeceras HTTP malformadas: {msg}"),
            Self::InvalidRequestLine(line) => write!(f, "Línea de petición inválida: {line}"),
            Self::UnsupportedMethod(m) => write!(f, "Método HTTP no soportado: {m}"),
            Self::InvalidContentLength(msg) => write!(f, "Content-Length inválido: {msg}"),
            Self::InvalidBody(msg) => write!(f, "Cuerpo HTTP inválido: {msg}"),
        }
    }
}

impl From<std::io::Error> for HttpParseError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

/// Representación estructurada de una petición HTTP/1.1 entrante.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub path: String,
    pub query_params: HashMap<String, String>,
    pub headers: HashMap<String, String>,
    pub body: String,
}

impl HttpRequest {
    /// Lee y parsea de forma incremental una petición HTTP/1.1 desde cualquier `Read` (ej. `TcpStream`).
    /// Soporta fragmentación arbitraria de paquetes TCP.
    pub fn read_from<R: Read>(reader: &mut R) -> Result<Self, HttpParseError> {
        let mut buffer = Vec::with_capacity(1024);
        let mut chunk = [0_u8; 512];
        let header_end_pos = loop {
            if let Some(pos) = find_header_delimiter(&buffer) {
                break pos;
            }
            if buffer.len() >= MAX_HEADER_BYTES {
                return Err(HttpParseError::MalformedHeaders(
                    "Se superó el límite de 16 KiB sin encontrar \\r\\n\\r\\n".to_string(),
                ));
            }
            let bytes_read = reader.read(&mut chunk)?;
            if bytes_read == 0 {
                if buffer.is_empty() {
                    return Err(HttpParseError::EmptyConnection);
                }
                return Err(HttpParseError::MalformedHeaders(
                    "Fin de stream inesperado leyendo cabeceras".to_string(),
                ));
            }
            buffer.extend_from_slice(&chunk[..bytes_read]);
        };

        let header_bytes = &buffer[..header_end_pos];
        let body_start = header_end_pos + 4; // salta "\r\n\r\n"

        let header_str = std::str::from_utf8(header_bytes)
            .map_err(|_| HttpParseError::MalformedHeaders("Cabeceras no son UTF-8".to_string()))?;

        let mut lines = header_str.split("\r\n");
        let request_line = lines.next().ok_or_else(|| {
            HttpParseError::InvalidRequestLine("Petición sin primera línea".to_string())
        })?;

        let (method, raw_target) = parse_request_line(request_line)?;
        let (path, query_params) = split_path_and_query(raw_target);

        let mut headers = HashMap::new();
        for line in lines {
            if line.is_empty() {
                continue;
            }
            let Some((name, val)) = line.split_once(':') else {
                return Err(HttpParseError::MalformedHeaders(format!(
                    "Cabecera sin ':': {line}"
                )));
            };
            headers.insert(name.trim().to_ascii_lowercase(), val.trim().to_string());
        }

        let content_length = match headers.get("content-length") {
            Some(raw_len) => {
                let len = raw_len.parse::<usize>().map_err(|_| {
                    HttpParseError::InvalidContentLength(format!("Valor no numérico: '{raw_len}'"))
                })?;
                if len > MAX_BODY_BYTES {
                    return Err(HttpParseError::InvalidContentLength(format!(
                        "Excede el máximo permitido ({len} > {MAX_BODY_BYTES})"
                    )));
                }
                len
            }
            None => 0,
        };

        let mut body_bytes = Vec::with_capacity(content_length);
        if buffer.len() > body_start {
            let available = &buffer[body_start..];
            let to_copy = available.len().min(content_length);
            body_bytes.extend_from_slice(&available[..to_copy]);
        }

        while body_bytes.len() < content_length {
            let remaining = content_length - body_bytes.len();
            let max_read = remaining.min(chunk.len());
            let n = reader.read(&mut chunk[..max_read])?;
            if n == 0 {
                return Err(HttpParseError::InvalidBody(format!(
                    "Cuerpo truncado: se esperaban {content_length} bytes y llegaron {}",
                    body_bytes.len()
                )));
            }
            body_bytes.extend_from_slice(&chunk[..n]);
        }

        let body = String::from_utf8(body_bytes).map_err(|_| {
            HttpParseError::InvalidBody("El cuerpo no contiene UTF-8 válido".to_string())
        })?;

        Ok(Self {
            method,
            path,
            query_params,
            headers,
            body,
        })
    }

    /// Obtiene un parámetro de la query string por nombre.
    #[must_use]
    pub fn query_param(&self, key: &str) -> Option<&str> {
        self.query_params.get(key).map(String::as_str)
    }

    /// Obtiene una cabecera HTTP (insensible a mayúsculas/minúsculas).
    #[must_use]
    pub fn header(&self, key: &str) -> Option<&str> {
        self.headers
            .get(&key.to_ascii_lowercase())
            .map(String::as_str)
    }
}

/// Respuesta HTTP/1.1 lista para serializarse sobre el socket TCP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status_code: u16,
    pub reason_phrase: &'static str,
    pub content_type: &'static str,
    pub body: String,
}

impl HttpResponse {
    /// Respuesta `200 OK` con cuerpo `application/json`.
    #[must_use]
    pub fn ok_json(body: String) -> Self {
        Self {
            status_code: 200,
            reason_phrase: "OK",
            content_type: "application/json; charset=utf-8",
            body,
        }
    }

    /// Respuesta `201 Created` con cuerpo `application/json`.
    #[must_use]
    pub fn created_json(body: String) -> Self {
        Self {
            status_code: 201,
            reason_phrase: "Created",
            content_type: "application/json; charset=utf-8",
            body,
        }
    }

    /// Respuesta `200 OK` con cuerpo `text/csv` para descarga de telemetría.
    #[must_use]
    pub fn ok_csv(csv_body: String) -> Self {
        Self {
            status_code: 200,
            reason_phrase: "OK",
            content_type: "text/csv; charset=utf-8",
            body: csv_body,
        }
    }

    /// Respuesta `204 No Content` para preflight CORS (`OPTIONS`).
    #[must_use]
    pub fn no_content() -> Self {
        Self {
            status_code: 204,
            reason_phrase: "No Content",
            content_type: "text/plain; charset=utf-8",
            body: String::new(),
        }
    }

    /// Respuesta `400 Bad Request` con detalle de error en JSON.
    #[must_use]
    pub fn bad_request(message: &str) -> Self {
        Self {
            status_code: 400,
            reason_phrase: "Bad Request",
            content_type: "application/json; charset=utf-8",
            body: format_error_json(message),
        }
    }

    /// Respuesta `404 Not Found` con detalle de error en JSON.
    #[must_use]
    pub fn not_found(message: &str) -> Self {
        Self {
            status_code: 404,
            reason_phrase: "Not Found",
            content_type: "application/json; charset=utf-8",
            body: format_error_json(message),
        }
    }

    /// Respuesta `405 Method Not Allowed` con detalle de error en JSON.
    #[must_use]
    pub fn method_not_allowed(message: &str) -> Self {
        Self {
            status_code: 405,
            reason_phrase: "Method Not Allowed",
            content_type: "application/json; charset=utf-8",
            body: format_error_json(message),
        }
    }

    /// Serializa la respuesta completa al formato de cable HTTP/1.1 incluyendo cabeceras CORS.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let content_len = self.body.len();
        let head = format!(
            "HTTP/1.1 {} {}\r\n\
             Content-Type: {}\r\n\
             Content-Length: {}\r\n\
             Access-Control-Allow-Origin: *\r\n\
             Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
             Access-Control-Allow-Headers: Content-Type, X-User-Name\r\n\
             Connection: close\r\n\
             \r\n",
            self.status_code, self.reason_phrase, self.content_type, content_len
        );
        let mut out = Vec::with_capacity(head.len() + content_len);
        out.extend_from_slice(head.as_bytes());
        out.extend_from_slice(self.body.as_bytes());
        out
    }

    /// Escribe la respuesta completa en un stream `Write` y fuerza el vaciado del buffer.
    pub fn write_to<W: Write>(&self, writer: &mut W) -> std::io::Result<()> {
        let bytes = self.to_bytes();
        writer.write_all(&bytes)?;
        writer.flush()
    }
}

fn format_error_json(message: &str) -> String {
    let json = common::json::Json::Obj(vec![(
        "error".to_string(),
        common::json::Json::string(message),
    )]);
    json.to_string()
}

fn find_header_delimiter(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn parse_request_line(line: &str) -> Result<(HttpMethod, &str), HttpParseError> {
    let mut parts = line.split_whitespace();
    let Some(method_str) = parts.next() else {
        return Err(HttpParseError::InvalidRequestLine(line.to_string()));
    };
    let Some(target) = parts.next() else {
        return Err(HttpParseError::InvalidRequestLine(line.to_string()));
    };
    let Some(version) = parts.next() else {
        return Err(HttpParseError::InvalidRequestLine(line.to_string()));
    };
    if !version.starts_with("HTTP/1.") {
        return Err(HttpParseError::InvalidRequestLine(line.to_string()));
    }
    let method = HttpMethod::parse(method_str)?;
    Ok((method, target))
}

fn split_path_and_query(target: &str) -> (String, HashMap<String, String>) {
    let mut params = HashMap::new();
    let Some((raw_path, raw_query)) = target.split_once('?') else {
        return (target.to_string(), params);
    };

    for pair in raw_query.split('&') {
        if pair.is_empty() {
            continue;
        }
        if let Some((k, v)) = pair.split_once('=') {
            params.insert(percent_decode(k), percent_decode(v));
        } else {
            params.insert(percent_decode(pair), String::new());
        }
    }

    (raw_path.to_string(), params)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hi = (bytes[i + 1] as char).to_digit(16);
                let lo = (bytes[i + 2] as char).to_digit(16);
                if let (Some(h), Some(l)) = (hi, lo) {
                    out.push(((h << 4) | l) as u8);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Lector de prueba que simula fragmentación arbitraria en la red TCP,
    /// entregando a lo sumo `chunk_size` bytes por cada llamada a `read()`.
    struct FragmentedReader {
        data: Vec<u8>,
        pos: usize,
        chunk_size: usize,
    }

    impl FragmentedReader {
        fn new(raw: &str, chunk_size: usize) -> Self {
            Self {
                data: raw.as_bytes().to_vec(),
                pos: 0,
                chunk_size: chunk_size.max(1),
            }
        }
    }

    impl Read for FragmentedReader {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.pos >= self.data.len() {
                return Ok(0);
            }
            let remaining = self.data.len() - self.pos;
            let n = remaining.min(buf.len()).min(self.chunk_size);
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }

    #[test]
    fn test_parse_get_with_query_params() {
        let raw = "GET /api/rooms/RX-4829/telemetry?since=42&epoch=2&user=Operador%201 HTTP/1.1\r\n\
                   Host: localhost:3000\r\n\
                   \r\n";
        let mut cursor = Cursor::new(raw.as_bytes());
        let req = HttpRequest::read_from(&mut cursor).expect("Debe parsear GET válido");

        assert_eq!(req.method, HttpMethod::Get);
        assert_eq!(req.path, "/api/rooms/RX-4829/telemetry");
        assert_eq!(req.query_param("since"), Some("42"));
        assert_eq!(req.query_param("epoch"), Some("2"));
        assert_eq!(req.query_param("user"), Some("Operador 1"));
        assert!(req.body.is_empty());
    }

    #[test]
    fn test_parse_post_fragmented_tcp_stream() {
        let body = r#"{"reactor_type":"cstr","seed":12345}"#;
        let raw = format!(
            "POST /api/rooms HTTP/1.1\r\n\
             Host: localhost:3000\r\n\
             Content-Type: application/json\r\n\
             Content-Length: {}\r\n\
             \r\n\
             {}",
            body.len(),
            body
        );

        // Simulamos paquetes TCP llegando de a 3 bytes por llamada a `read`
        let mut reader = FragmentedReader::new(&raw, 3);
        let req = HttpRequest::read_from(&mut reader).expect("Debe reconstruir fragmentos TCP");

        assert_eq!(req.method, HttpMethod::Post);
        assert_eq!(req.path, "/api/rooms");
        assert_eq!(req.header("Content-Type"), Some("application/json"));
        assert_eq!(req.body, body);
    }

    #[test]
    fn test_parse_options_cors_preflight_and_serialize_response() {
        let raw = "OPTIONS /api/rooms/A1B2/command HTTP/1.1\r\n\
                   Origin: http://localhost:8080\r\n\
                   Access-Control-Request-Method: POST\r\n\
                   \r\n";
        let mut cursor = Cursor::new(raw.as_bytes());
        let req = HttpRequest::read_from(&mut cursor).expect("Debe parsear OPTIONS");
        assert_eq!(req.method, HttpMethod::Options);

        let resp = HttpResponse::no_content();
        let wire = String::from_utf8(resp.to_bytes()).expect("Respuesta UTF-8");
        assert!(wire.starts_with("HTTP/1.1 204 No Content\r\n"));
        assert!(wire.contains("Access-Control-Allow-Origin: *\r\n"));
        assert!(wire.contains("Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n"));
    }
}
