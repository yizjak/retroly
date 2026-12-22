//! Componentes base de Retroly sobre GPUI y `gpui-base` (fase 3).
//!
//! - [`tokens`]: colores, tipografía y medidas traducidos a GPUI.
//! - [`pintura`]: siluetas y marcos pixelados alineados a la rejilla.
//! - [`foco`]: modo teclado y anillo de foco.
//! - [`controles`]: `BotonRetro`, `BotonPixelado`, `Interruptor` y tooltip.
//! - [`campo`]: campo de texto sobre `Input` de `gpui-base`.
//! - [`deslizador`]: deslizadores de seek y volumen.
//! - [`overlays`]: modales, confirmación, menús, submenús y desplegables.
//! - [`scroll`]: lista virtual, rueda suave, barra de scroll y sombras.
//! - [`interaccion`]: selección múltiple, reordenación, marquesina y avisos.

pub mod campo;
pub mod controles;
pub mod deslizador;
pub mod foco;
pub mod interaccion;
pub mod overlays;
pub mod pintura;
pub mod scroll;
pub mod tokens;
