//! Apertura de enlaces en el navegador del sistema.
//!
//! La apertura se hace en un hilo aparte: en Windows `ShellExecuteW` puede
//! bombear mensajes y reentrar la UI de kael si se llama desde un listener de
//! clic, lo que acaba en un pánico de «cannot update while already being
//! updated». En Linux `xdg-open` puede tardar en lanzar el navegador.

/// Abre `url` con la aplicación predeterminada del sistema.
pub fn abrir(url: &str) {
    let url = url.to_string();
    std::thread::spawn(move || abrir_bloqueante(&url));
}

#[cfg(target_os = "windows")]
fn abrir_bloqueante(url: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::HSTRING;

    let operacion = HSTRING::from("open");
    let destino = HSTRING::from(url);
    let vacio = HSTRING::from("");

    // SAFETY: los HSTRING viven hasta después de la llamada y `ShellExecuteW`
    // no retiene los punteros.
    unsafe {
        let _ = ShellExecuteW(None, &operacion, &destino, &vacio, &vacio, SW_SHOWNORMAL);
    }
}

#[cfg(target_os = "linux")]
fn abrir_bloqueante(url: &str) {
    use std::process::Command;

    // `xdg-open` es el estándar del escritorio y `gio open` (GLib) cubre las
    // instalaciones mínimas que no lo traen. Se espera al proceso: ambos
    // vuelven enseguida, después de lanzar el navegador.
    let mut ultimo_fallo = None;

    for (programa, argumentos) in [("xdg-open", vec![url]), ("gio", vec!["open", url])] {
        match Command::new(programa).args(&argumentos).status() {
            Ok(estado) if estado.success() => return,
            Ok(estado) => ultimo_fallo = Some(format!("{programa} terminó con {estado}")),
            Err(error) => ultimo_fallo = Some(format!("{programa}: {error}")),
        }
    }

    if let Some(fallo) = ultimo_fallo {
        crate::utils::diagnostico::anotar(&format!("abrir enlace: {fallo}"));
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn abrir_bloqueante(_url: &str) {
    // TODO(fase4): `open` en macOS.
}
