/// Valor JSON. Los números conservan su texto original para no perder
/// precisión en enteros grandes (`u64`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

pub(crate) type Fields = Vec<(String, Json)>;

impl Json {
    pub(crate) fn parse(src: &str) -> Result<Json, String> {
        Parser::parse(src)
    }

    pub(crate) fn from_f64(v: f64) -> Json {
        if v.is_finite() {
            // {:?} siempre produce un número JSON válido (1.0, 1e-7, ...) y evitar NaN, inf, -inf
            Json::Number(format!("{:?}", v))
        } else {
            Json::Null
        }
    }

    pub(crate) fn from_u64(v: u64) -> Json {
        Json::Number(v.to_string())
    }

    pub(crate) fn string(s: &str) -> Json {
        Json::Str(s.to_string())
    }

    fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Number(n) => out.push_str(n),
            Json::Str(s) => write_string(s, out),
            Json::Arr(items) => {
                out.push('[');
                for (i, it) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    it.write(out);
                }
                out.push(']');
            }
            Json::Obj(fields) => {
                out.push('{');
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_string(k, out);
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }
}

impl std::fmt::Display for Json {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut a_string = String::new();
        self.write(&mut a_string);
        f.write_str(&a_string)
    }
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

const MAX_DEPTH: usize = 128;

struct Parser {
    characters: Vec<char>,
    i: usize,
}

impl Parser {
    fn parse(src: &str) -> Result<Json, String> {
        let mut p = Parser {
            characters: src.chars().collect(),
            i: 0,
        };
        let v = p.value(0)?;
        p.ws();
        if p.i < p.characters.len() {
            return p.err("Contenido inesperado después del valor JSON");
        }
        Ok(v)
    }

    fn peek(&self) -> Option<char> {
        self.characters.get(self.i).copied()
    }

    fn err<T>(&self, msg: &str) -> Result<T, String> {
        Err(format!("{} (posición {})", msg, self.i))
    }

    fn ws(&mut self) {
        // end of text
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.i += 1;
        }
    }

    fn expect_lit(&mut self, lit: &str, val: Json) -> Result<Json, String> {
        for ch in lit.chars() {
            if self.peek() != Some(ch) {
                return self.err("Literal inválido");
            }
            self.i += 1;
        }
        Ok(val)
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > MAX_DEPTH {
            return self.err("Anidamiento demasiado profundo");
        }
        self.ws();
        match self.peek() {
            None => self.err("Fin de entrada inesperado"),
            Some('n') => self.expect_lit("null", Json::Null),
            Some('t') => self.expect_lit("true", Json::Bool(true)),
            Some('f') => self.expect_lit("false", Json::Bool(false)),
            Some('"') => Ok(Json::Str(self.string()?)),
            Some('[') => self.array(depth),
            Some('{') => self.object(depth),
            Some(c) if c == '-' || c.is_ascii_digit() => self.number(),
            Some(_) => self.err("Carácter inesperado"),
        }
    }

    fn array(&mut self, depth: usize) -> Result<Json, String> {
        self.i += 1; // '['
        let mut items = Vec::new();
        self.ws();
        if self.peek() == Some(']') {
            self.i += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            self.ws();
            match self.peek() {
                Some(',') => self.i += 1,
                Some(']') => {
                    self.i += 1;
                    return Ok(Json::Arr(items));
                }
                _ => return self.err("Se esperaba ',' o ']'"),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, String> {
        self.i += 1; // '{'
        let mut fields = Vec::new();
        self.ws();
        if self.peek() == Some('}') {
            self.i += 1;
            return Ok(Json::Obj(fields));
        }
        loop {
            self.ws();
            if self.peek() != Some('"') {
                return self.err("Se esperaba una clave string");
            }
            let key = self.string()?;
            self.ws();
            if self.peek() != Some(':') {
                return self.err("Se esperaba ':'");
            }
            self.i += 1;
            let val = self.value(depth + 1)?;
            fields.push((key, val));
            self.ws();
            match self.peek() {
                Some(',') => self.i += 1,
                Some('}') => {
                    self.i += 1;
                    return Ok(Json::Obj(fields));
                }
                _ => return self.err("Se esperaba ',' o '}'"),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let mut n = 0u32;
        for _ in 0..4 {
            let d = match self.peek().and_then(|c| c.to_digit(16)) {
                Some(d) => d,
                None => return self.err("Secuencia \\u inválida"),
            };
            n = n * 16 + d;
            self.i += 1;
        }
        Ok(n)
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1; // '"'
        let mut s = String::new();
        loop {
            let c = match self.peek() {
                Some(c) => c,
                None => return self.err("String sin cerrar"),
            };
            self.i += 1;
            match c {
                '"' => return Ok(s),
                '\\' => {
                    let e = match self.peek() {
                        Some(e) => e,
                        None => return self.err("Escape incompleto"),
                    };
                    self.i += 1;
                    match e {
                        '"' => s.push('"'),
                        '\\' => s.push('\\'),
                        '/' => s.push('/'),
                        'b' => s.push('\u{08}'),
                        'f' => s.push('\u{0C}'),
                        'n' => s.push('\n'),
                        'r' => s.push('\r'),
                        't' => s.push('\t'),
                        'u' => {
                            let hi = self.hex4()?;
                            let cp = if (0xD800..0xDC00).contains(&hi) {
                                // par sustituto: debe seguir \uDC00..DFFF
                                if self.peek() == Some('\\')
                                    && self.characters.get(self.i + 1) == Some(&'u')
                                {
                                    self.i += 2;
                                    let lo = self.hex4()?;
                                    if !(0xDC00..0xE000).contains(&lo) {
                                        return self.err("Par sustituto inválido");
                                    }
                                    0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)
                                } else {
                                    return self.err("Par sustituto incompleto");
                                }
                            } else if (0xDC00..0xE000).contains(&hi) {
                                return self.err("Sustituto bajo sin sustituto alto");
                            } else {
                                hi
                            };
                            match char::from_u32(cp) {
                                Some(ch) => s.push(ch),
                                None => return self.err("Código Unicode inválido"),
                            }
                        }
                        _ => return self.err("Escape inválido"),
                    }
                }
                c if (c as u32) < 0x20 => return self.err("Carácter de control en string"),
                c => s.push(c),
            }
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.i;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.i += 1;
        }
        self.i - start
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.i;
        if self.peek() == Some('-') {
            self.i += 1;
        }
        match self.peek() {
            Some('0') => self.i += 1,
            Some(c) if c.is_ascii_digit() => {
                self.digits();
            }
            _ => return self.err("Número inválido"),
        }
        if self.peek() == Some('.') {
            self.i += 1;
            if self.digits() == 0 {
                return self.err("Número inválido: faltan dígitos tras '.'");
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.i += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.i += 1;
            }
            if self.digits() == 0 {
                return self.err("Número inválido: exponente sin dígitos");
            }
        }
        Ok(Json::Number(
            self.characters[start..self.i].iter().collect(),
        ))
    }
}
