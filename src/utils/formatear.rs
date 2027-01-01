//! Formateo de duraciones, frecuencias y plurales.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::idioma::{Clave, Idioma, actual, texto_con_en, texto_en};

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

/// Formatea una frecuencia de muestreo (Hz) como `44.1 kHz`, `48 kHz` o `22.05 kHz`.
pub fn frecuencia_khz(hz: u32) -> String {
    let miles = hz / 1000;
    let resto = hz % 1000;

    if resto == 0 {
        format!("{miles} kHz")
    } else {
        let decimales = format!("{:03}", resto);
        let decimales = decimales.trim_end_matches('0');
        format!("{miles}.{decimales} kHz")
    }
}

/// Formatea un tamaño en bytes como `512 B`, `4,2 MB` o `1,1 GB`.
pub fn tamano_archivo(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    const UNIDADES: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut valor = bytes as f64 / 1024.0;
    let mut unidad = 0;
    while valor >= 1024.0 && unidad + 1 < UNIDADES.len() {
        valor /= 1024.0;
        unidad += 1;
    }
    if valor >= 100.0 {
        format!("{valor:.0} {}", UNIDADES[unidad])
    } else {
        format!("{:.1} {}", valor, UNIDADES[unidad]).replace('.', ",")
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

/// Resumen legible de una duración total en el idioma activo: `42 min`,
/// `1 h 5 min` o `19 h`.
pub fn duracion_resumen(duracion: Duration) -> String {
    duracion_resumen_en(duracion, actual())
}

/// Variante de [`duracion_resumen`] con el idioma explícito, para pruebas.
fn duracion_resumen_en(duracion: Duration, idioma: Idioma) -> String {
    let segundos = duracion.as_secs();
    let horas = segundos / 3600;
    let minutos = (segundos % 3600) / 60;
    if horas > 0 {
        let horas_txt = horas.to_string();
        if minutos > 0 {
            let minutos_txt = minutos.to_string();
            let clave = if horas == 1 {
                Clave::DuracionHoraMinuto
            } else {
                Clave::DuracionHorasMinuto
            };
            texto_con_en(
                clave,
                &[("{horas}", &horas_txt), ("{minutos}", &minutos_txt)],
                idioma,
            )
        } else {
            let clave = if horas == 1 {
                Clave::DuracionHora
            } else {
                Clave::DuracionHoras
            };
            texto_con_en(clave, &[("{horas}", &horas_txt)], idioma)
        }
    } else {
        // Un segundo o más se redondea a 1 min para no mostrar 0 min.
        let minutos = if minutos == 0 && segundos > 0 { 1 } else { minutos };
        let minutos_txt = minutos.to_string();
        texto_con_en(
            Clave::DuracionMinuto,
            &[("{minutos}", &minutos_txt)],
            idioma,
        )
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

/// Día calendario local como `AAAAMMDD`; cambia al llegar la medianoche local.
pub fn dia_local() -> u64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct TiempoSistema {
            anio: u16,
            mes: u16,
            dia_semana: u16,
            dia: u16,
            hora: u16,
            minuto: u16,
            segundo: u16,
            milisegundo: u16,
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLocalTime(tiempo: *mut TiempoSistema);
        }
        let mut tiempo = TiempoSistema::default();
        // SAFETY: `GetLocalTime` escribe una `SYSTEMTIME` válida en el puntero.
        unsafe { GetLocalTime(&mut tiempo) };
        u64::from(tiempo.anio) * 10_000 + u64::from(tiempo.mes) * 100 + u64::from(tiempo.dia)
    }
    #[cfg(unix)]
    {
        //NoRevisadoLinux: estructura `tm` de glibc/musl; comprobar en Linux/WSLg.
        use std::os::raw::{c_char, c_int, c_long};

        #[repr(C)]
        struct Tm {
            tm_sec: c_int,
            tm_min: c_int,
            tm_hour: c_int,
            tm_mday: c_int,
            tm_mon: c_int,
            tm_year: c_int,
            tm_wday: c_int,
            tm_yday: c_int,
            tm_isdst: c_int,
            tm_gmtoff: c_long,
            tm_zone: *const c_char,
        }
        unsafe extern "C" {
            fn time(ahora: *mut c_long) -> c_long;
            fn localtime_r(ahora: *const c_long, salida: *mut Tm) -> *mut Tm;
        }
        let mut ahora: c_long = 0;
        let mut tm = std::mem::MaybeUninit::<Tm>::uninit();
        let valida = unsafe {
            time(&mut ahora);
            !localtime_r(&ahora, tm.as_mut_ptr()).is_null()
        };
        if valida {
            let tm = unsafe { tm.assume_init() };
            let anio = (i64::from(tm.tm_year) + 1900).max(0) as u64;
            let mes = (tm.tm_mon + 1).max(1) as u64;
            let dia = tm.tm_mday.max(1) as u64;
            anio * 10_000 + mes * 100 + dia
        } else {
            dia_utc()
        }
    }
    #[cfg(not(any(windows, unix)))]
    {
        dia_utc()
    }
}

#[cfg(not(windows))]
fn dia_utc() -> u64 {
    let segundos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (anio, mes, dia) = fecha_civil((segundos / 86_400) as i64);
    anio.max(0) as u64 * 10_000 + u64::from(mes) * 100 + u64::from(dia)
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
    use super::{
        dia_local, duracion_escaneo, duracion_resumen_en, frecuencia_khz, plural_en, recuento,
        tamano_archivo,
    };
    use crate::idioma::{Clave, Idioma};
    use std::time::Duration;

    #[test]
    fn el_dia_local_usa_formato_aaaammdd() {
        let dia = dia_local();
        let anio = dia / 10_000;
        let mes = (dia / 100) % 100;
        let numero = dia % 100;
        assert!((2000..=9999).contains(&anio));
        assert!((1..=12).contains(&mes));
        assert!((1..=31).contains(&numero));
    }

    #[test]
    fn formatea_duraciones_de_escaneo() {
        assert_eq!(duracion_escaneo(Duration::from_millis(400)), "1s");
        assert_eq!(duracion_escaneo(Duration::from_secs(42)), "42s");
        assert_eq!(duracion_escaneo(Duration::from_secs(60)), "1min");
        assert_eq!(duracion_escaneo(Duration::from_secs(100)), "1min 40s");
        assert_eq!(duracion_escaneo(Duration::from_secs(3_661)), "61min 1s");
    }

    #[test]
    fn formatea_la_duracion_resumida() {
        let es = |segundos| duracion_resumen_en(Duration::from_secs(segundos), Idioma::Espanol);
        assert_eq!(es(0), "0 min");
        assert_eq!(es(42), "1 min");
        assert_eq!(es(42 * 60), "42 min");
        assert_eq!(es(3600), "1 h");
        assert_eq!(es(3600 + 5 * 60), "1 h 5 min");
        assert_eq!(es(19 * 3600), "19 h");

        let en = |segundos| duracion_resumen_en(Duration::from_secs(segundos), Idioma::Ingles);
        assert_eq!(en(42), "1min");
        assert_eq!(en(42 * 60), "42min");
        assert_eq!(en(3600), "1hr");
        assert_eq!(en(3600 + 5 * 60), "1hr 5min");
        assert_eq!(en(19 * 3600), "19hrs");

        let zh = |segundos| duracion_resumen_en(Duration::from_secs(segundos), Idioma::Chino);
        assert_eq!(zh(42 * 60), "42分钟");
        assert_eq!(zh(3600 + 5 * 60), "1小时5分钟");
        assert_eq!(zh(19 * 3600), "19小时");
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
    fn formatea_frecuencias_y_tamanos_de_archivo() {
        assert_eq!(frecuencia_khz(44_100), "44.1 kHz");
        assert_eq!(frecuencia_khz(22_050), "22.05 kHz");
        assert_eq!(frecuencia_khz(48_000), "48 kHz");
        assert_eq!(tamano_archivo(512), "512 B");
        assert_eq!(tamano_archivo(1024), "1,0 KB");
        assert_eq!(tamano_archivo(1024 * 1024 * 42 / 10), "4,2 MB");
        assert_eq!(tamano_archivo(1024 * 1024 * 150), "150 MB");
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
            plural_en(2, Clave::PistaSingular, Clave::PistaPlural, Idioma::Ingles),
            "2 tracks"
        );
        assert_eq!(
            plural_en(1, Clave::ItemSingular, Clave::ItemPlural, Idioma::Espanol),
            "1 elemento"
        );
        assert_eq!(
            plural_en(2, Clave::ItemSingular, Clave::ItemPlural, Idioma::Espanol),
            "2 elementos"
        );
        assert_eq!(
            plural_en(1, Clave::ItemSingular, Clave::ItemPlural, Idioma::Ingles),
            "1 item"
        );
        assert_eq!(
            plural_en(2, Clave::ItemSingular, Clave::ItemPlural, Idioma::Ingles),
            "2 items"
        );
    }
}
