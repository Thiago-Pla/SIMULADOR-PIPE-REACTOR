//! Parseo de argumentos a mano.

pub const USAGE: &str = "uso: pipesplash-cli <step|sweep|zn> [opciones]\n\
  step  --sp <K> --kp <f> --ti <s> --td <s> --seed <n>\n\
  sweep --from <0..1> --to <0..1> --rate <1/s>\n\
  zn";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Step,
    Sweep,
    Zn,
}

/// TODO(B): parsear también las opciones de cada subcomando.
pub fn parse(argv: &[String]) -> Result<Command, String> {
    match argv.first().map(String::as_str) {
        Some("step") => Ok(Command::Step),
        Some("sweep") => Ok(Command::Sweep),
        Some("zn") => Ok(Command::Zn),
        Some(other) => Err(format!("subcomando desconocido: {other}")),
        None => Err("falta el subcomando".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconoce_subcomandos() {
        assert_eq!(parse(&["step".into()]), Ok(Command::Step));
        assert!(parse(&[]).is_err());
        assert!(parse(&["x".into()]).is_err());
    }
}
