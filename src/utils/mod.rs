//! Utilidades generales.

pub mod actualizacion;
pub mod asociaciones;
pub mod barra_tareas;
pub mod carpeta;
pub mod controles_media;
pub mod diagnostico;
#[cfg(windows)]
pub mod dialogo;
pub mod energia;
pub mod enlace;
pub mod formatear;
pub mod guardar;
#[cfg(windows)]
pub mod instalador;
pub mod instancia;
#[cfg(target_os = "linux")]
pub mod mpris;
pub mod observador;
pub mod persistencia;
#[cfg(windows)]
pub mod registro;
pub mod seleccionar;
pub mod ventana;
pub mod ventana_comun;
