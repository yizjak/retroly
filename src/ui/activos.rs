//! Fuente de activos del shell GPUI: los bytes viven en `crate::recursos`.

use std::borrow::Cow;

use anyhow::Result;
use gpui::{AssetSource, SharedString};

pub struct Activos;

impl AssetSource for Activos {
    fn load(&self, ruta: &str) -> Result<Option<Cow<'static, [u8]>>> {
        crate::recursos::cargar(ruta)
    }

    fn list(&self, _ruta: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
