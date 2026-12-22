//! Piezas compartidas de los diálogos nativos del sistema.
//!
//! Solo Windows: los selectores COM (`utils::seleccionar` y `utils::guardar`)
//! comparten el filtro de tipos de archivo. El catálogo de idioma lo guarda en
//! el formato `Nombre|Patrón|Nombre|Patrón…` y aquí se traduce a la lista de
//! `COMDLG_FILTERSPEC` que espera `IFileDialog::SetFileTypes`.

#[cfg(windows)]
pub(crate) fn aplicar_filtro(
    dialogo: &windows::Win32::UI::Shell::IFileDialog,
    filtro: crate::idioma::Clave,
) {
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::core::{HSTRING, PCWSTR};

    let texto = crate::idioma::texto(filtro);
    let mut nombres = Vec::new();
    let mut patrones = Vec::new();
    let mut partes = texto.split('|');

    while let (Some(nombre), Some(patron)) = (partes.next(), partes.next()) {
        nombres.push(HSTRING::from(nombre));
        patrones.push(HSTRING::from(patron));
    }

    // Los `HSTRING` deben seguir vivos mientras dure `SetFileTypes`: los
    // `PCWSTR` solo apuntan a su búfer.
    let filtros: Vec<COMDLG_FILTERSPEC> = nombres
        .iter()
        .zip(&patrones)
        .map(|(nombre, patron)| COMDLG_FILTERSPEC {
            pszName: PCWSTR(nombre.as_ptr()),
            pszSpec: PCWSTR(patron.as_ptr()),
        })
        .collect();

    // SAFETY: los punteros de `filtros` son válidos hasta que termina la
    // llamada y apuntan a los `HSTRING` que viven en esta función.
    unsafe {
        let _ = dialogo.SetFileTypes(&filtros);
        let _ = dialogo.SetFileTypeIndex(1);
    }
}
