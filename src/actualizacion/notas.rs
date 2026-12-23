//! Interpretación mínima de las notas Markdown de una release de GitHub.
//!
//! Convierte los encabezados, viñetas, negritas y enlaces Markdown en bloques
//! de texto plano para el modal «Actualizado», y separa la URL de
//! «Full Changelog» del cuerpo para no mostrarla como texto crudo.

use super::cliente::REPO_GITHUB;

/// Bloque visible de las notas de una release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BloqueNotas {
    Titulo(String),
    Vineta(String),
    Texto(String),
}

/// Notas listas para pintar y enlace a los cambios completos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotasRelease {
    pub bloques: Vec<BloqueNotas>,
    pub enlace: String,
}

/// Interpreta el `body` de GitHub y resuelve el enlace de cambios.
pub fn interpretar_notas(notas: &str, version: &str) -> NotasRelease {
    let mut bloques = Vec::new();
    let mut enlace = None;

    for cruda in notas.lines() {
        let linea = cruda.trim();
        if linea.is_empty() {
            continue;
        }
        if linea.starts_with("<!--") && linea.ends_with("-->") {
            continue;
        }
        if linea.to_ascii_lowercase().contains("full changelog") {
            if enlace.is_none() {
                enlace = extraer_url(linea).map(str::to_string);
            }
            continue;
        }

        let sin_almohadillas = linea.trim_start_matches('#');
        if sin_almohadillas.len() < linea.len() && sin_almohadillas.starts_with(' ') {
            let texto = limpiar_inline(sin_almohadillas.trim());
            if !texto.is_empty() {
                bloques.push(BloqueNotas::Titulo(texto));
            }
            continue;
        }

        let vineta = linea
            .strip_prefix("* ")
            .or_else(|| linea.strip_prefix("- "))
            .or_else(|| linea.strip_prefix("+ "));
        if let Some(resto) = vineta {
            let texto = limpiar_inline(resto.trim());
            if !texto.is_empty() {
                bloques.push(BloqueNotas::Vineta(texto));
            }
            continue;
        }

        let texto = limpiar_inline(linea);
        if !texto.is_empty() {
            bloques.push(BloqueNotas::Texto(texto));
        }
    }

    let enlace = enlace.unwrap_or_else(|| {
        format!(
            "https://github.com/{REPO_GITHUB}/releases/tag/v{}",
            version.trim_start_matches('v')
        )
    });
    NotasRelease { bloques, enlace }
}

fn extraer_url(linea: &str) -> Option<&str> {
    let inicio = linea.find("https://").or_else(|| linea.find("http://"))?;
    let resto = &linea[inicio..];
    let fin = resto
        .find(|c: char| c.is_whitespace() || matches!(c, ')' | '>' | ']' | '"'))
        .unwrap_or(resto.len());
    Some(&resto[..fin])
}

/// Quita marcas Markdown inline y deja el texto de los enlaces `[texto](url)`.
fn limpiar_inline(linea: &str) -> String {
    let mut salida = String::new();
    let mut resto = linea;
    while let Some(inicio) = resto.find('[') {
        salida.push_str(&resto[..inicio]);
        let tras = &resto[inicio + 1..];
        if let Some(cierre) = tras.find(']')
            && let Some(tras_cierre) = tras[cierre + 1..].strip_prefix('(')
            && let Some(fin_url) = tras_cierre.find(')')
        {
            salida.push_str(&tras[..cierre]);
            resto = &tras_cierre[fin_url + 1..];
            continue;
        }
        salida.push('[');
        resto = tras;
    }
    salida.push_str(resto);
    salida
        .replace("**", "")
        .replace("__", "")
        .replace('`', "")
        .trim()
        .to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_full_changelog_deja_el_enlace() {
        let notas = interpretar_notas(
            "**Full Changelog**: https://github.com/yizjak/retroly/compare/v0.3.3...v0.3.4",
            "0.3.4",
        );
        assert!(notas.bloques.is_empty());
        assert_eq!(
            notas.enlace,
            "https://github.com/yizjak/retroly/compare/v0.3.3...v0.3.4"
        );
    }

    #[test]
    fn interpreta_titulos_vinetas_y_markdown() {
        let notas = interpretar_notas(
            "## What's Changed\n* feat: **cosa** nueva by @x in [PR #1](https://github.com/x/1)\n\n**Full Changelog**: https://example.com/compare",
            "0.3.4",
        );
        assert_eq!(
            notas.bloques,
            vec![
                BloqueNotas::Titulo("What's Changed".into()),
                BloqueNotas::Vineta("feat: cosa nueva by @x in PR #1".into()),
            ]
        );
        assert_eq!(notas.enlace, "https://example.com/compare");
    }

    #[test]
    fn sin_enlace_usa_la_release_de_la_version() {
        let notas = interpretar_notas("", "v0.3.4");
        assert!(notas.bloques.is_empty());
        assert_eq!(
            notas.enlace,
            "https://github.com/yizjak/retroly/releases/tag/v0.3.4"
        );
    }
}
