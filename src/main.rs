//! Punto de entrada: abre la ventana principal del shell GPUI.

// En release para Windows no se abre la consola; en debug se conserva para
// ver logs y panics en la terminal.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod actualizacion;
mod ajustes;
mod arranque;
mod coleccion;
mod comps;
mod ui;
mod idioma;
mod letras;
mod paleta_album;
mod play;
mod recursos;
mod sesion;
mod tema;
mod utils;

fn main() {
    utils::ventana::preparar_backend_linux();

    let Some(proceso) = arranque::preparar_proceso() else {
        return;
    };

    gpui_platform::application()
        .with_assets(ui::activos::Activos)
        .run(move |cx| ui::arranque::iniciar(cx, proceso));
}
