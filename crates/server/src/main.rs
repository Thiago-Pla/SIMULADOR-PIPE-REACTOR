const ENV_HOST_KEY: &str = "HOST";
const ENV_PORT_KEY: &str = "PORT";
const DEFAULT_HOST: &str = "0.0.0.0";
const DEFAULT_PORT: &str = "3000";

fn resolve_env_or(key: &str, default: &str) -> String {
    match std::env::var(key) {
        Ok(val) if !val.trim().is_empty() => val.trim().to_string(),
        _ => default.to_string(),
    }
}

fn main() {
    let host = resolve_env_or(ENV_HOST_KEY, DEFAULT_HOST);
    let port = resolve_env_or(ENV_PORT_KEY, DEFAULT_PORT);
    let addr = format!("{host}:{port}");
    println!("Servidor HTTP/1.1 en http://{addr}");

    if let Err(err) = server::run_server(&addr) {
        eprintln!("Error en el servidor: {err}");
        std::process::exit(1);
    }
}
