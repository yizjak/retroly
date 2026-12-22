//! Arranque común de ambos shells: instancia única, datos y ajustes.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use crate::ajustes::Ajustes;

/// Datos del proceso que no dependen del framework de UI.
pub struct Proceso {
    pub rutas: Vec<PathBuf>,
    pub receptor_archivos: Option<Receiver<Vec<PathBuf>>>,
}

/// Instala el hook de pánico, atiende la instancia única y abre el buzón de
/// archivos. Devuelve `None` si ya había otra instancia y esta debe terminar.
pub fn preparar_proceso() -> Option<Proceso> {
    crate::utils::diagnostico::instalar_panico();

    let rutas = crate::utils::instancia::rutas_de_argv();
    if crate::utils::instancia::ceder_a_instancia_existente(&rutas) {
        return None;
    }

    let receptor_archivos = crate::utils::instancia::iniciar_servidor_archivos();
    Some(Proceso {
        rutas,
        receptor_archivos,
    })
}

/// Aplica un reseteo diferido, migra datos antiguos y registra el arranque en
/// el log. Debe llamarse antes de leer ajustes o índice.
pub fn preparar_almacenamiento() {
    let reseteado = crate::utils::persistencia::aplicar_reseteo();
    if !reseteado {
        crate::utils::persistencia::migrar_datos_anteriores();
    }
    crate::utils::diagnostico::arranque();
}

/// Carga los ajustes y fija el idioma efectivo antes del primer render.
pub fn cargar_ajustes() -> Ajustes {
    // En instalaciones mínimas de Linux (WSL) no existe `~/Music`; se crea para
    // que «Carpeta del usuario» esté disponible en la bienvenida y ajustes.
    #[cfg(target_os = "linux")]
    {
        let ruta = crate::ajustes::carpeta_musica_por_defecto();
        if !ruta.as_os_str().is_empty() && ruta != std::path::Path::new(".") && !ruta.is_dir() {
            if let Err(error) = std::fs::create_dir_all(&ruta) {
                crate::utils::diagnostico::anotar(&format!(
                    "carpeta por defecto {}: {error}",
                    ruta.display()
                ));
            }
        }
    }
    let ajustes = crate::ajustes::cargar();
    crate::idioma::fijar(ajustes.idioma.resolver());
    ajustes
}

/// Deja constancia de las carpetas y re-registra las asociaciones de archivo.
pub fn registrar_integracion(ajustes: &Ajustes) {
    crate::utils::diagnostico::ajustes(ajustes);

    if ajustes.asociar_archivos && !crate::utils::asociaciones::empaquetado() {
        if let Err(error) = crate::utils::asociaciones::registrar() {
            crate::utils::diagnostico::anotar(&format!("asociaciones: {error:#}"));
        }
    }
}
