//! Detección del idioma del sistema operativo.

use super::Idioma;

/// Idioma preferido por el sistema, si es español, inglés o chino.
///
/// `sys-locale` devuelve etiquetas como `es-ES`, `en-US`, `zh-CN` o `C`. Solo
/// interesa el prefijo primario; cualquier otro idioma se ignora para que
/// `Auto` caiga a español.
pub fn sistema() -> Option<Idioma> {
    idioma_de_etiqueta(&sys_locale::get_locale()?)
}

/// Traduce una etiqueta de locale a uno de los idiomas soportados.
fn idioma_de_etiqueta(locale: &str) -> Option<Idioma> {
    let base = locale
        .split(|c: char| !c.is_ascii_alphabetic())
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();

    match base.as_str() {
        "es" => Some(Idioma::Espanol),
        "en" => Some(Idioma::Ingles),
        "zh" => Some(Idioma::Chino),
        _ => None,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_espanol_ingles_y_chino() {
        assert_eq!(idioma_de_etiqueta("es-ES"), Some(Idioma::Espanol));
        assert_eq!(idioma_de_etiqueta("ES"), Some(Idioma::Espanol));
        assert_eq!(idioma_de_etiqueta("en_US.UTF-8"), Some(Idioma::Ingles));
        assert_eq!(idioma_de_etiqueta("en"), Some(Idioma::Ingles));
        assert_eq!(idioma_de_etiqueta("zh-CN"), Some(Idioma::Chino));
        assert_eq!(idioma_de_etiqueta("zh_Hans_CN"), Some(Idioma::Chino));
        assert_eq!(idioma_de_etiqueta("ZH-TW"), Some(Idioma::Chino));
    }

    #[test]
    fn otros_idiomas_quedan_sin_resolver() {
        assert_eq!(idioma_de_etiqueta("fr-FR"), None);
        assert_eq!(idioma_de_etiqueta("de"), None);
        assert_eq!(idioma_de_etiqueta("C"), None);
        assert_eq!(idioma_de_etiqueta(""), None);
    }
}
