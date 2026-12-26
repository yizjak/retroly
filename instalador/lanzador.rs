//! Lanzador del instalador de Windows: incrusta el MSI, lo extrae a un
//! temporal y lo ejecuta con `msiexec`.
//!
//! - Sin argumentos (doble clic): `msiexec /i <msi>` con el asistente completo.
//! - `/quiet` (o `/silent`, `/qn`): `msiexec /i <msi> /qn /norestart`, para el
//!   actualizador de la app; devuelve el código de salida de `msiexec`.
//!
//! Se compila con `rustc --edition 2021 -O instalador\lanzador.rs` y
//! `RETROLY_MSI` apuntando al MSI ya generado (lo hace `scripts\instalador.ps1`).

#![windows_subsystem = "windows"]

use std::env;
use std::fs;
use std::process::Command;

const MSI: &[u8] = include_bytes!(env!("RETROLY_MSI"));

fn main() {
    let silencioso = env::args().skip(1).any(|argumento| {
        matches!(
            argumento.to_ascii_lowercase().as_str(),
            "/quiet" | "-quiet" | "/silent" | "-silent" | "/qn"
        )
    });

    let ruta = env::temp_dir().join(format!("retroly_instalador_{}.msi", std::process::id()));
    if fs::write(&ruta, MSI).is_err() {
        std::process::exit(1);
    }

    let mut comando = Command::new("msiexec.exe");
    comando.arg("/i").arg(&ruta);
    if silencioso {
        comando.args(["/qn", "/norestart"]);
    }
    let codigo = match comando.status() {
        Ok(estado) => estado.code().unwrap_or(1),
        Err(_) => 1,
    };
    let _ = fs::remove_file(&ruta);
    std::process::exit(codigo);
}
