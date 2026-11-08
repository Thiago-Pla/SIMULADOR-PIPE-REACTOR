//! Punto de entrada del servidor multijugador HTTP/1.1 de PipeSplash.

fn main() {
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let addr = format!("0.0.0.0:{port}");
    println!("🚀 Servidor PipeSplash HTTP/1.1 escuchando en http://{addr}");
    println!("   Sala por defecto activa: #A1B2");

    if let Err(err) = server::run_server(&addr) {
        eprintln!("Error fatal en el servidor HTTP: {err}");
        std::process::exit(1);
    }
}

