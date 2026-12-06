const ENV_PORT_KEY: &str = "PORT";
const DEFAULT_PORT: &str = "3000";
const BIND_HOST: &str = "0.0.0.0";

fn resolve_port() -> String {
    match std::env::var(ENV_PORT_KEY) {
        Ok(val) if !val.trim().is_empty() => val.trim().to_string(),
        _ => DEFAULT_PORT.to_string(),
    }
}

fn main() {
    let port = resolve_port();
    let addr = format!("{BIND_HOST}:{port}");
    println!("Servidor PipeSplash HTTP/1.1 escuchando en http://{addr}");
    println!("Sala por defecto activa: #A1B2");

    if let Err(err) = server::run_server(&addr) {
        eprintln!("Error fatal en el servidor HTTP: {err}");
        std::process::exit(1);
    }
}
