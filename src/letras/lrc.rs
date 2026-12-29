//! Parser del formato LRC usado por LRCLib.
//!
//! Admite marcas `[mm:ss]`, `[mm:ss.xx]` y varias marcas por línea, además del
//! metadato `[offset:±ms]`. También acepta marcas inline `<mm:ss.xx>` (LRC
//! mejorado): se usan para situar la línea si no trae marca propia y se quitan
//! del texto visible sin alterar el archivo. También se quita la etiqueta de voz
//! `v1:`, `v2:`… que algunas letras mejoradas anteponen a cada línea. Las líneas
//! con texto vacío se
//! tratan como instrumentales, los huecos largos reciben una línea `♪` y la
//! introducción tardía también se marca con `♪` desde el segundo 0.

use super::modelo::LineaLetra;

/// Hueco mínimo entre líneas para insertar un silencio instrumental.
const UMBRAL_HUECO_MS: u64 = 12_000;
/// Tiempo que se deja visible la línea anterior antes del `♪` de un hueco.
const DESFASE_HUECO_MS: u64 = 6_000;
/// Entrada mínima de la primera línea para anteponer un `♪` de introducción.
const UMBRAL_ENTRADA_MS: u64 = 3_000;

/// Convierte una letra LRC sincronizada en líneas ordenadas por tiempo.
pub fn analizar(texto: &str) -> Vec<LineaLetra> {
    let mut offset: i64 = 0;
    let mut lineas: Vec<LineaLetra> = Vec::new();

    for cruda in texto.lines() {
        let mut resto = cruda.trim_start();
        let mut tiempos = Vec::new();

        while let Some((inicio_ms, consumido)) = leer_marca(resto) {
            tiempos.push(inicio_ms);
            resto = &resto[consumido..];
        }

        let (texto_linea, primer_angulo) = quitar_marcas_angulo(resto);
        if tiempos.is_empty() {
            let Some(inicio_ms) = primer_angulo else {
                if let Some(valor) = leer_offset(resto) {
                    offset = valor;
                }
                continue;
            };
            tiempos.push(inicio_ms);
        }

        let texto = quitar_etiqueta_voz(&texto_linea);
        let texto = texto.trim();
        let instrumental = texto.is_empty();
        let texto = if instrumental {
            "♪".to_string()
        } else {
            texto.to_string()
        };

        for inicio_ms in tiempos {
            let ajustado = (inicio_ms as i64 + offset).max(0) as u64;
            lineas.push(LineaLetra {
                inicio_ms: ajustado,
                texto: texto.clone(),
                instrumental,
            });
        }
    }

    lineas.sort_by_key(|linea| linea.inicio_ms);
    insertar_huecos(&mut lineas);
    preparar_entrada(&mut lineas);
    lineas
}

/// Quita las marcas inline `<mm:ss.xx>` de un texto ya extraído.
pub fn limpiar_marcas(texto: &str) -> String {
    quitar_etiqueta_voz(&quitar_marcas_angulo(texto).0)
        .trim()
        .to_string()
}

/// Quita la etiqueta de voz `v1:`, `v2:`… del inicio (LRC mejorado de Apple
/// Music/Musixmatch: `v1:`, `v1000:` para voces de fondo).
fn quitar_etiqueta_voz(texto: &str) -> &str {
    let texto = texto.trim_start();
    let Some(resto) = texto
        .strip_prefix('v')
        .or_else(|| texto.strip_prefix('V'))
    else {
        return texto;
    };
    let digitos = resto.bytes().take_while(u8::is_ascii_digit).count();
    if digitos == 0 {
        return texto;
    }
    match resto[digitos..].strip_prefix(':') {
        Some(despues) => despues.trim_start(),
        None => texto,
    }
}

/// Convierte una letra plana en líneas sin tiempo.
pub fn analizar_plana(texto: &str) -> Vec<LineaLetra> {
    texto
        .lines()
        .filter_map(|linea| {
            let linea = quitar_etiqueta_voz(linea).trim();
            (!linea.is_empty()).then(|| LineaLetra {
                inicio_ms: 0,
                texto: linea.to_string(),
                instrumental: false,
            })
        })
        .collect()
}

/// ¿La letra trae marcas de tiempo `[mm:ss]` o `<mm:ss>` en alguna línea?
pub fn tiene_tiempos(texto: &str) -> bool {
    texto.lines().any(|linea| {
        leer_marca(linea.trim_start()).is_some() || contiene_marca_angulo(linea)
    })
}

/// Lee una marca `[mm:ss]` al principio de `texto`.
///
/// Devuelve los milisegundos y cuántos caracteres consume la marca.
fn leer_marca(texto: &str) -> Option<(u64, usize)> {
    leer_marca_entre(texto, '[', ']')
}

/// Lee una marca inline `<mm:ss.xx>` al principio de `texto`.
fn leer_marca_angulo(texto: &str) -> Option<(u64, usize)> {
    leer_marca_entre(texto, '<', '>')
}

fn leer_marca_entre(texto: &str, apertura: char, cierre: char) -> Option<(u64, usize)> {
    let sin_apertura = texto.strip_prefix(apertura)?;
    let fin = sin_apertura.find(cierre)?;
    let dentro = &sin_apertura[..fin];

    let (minutos, resto) = dentro.split_once(':')?;
    let minutos: u64 = minutos.trim().parse().ok()?;

    let (segundos, fraccion) = match resto.split_once('.') {
        Some((segundos, fraccion)) => (segundos, Some(fraccion)),
        None => (resto, None),
    };
    let segundos: u64 = segundos.trim().parse().ok()?;
    if segundos >= 60 {
        return None;
    }

    let fraccion_ms = match fraccion {
        None => 0,
        Some(fraccion) => {
            if fraccion.is_empty() || !fraccion.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            // Solo cuentan los tres primeros dígitos (milisegundos): más no
            // aportan y `10u64.pow` desbordaba con fracciones absurdas.
            let cuantos = fraccion.len().min(3);
            let valor: u64 = fraccion[..cuantos].parse().ok()?;
            match cuantos {
                1 => valor * 100,
                2 => valor * 10,
                _ => valor,
            }
        }
    };

    let milisegundos = minutos
        .saturating_mul(60_000)
        .saturating_add(segundos * 1_000)
        .saturating_add(fraccion_ms);

    // Apertura y cierre son ASCII de un byte.
    Some((milisegundos, fin + 2))
}

fn contiene_marca_angulo(texto: &str) -> bool {
    let mut resto = texto;
    while let Some(pos) = resto.find('<') {
        if leer_marca_angulo(&resto[pos..]).is_some() {
            return true;
        }
        resto = &resto[pos + 1..];
    }
    false
}

/// Quita las marcas inline `<mm:ss.xx>` del texto y devuelve la primera que
/// encontró (sirve de inicio de línea si no había marca `[mm:ss]`).
fn quitar_marcas_angulo(texto: &str) -> (String, Option<u64>) {
    let mut salida = String::with_capacity(texto.len());
    let mut resto = texto;
    let mut primera = None;

    while let Some(pos) = resto.find('<') {
        salida.push_str(&resto[..pos]);
        let desde = &resto[pos..];
        if let Some((ms, consumido)) = leer_marca_angulo(desde) {
            if primera.is_none() {
                primera = Some(ms);
            }
            resto = &desde[consumido..];
        } else {
            salida.push('<');
            resto = &desde[1..];
        }
    }
    salida.push_str(resto);
    (salida, primera)
}

/// Lee el metadato `[offset:±ms]`.
fn leer_offset(texto: &str) -> Option<i64> {
    let dentro = texto.trim().strip_prefix('[')?.strip_suffix(']')?;
    let (clave, valor) = dentro.split_once(':')?;

    clave
        .trim()
        .eq_ignore_ascii_case("offset")
        .then(|| valor.trim().parse().ok())
        .flatten()
}

/// Antepone un `♪` cuando la primera línea tarda en entrar.
///
/// Así el karaoke arranca resaltado en la introducción instrumental en vez de
/// quedarse sin línea activa. Es idempotente: se reaplica también a las letras
/// que vienen de la caché.
pub fn preparar_entrada(lineas: &mut Vec<LineaLetra>) {
    let Some(primera) = lineas.first() else {
        return;
    };

    if primera.instrumental || primera.inicio_ms <= UMBRAL_ENTRADA_MS {
        return;
    }

    lineas.insert(
        0,
        LineaLetra {
            inicio_ms: 0,
            texto: "♪".to_string(),
            instrumental: true,
        },
    );
}

/// Añade una línea `♪` en los huecos largos entre líneas.
fn insertar_huecos(lineas: &mut Vec<LineaLetra>) {
    let mut salida = Vec::with_capacity(lineas.len());

    for (indice, linea) in lineas.iter().enumerate() {
        salida.push(linea.clone());

        let Some(siguiente) = lineas.get(indice + 1) else {
            continue;
        };

        let hueco = siguiente.inicio_ms.saturating_sub(linea.inicio_ms);
        if hueco <= UMBRAL_HUECO_MS {
            continue;
        }

        let inicio = linea.inicio_ms.saturating_add(DESFASE_HUECO_MS);
        if inicio + 500 < siguiente.inicio_ms {
            salida.push(LineaLetra {
                inicio_ms: inicio,
                texto: "♪".to_string(),
                instrumental: true,
            });
        }
    }

    *lineas = salida;
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn textos(lineas: &[LineaLetra]) -> Vec<&str> {
        lineas.iter().map(|linea| linea.texto.as_str()).collect()
    }

    #[test]
    fn acepta_minutos_segundos_y_centesimas() {
        let lineas = analizar("[00:01]Uno\n[00:02.34]Dos");

        assert_eq!(lineas[0].inicio_ms, 1_000);
        assert_eq!(lineas[1].inicio_ms, 2_340);
        assert_eq!(textos(&lineas), vec!["Uno", "Dos"]);
    }

    #[test]
    fn trunca_fracciones_de_mas_de_tres_digitos() {
        let lineas = analizar("[00:01.234567890123456789012345678901]Uno");

        assert_eq!(lineas[0].inicio_ms, 1_234);
    }

    #[test]
    fn acepta_milisegundos_y_varias_marcas_por_linea() {
        let lineas = analizar("[00:01.250][00:05.500]Estribillo");

        assert_eq!(lineas.len(), 2);
        assert_eq!(lineas[0].inicio_ms, 1_250);
        assert_eq!(lineas[1].inicio_ms, 5_500);
        assert_eq!(textos(&lineas), vec!["Estribillo", "Estribillo"]);
    }

    #[test]
    fn aplica_offset_positivo_y_negativo() {
        let lineas = analizar("[offset:+500]\n[00:01.00]Tarde");
        assert_eq!(lineas[0].inicio_ms, 1_500);

        let lineas = analizar("[offset:-2000]\n[00:01.00]Temprano");
        // No se permite tiempo negativo.
        assert_eq!(lineas[0].inicio_ms, 0);
    }

    #[test]
    fn linea_vacia_es_instrumental() {
        let lineas = analizar("[00:10.00]\n[00:12.00]Letra");

        assert!(lineas[0].instrumental);
        assert_eq!(lineas[0].texto, "♪");
        assert!(!lineas[1].instrumental);
    }

    #[test]
    fn conserva_corchetes_del_texto() {
        let lineas = analizar("[00:01.00][Coro] Vuelve");

        assert_eq!(lineas[0].texto, "[Coro] Vuelve");
    }

    #[test]
    fn ignora_metadatos_desconocidos() {
        let lineas = analizar("[ar:Alguien]\n[al:Un álbum]\n[00:03.00]Hola");

        assert_eq!(lineas.len(), 1);
        assert_eq!(lineas[0].texto, "Hola");
    }

    #[test]
    fn inserta_silencio_en_huecos_largos() {
        let lineas = analizar("[00:00.00]A\n[00:20.00]B");

        assert_eq!(lineas.len(), 3);
        assert_eq!(lineas[1].texto, "♪");
        assert!(lineas[1].instrumental);
        assert_eq!(lineas[1].inicio_ms, 6_000);
    }

    #[test]
    fn inserta_silencio_al_inicio_si_la_letra_entra_tarde() {
        let lineas = analizar("[00:10.00]Hola");

        assert_eq!(lineas.len(), 2);
        assert!(lineas[0].instrumental);
        assert_eq!(lineas[0].texto, "♪");
        assert_eq!(lineas[0].inicio_ms, 0);
        assert_eq!(lineas[1].texto, "Hola");
    }

    #[test]
    fn no_inserta_silencio_al_inicio_si_la_letra_entra_pronto() {
        let lineas = analizar("[00:01.00]Hola");

        assert_eq!(lineas.len(), 1);
        assert_eq!(lineas[0].texto, "Hola");
    }

    #[test]
    fn no_duplica_el_silencio_de_entrada() {
        let mut lineas = analizar("[00:10.00]Hola");
        preparar_entrada(&mut lineas);

        assert_eq!(lineas.len(), 2);
        assert!(lineas[0].instrumental);
    }

    #[test]
    fn ordena_aunque_el_archivo_este_desordenado() {
        let lineas = analizar("[00:10.00]B\n[00:02.00]A");

        assert_eq!(textos(&lineas), vec!["A", "B"]);
    }

    #[test]
    fn letra_plana_descarta_lineas_vacias() {
        let lineas = analizar_plana("Uno\n\nDos\n   \nTres");

        assert_eq!(textos(&lineas), vec!["Uno", "Dos", "Tres"]);
        assert!(lineas.iter().all(|linea| linea.inicio_ms == 0));
    }

    #[test]
    fn una_sola_marca_sin_texto_sigue_siendo_un_silencio() {
        let lineas = analizar("[00:00.00]");

        assert_eq!(lineas.len(), 1);
        assert!(lineas[0].instrumental);
    }

    #[test]
    fn quita_marcas_inline_sin_pintar_codigos() {
        let lineas = analizar("[00:15.05]<00:15.054>Hanging <00:15.726>round <00:16.166>these");

        assert_eq!(lineas.len(), 2);
        assert!(lineas[0].instrumental);
        assert_eq!(lineas[1].inicio_ms, 15_050);
        assert_eq!(lineas[1].texto, "Hanging round these");
    }

    #[test]
    fn quita_etiquetas_de_voz_al_inicio_de_la_linea() {
        let lineas = analizar(
            "[00:01.05]<00:01.054>v1:Don't <00:01.726>wanna\n[00:06.00]v2: Me\n[00:08.00]v1000:\n[00:10.00]V3: Fin",
        );

        assert_eq!(textos(&lineas), vec!["Don't wanna", "Me", "♪", "Fin"]);
        assert!(lineas.iter().any(|linea| linea.instrumental && linea.inicio_ms == 8_000));
    }

    #[test]
    fn marcas_inline_sin_marca_de_linea_situan_la_linea() {
        let lineas = analizar("<00:03.00>Hola <00:03.50>mundo\n<00:05.00>Otra");

        assert_eq!(textos(&lineas), vec!["Hola mundo", "Otra"]);
        assert_eq!(lineas[0].inicio_ms, 3_000);
        assert_eq!(lineas[1].inicio_ms, 5_000);
    }

    #[test]
    fn conserva_angulos_que_no_son_marcas() {
        let lineas = analizar("[00:01.00]Hola <3 y <coro>");

        assert_eq!(lineas[0].texto, "Hola <3 y <coro>");
    }

    #[test]
    fn detecta_marcas_de_tiempo() {
        assert!(tiene_tiempos("[00:01.00]Hola"));
        assert!(tiene_tiempos("<00:01.00>Hola"));
        assert!(!tiene_tiempos("Solo texto\n[ar:Artista]"));
    }
}
