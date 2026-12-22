//! Formateo de duraciones, frecuencias y plurales.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::idioma::{Clave, Idioma, actual, texto_en};

/// Formatea una duración como `m:ss` u `h:mm:ss`.
pub fn duracion(d: Duration) -> String {
    let segundos = d.as_secs();
    let horas = segundos / 3600;
    let minutos = (segundos % 3600) / 60;
    let seg = segundos % 60;

    if horas > 0 {
        format!("{}:{:02}:{:02}", horas, minutos, seg)
    } else {
        format!("{}:{:02}", minutos, seg)
    }
}

/// Formatea una frecuencia de muestreo (Hz) como `44.1K`, `48K` o `22.05K`.
pub fn frecuencia(hz: u32) -> String {
    let miles = hz / 1000;
    let resto = hz % 1000;

    if resto == 0 {
        format!("{}K", miles)
    } else {
        let decimales = format!("{:03}", resto);
        let decimales = decimales.trim_end_matches('0');

        format!("{}.{}K", miles, decimales)
    }
}

/// Formatea un recuento como `999`, `1K`, `1,3K`, `2M`… para que no ocupe tanto.
pub fn recuento(cantidad: usize) -> String {
    if cantidad < 1000 {
        return cantidad.to_string();
    }
    let unidades = ["K", "M", "G", "T", "P", "E"];
    let mut valor = cantidad as f64 / 1000.0;
    let mut unidad = 0;
    while valor >= 999.95 && unidad + 1 < unidades.len() {
        valor /= 1000.0;
        unidad += 1;
    }
    let decimas = (valor * 10.0).round() as u64;
    let entero = decimas / 10;
    let decimal = decimas % 10;
    let sufijo = unidades[unidad];
    if decimal == 0 {
        format!("{entero}{sufijo}")
    } else {
        format!("{entero},{decimal}{sufijo}")
    }
}

/// Formatea el tiempo de un escaneo como `42s` o `1min 40s`.
pub fn duracion_escaneo(duracion: Duration) -> String {
    let total = (duracion.as_secs_f64().round() as u64).max(1);
    let minutos = total / 60;
    let segundos = total % 60;
    if minutos == 0 {
        format!("{total}s")
    } else if segundos == 0 {
        format!("{minutos}min")
    } else {
        format!("{minutos}min {segundos}s")
    }
}

/// Devuelve `1 pista` o `N pistas` en el idioma activo.
pub fn plural(cantidad: usize, singular: Clave, plural: Clave) -> String {
    plural_en(cantidad, singular, plural, actual())
}

/// Marca de tiempo para nombres de archivo (`AAAA-MM-DD_HH-MM-SS`, UTC).
///
/// Se usa en los respaldos de favoritos y listas hechos antes de resetear.
pub fn marca_tiempo_archivo() -> String {
    let segundos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duracion| duracion.as_secs())
        .unwrap_or(0);
    let dias = (segundos / 86_400) as i64;
    let resto = segundos % 86_400;
    let (anio, mes, dia) = fecha_civil(dias);
    let hora = resto / 3_600;
    let minuto = (resto % 3_600) / 60;
    let segundo = resto % 60;

    format!("{anio:04}-{mes:02}-{dia:02}_{hora:02}-{minuto:02}-{segundo:02}")
}

/// Convierte días desde la época UNIX en `(año, mes, día)`.
///
/// Es el algoritmo civil de Howard Hinnant, sin depender de una crate de
/// fechas.
pub(crate) fn fecha_civil(dias: i64) -> (i64, u32, u32) {
    let z = dias + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let anio = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let anio = anio + i64::from(mes <= 2);

    (anio, mes, dia)
}

/// Variante de [`plural`] con el idioma explícito, para pruebas.
pub fn plural_en(
    cantidad: usize,
    singular: Clave,
    plural: Clave,
    idioma: Idioma,
) -> String {
    let etiqueta = texto_en(if cantidad == 1 { singular } else { plural }, idioma);
    format!("{cantidad} {etiqueta}")
}

#[cfg(test)]
mod pruebas {
    use super::{duracion_escaneo, frecuencia, plural_en, recuento};
    use crate::idioma::{Clave, Idioma};
    use std::time::Duration;

    #[test]
    fn formatea_duraciones_de_escaneo() {
        assert_eq!(duracion_escaneo(Duration::from_millis(400)), "1s");
        assert_eq!(duracion_escaneo(Duration::from_secs(42)), "42s");
        assert_eq!(duracion_escaneo(Duration::from_secs(60)), "1min");
        assert_eq!(duracion_escaneo(Duration::from_secs(100)), "1min 40s");
        assert_eq!(duracion_escaneo(Duration::from_secs(3_661)), "61min 1s");
    }

    #[test]
    fn formatea_recuentos_abreviados() {
        assert_eq!(recuento(0), "0");
        assert_eq!(recuento(999), "999");
        assert_eq!(recuento(1000), "1K");
        assert_eq!(recuento(1300), "1,3K");
        assert_eq!(recuento(1250), "1,3K");
        assert_eq!(recuento(999_999), "1M");
        assert_eq!(recuento(2_000_000), "2M");
    }

    #[test]
    fn formatea_frecuencias_de_muestreo() {
        assert_eq!(frecuencia(48_000), "48K");
        assert_eq!(frecuencia(44_100), "44.1K");
        assert_eq!(frecuencia(22_050), "22.05K");
        assert_eq!(frecuencia(96_000), "96K");
    }

    #[test]
    fn usa_el_singular_solo_con_uno() {
        assert_eq!(
            plural_en(0, Clave::PistaSingular, Clave::PistaPlural, Idioma::Espanol),
            "0 pistas"
        );
        assert_eq!(
            plural_en(1, Clave::PistaSingular, Clave::PistaPlural, Idioma::Espanol),
            "1 pista"
        );
        assert_eq!(
            plural_en(2, Clave::PistaSingular, Clave::PistaPlural, Idioma::Espanol),
            "2 pistas"
        );
        assert_eq!(
            plural_en(0, Clave::PistaSingular, Clave::PistaPlural, Idioma::Ingles),
            "0 tracks"
        );
        assert_eq!(
            plural_en(1, Clave::PistaSingular, Clave::PistaPlural, Idioma::Ingles),
            "1 track"
        );
        assert_eq!(
            plural_en(2, Clave::CancionSingular, Clave::CancionPlural, Idioma::Ingles),
            "2 songs"
        );
    }
}
