//! Constantes y utilidades de ventana sin tipos de framework.

/// Ancho mínimo de la ventana principal; coincide con el `window_min_size` de
/// `main`. Un gestor de ventanas puede aceptar un tamaño menor por vía
/// programática, así que también se acota al restaurar.
pub const ANCHO_MINIMO_VENTANA: f32 = 760.0;

/// Alto mínimo de la ventana principal.
pub const ALTO_MINIMO_VENTANA: f32 = 600.0;

/// ¿Estamos bajo WSLg (WSL2 con soporte gráfico)?
///
/// WSLg no es GNOME ni KDE: el compositor es Weston dentro de la *system
/// distro* y el marco de cada ventana lo pinta Windows (RAIL/RDP). Por eso
/// `XDG_CURRENT_DESKTOP` suele faltar.
#[cfg(target_os = "linux")]
pub fn en_wslg() -> bool {
    std::env::var_os("WSL_DISTRO_NAME").is_some() || std::path::Path::new("/mnt/wslg").exists()
}

/// Icono maestro decodificado para la plataforma que lo pide como imagen.
pub fn icono_app() -> Option<image::RgbaImage> {
    let imagen = image::load_from_memory(crate::recursos::ICONO_APP).ok()?;
    Some(imagen.to_rgba8())
}
