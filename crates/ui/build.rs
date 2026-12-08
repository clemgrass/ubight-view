//! Compila los `.slint` de la UI a Rust.

fn main() {
    if let Err(error) = slint_build::compile("ui/main.slint") {
        // Un build script avisa de su fallo saliendo con error: cargo muestra
        // este mensaje y corta la compilación.
        eprintln!("no se pudo compilar ui/main.slint: {error}");
        std::process::exit(1);
    }
}
