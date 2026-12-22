//! Letras desde LRCLib: modelo, parser LRC, cliente HTTP, caché y servicio.
//!
//! Módulo sin UI: `app` orquesta las búsquedas en segundo plano y las vistas
//! solo consumen el [`modelo::Letra`] ya resuelto.

pub mod cache;
pub mod lrc;
pub mod lrclib;
pub mod modelo;
pub mod servicio;
