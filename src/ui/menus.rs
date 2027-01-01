//! Menús contextuales de pista, menú de grupo y «Opciones» del
//! álbum en el shell GPUI.

use crate::tema::{TEXTO_S, TEXTO_M};
use crate::tema::{ESPACIO_S};
use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{
    AnimationExt as _, AnyElement, App, ClickEvent, Context, Div, DispatchPhase, Hsla,
    IntoElement, MouseButton, ParentElement, Pixels, Point, ScrollEvent,
    SharedString, SpringAnimation, SpringConfig, Stateful, Styled, Window, canvas, div, svg,
};
use crate::comps::tokens::{a_diseno, px};

use crate::comps::interaccion::Marquesina;
use crate::comps::overlays::{
    CajaDespliegue, EsquinaDespliegue, espera_cierre_menu, panel_desplegable,
};
use crate::comps::scroll::RuedaSuave;
use crate::comps::tokens::{SEPARACION_ICONO_TEXTO, familia_ui, peligro_hover, sombra_menu};
use crate::paleta_album::PaletaAlbum;
use crate::tema::{ICONO_M, anillo_foco};
use crate::ui::raiz::Raiz;
use crate::ui::tema::color;
use crate::idioma::{Clave, texto as cadena, texto_con};
use crate::recursos::{
    RUTA_ICONO_ALBUMES, RUTA_ICONO_CARPETA_ABIERTA, RUTA_ICONO_COLA, RUTA_ICONO_EDITAR,
    RUTA_ICONO_ELIMINAR, RUTA_ICONO_EXPORTAR, RUTA_ICONO_FAVORITO_LLENO, RUTA_ICONO_FAVORITOS,
    RUTA_ICONO_IMPORTAR, RUTA_ICONO_LISTA_REP, RUTA_ICONO_MAS,
    RUTA_ICONO_PLAY,
    RUTA_ICONO_QUITAR, RUTA_ICONO_SELECCIONAR, RUTA_ICONO_SELECCIONAR_LLENO,
    RUTA_ICONO_SELECCION_MULTIPLE, RUTA_ICONO_SIGUIENTE, RUTA_ICONO_VOLUMEN,
};

/// Alto de una fila de menú.
pub(super) const ALTO_ITEM_MENU: f32 = 34.0;
const PADDING_PANEL_H: f32 = ESPACIO_S;
const PADDING_PANEL_V: f32 = ESPACIO_S;
const SEPARACION_PANEL: f32 = ESPACIO_S;
const ANCHO_MENU: f32 = 232.0;
const ANCHO_SUBMENU: f32 = 214.0;
const ANCHO_MENU_ALBUM: f32 = 200.0;
const MARGEN_MENU: f32 = ESPACIO_S;
const ANCHO_ETIQUETA: f32 = 176.0;
const ANCHO_ETIQUETA_SUBMENU: f32 = 158.0;
const ANCHO_ETIQUETA_MENU_LISTA: f32 = 148.0;

/// De dónde salió el menú de pista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OrigenCancion {
    General,
    Cola,
    Favoritos,
    Lista,
    Reproductor,
}

/// Submenú desplegado dentro del menú de pista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Submenu {
    Ninguno,
    Listas,
    Cola,
    Salida,
}

/// Colores del menú de pista: los de la interfaz o, con la vista inmersiva
/// abierta, los de su paleta (como el modal de información).
#[derive(Debug, Clone, Copy)]
struct ColoresMenu {
    acento: Hsla,
    tenue: Hsla,
    panel: Hsla,
    borde: Hsla,
    hover: Hsla,
}

#[derive(Debug, Clone)]
pub(super) struct MenuCancion {
    pub ruta: PathBuf,
    pub titulo: String,
    pub origen: OrigenCancion,
    pub indice_cola: Option<usize>,
    pub lista_id: Option<u64>,
    pub posicion: Point<Pixels>,
    /// El menú crece hacia arriba y se alinea por la derecha con `posicion`
    /// (puntos suspensivos de la barra del reproductor, abajo).
    pub anclar_arriba: bool,
    /// `posicion.x` es el borde derecho del elemento que ancla el menú.
    pub anclar_derecha: bool,
    pub seleccion: Vec<PathBuf>,
    pub submenu: Submenu,
    pub submenu_padre: Option<usize>,
    pub hover: Option<usize>,
    pub foco: Option<usize>,
    pub submenu_hover: Option<usize>,
    pub submenu_foco: Option<usize>,
    pub cerrando: bool,
    colores: ColoresMenu,
}

#[derive(Debug, Clone)]
pub(super) struct MenuAlbum {
    pub album: usize,
    pub cerrando: bool,
    pub hover: Option<usize>,
    pub foco: Option<usize>,
    pub submenu: Submenu,
    pub submenu_padre: Option<usize>,
    pub submenu_hover: Option<usize>,
    pub submenu_foco: Option<usize>,
}

#[derive(Debug, Clone)]
pub(super) struct MenuLista {
    pub lista: u64,
    pub cerrando: bool,
    pub hover: Option<usize>,
    pub foco: Option<usize>,
}

#[derive(Debug, Clone)]
enum AccionMenu {
    Seleccionar,
    Favorito { quitar: bool },
    AnadirLista,
    AnadirCola,
    AbrirCarpeta,
    Editar,
    IrAlbum,
    QuitarLista,
    Eliminar,
    QuitarCola,
    QuitarSeleccion,
    IrAlbumGrupo,
    QuitarListaGrupo,
    QuitarColaGrupo,
    EliminarGrupo,
    CrearLista,
    Lista { id: u64, quitar: bool },
    ColaAlFinal,
    ColaDespuesActual,
    ReproducirNuevaCola,
    Salida,
    SalidaDispositivo(String),
    BorrarAlbum,
}

impl AccionMenu {
    /// Las acciones destructivas pintan la opción en rojo y su hover en rojo tenue.
    fn es_peligrosa(&self) -> bool {
        matches!(
            self,
            AccionMenu::QuitarLista
                | AccionMenu::Eliminar
                | AccionMenu::QuitarCola
                | AccionMenu::QuitarListaGrupo
                | AccionMenu::QuitarColaGrupo
                | AccionMenu::EliminarGrupo
                | AccionMenu::BorrarAlbum
        )
    }
}

#[derive(Clone)]
struct ItemMenu {
    accion: AccionMenu,
    icono: &'static str,
    etiqueta: SharedString,
    color: Hsla,
    color_hover: Hsla,
    con_submenu: bool,
    divisor_antes: bool,
}

fn alto_menu(opciones: usize, divisor: bool) -> f32 {
    const CABECERA: f32 = 29.0;
    const DIVISOR: f32 = 3.0;
    let interior = if divisor { 1.0 + 4.0 } else { 0.0 };
    PADDING_PANEL_V * 2.0
        + CABECERA
        + DIVISOR
        + 2.0 * SEPARACION_PANEL
        + opciones as f32 * ALTO_ITEM_MENU
        + interior
}

fn alto_menu_sin_cabecera(opciones: usize) -> f32 {
    // Sin cabecera, la columna no tiene `gap`: solo relleno y borde de 1 px.
    PADDING_PANEL_V * 2.0 + opciones as f32 * ALTO_ITEM_MENU + 2.0
}

fn direccion_flecha_menu(clave: &str) -> Option<isize> {
    match clave {
        "up" | "left" => Some(-1),
        "down" | "right" => Some(1),
        _ => None,
    }
}

fn mover_indice(actual: Option<usize>, total: usize, delta: isize) -> Option<usize> {
    if total == 0 {
        return None;
    }
    let Some(actual) = actual else {
        return Some(if delta < 0 { total - 1 } else { 0 });
    };
    let actual = actual.min(total - 1) as isize;
    Some((actual + delta).rem_euclid(total as isize) as usize)
}

impl Raiz {
    pub(super) fn abrir_menu_cancion(
        &mut self,
        ruta: PathBuf,
        titulo: String,
        origen: OrigenCancion,
        indice_cola: Option<usize>,
        lista_id: Option<u64>,
        _indice_lista: Option<usize>,
        posicion: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if self.modo_teclado {
            self.generacion_menu_cancion = self.generacion_menu_cancion.wrapping_add(1);
            self.generacion_submenu_menu = self.generacion_submenu_menu.wrapping_add(1);
        } else {
            self.generacion_menu_cancion = self.generacion_menu_cancion.wrapping_add(1);
        }
        self.scroll_menu.set_offset(Point::default());
        self.scroll_submenu_listas.set_offset(Point::default());
        self.scroll_submenu_cola.set_offset(Point::default());
        if origen == OrigenCancion::Reproductor {
            self.dispositivos_salida = crate::play::motor::dispositivos_salida();
        }
        let colores = self.colores_menu_cancion(origen, cx);
        self.menu_cancion = Some(MenuCancion {
            ruta,
            titulo,
            origen,
            indice_cola,
            lista_id,
            posicion,
            anclar_arriba: false,
            anclar_derecha: false,
            seleccion: Vec::new(),
            submenu: Submenu::Ninguno,
            submenu_padre: None,
            hover: None,
            foco: if self.modo_teclado { Some(0) } else { None },
            submenu_hover: None,
            submenu_foco: None,
            cerrando: false,
            colores,
        });
        self.menu_album = None;
        self.orden_abierto = false;
        self.orden_cerrando = false;
        self.indice_foco_orden = None;
        self.arrastre_fila = None;
        cx.notify();
    }

    pub(super) fn abrir_menu_seleccion(
        &mut self,
        posicion: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let ambito = if self.buscador_abierto
            && self.seleccion_lista.as_ref().is_some_and(|seleccion| {
                seleccion.ambito == crate::ui::seleccion::Ambito::Resultados
            }) {
            crate::ui::seleccion::Ambito::Resultados
        } else {
            let Some(ambito) = self.ambito_seleccion_actual() else {
                return;
            };
            ambito
        };
        let Some(seleccion) = self
            .seleccion_lista
            .as_ref()
            .filter(|seleccion| seleccion.ambito == ambito)
        else {
            return;
        };
        let rutas: Vec<PathBuf> = seleccion
            .rutas
            .iter()
            .filter(|ruta| self.pista_por_ruta_ref(ruta).is_some())
            .cloned()
            .collect();
        if rutas.is_empty() {
            self.seleccion_lista = None;
            return;
        }
        let titulo = crate::utils::formatear::plural(
            rutas.len(),
            Clave::PistaSingular,
            Clave::PistaPlural,
        );
        self.abrir_menu_cancion(
            rutas[0].clone(),
            titulo,
            OrigenCancion::General,
            None,
            None,
            None,
            posicion,
            cx,
        );
        if let Some(menu) = self.menu_cancion.as_mut() {
            menu.seleccion = rutas;
        }
        cx.notify();
    }

    pub(super) fn cerrar_menu_cancion(&mut self, cx: &mut Context<Self>) {
        if self
            .menu_cancion
            .as_ref()
            .is_some_and(|menu| !menu.cerrando)
        {
            self.generacion_menu_cancion = self.generacion_menu_cancion.wrapping_add(1);
            let generacion = self.generacion_menu_cancion;
            if let Some(menu) = self.menu_cancion.as_mut() {
                menu.cerrando = true;
                menu.submenu = Submenu::Ninguno;
                menu.submenu_padre = None;
            }
            self.menu_cancion_cerrando_animacion(generacion, cx);
            cx.notify();
        }
    }

    pub(super) fn cerrar_menu_cancion_sin_animacion(&mut self, cx: &mut Context<Self>) {
        if self.menu_cancion.take().is_some() {
            self.generacion_menu_cancion = self.generacion_menu_cancion.wrapping_add(1);
            cx.notify();
        }
    }

    fn menu_cancion_cerrando_animacion(&mut self, generacion: u64, cx: &mut Context<Self>) {
        let espera = espera_cierre_menu(cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if this.generacion_menu_cancion == generacion
                    && this
                        .menu_cancion
                        .as_ref()
                        .is_some_and(|menu| menu.cerrando)
                {
                    this.menu_cancion = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    // -----------------------------------------------------------------
    // Teclado de los menús
    // -----------------------------------------------------------------

    /// Atiende una tecla con un menú de pista abierto. Devuelve `true` si la
    /// consumió (con menú abierto cualquier tecla pertenece al menú).
    pub(super) fn manejar_tecla_menu_cancion(
        &mut self,
        clave: &str,
        mods: gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(menu) = self.menu_cancion.clone() else {
            return false;
        };
        if menu.cerrando {
            return true;
        }
        if clave == "escape" {
            if menu.submenu != Submenu::Ninguno {
                self.cerrar_submenu_menu(cx);
            } else {
                self.cerrar_menu_cancion(cx);
            }
            return true;
        }
        let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
        if clave == "tab" && !mods.control && !mods.alt && !mods.platform {
            self.activar_modo_teclado(cx);
            let delta = if mods.shift { -1 } else { 1 };
            self.mover_foco_menu(delta, cx);
            return true;
        }
        if let Some(delta) = direccion_flecha_menu(clave) {
            if sin_mods && self.modo_teclado {
                self.mover_foco_menu(delta, cx);
            }
            return true;
        }
        if (clave == "enter" || clave == "space")
            && sin_mods
            && self.modo_teclado
        {
            self.activar_foco_menu(window, cx);
            return true;
        }
        true
    }

    fn mover_foco_menu(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(menu) = self.menu_cancion.clone() else {
            return;
        };
        let total = match menu.submenu {
            Submenu::Ninguno => self.items_menu_principal(&menu).len(),
            Submenu::Listas => self.items_submenu_listas(&menu).len(),
            Submenu::Cola => self.items_submenu_cola(&menu).len(),
            Submenu::Salida => self.items_submenu_salida(&menu).len(),
        };
        let (actual, siguiente) = match menu.submenu {
            Submenu::Ninguno => (
                menu.foco,
                mover_indice(menu.foco, total, delta),
            ),
            _ => (
                menu.submenu_foco,
                mover_indice(menu.submenu_foco, total, delta),
            ),
        };
        let siguiente = match (actual, siguiente) {
            (None, Some(_)) => Some(0),
            (_, otro) => otro,
        };
        if let Some(menu) = self.menu_cancion.as_mut() {
            match menu.submenu {
                Submenu::Ninguno => {
                    menu.foco = siguiente;
                    menu.hover = siguiente;
                }
                _ => {
                    menu.submenu_foco = siguiente;
                    menu.submenu_hover = siguiente;
                }
            }
        }
        cx.notify();
    }

    fn activar_foco_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu_cancion.clone() else {
            return;
        };
        let indice = match menu.submenu {
            Submenu::Ninguno => menu.foco.or(Some(0)),
            _ => menu.submenu_foco.or(Some(0)),
        };
        let Some(indice) = indice else {
            return;
        };
        if menu.submenu == Submenu::Ninguno {
            self.activar_item_menu_principal(indice, window, cx);
        } else {
            self.activar_item_submenu(indice, window, cx);
        }
    }

    /// Activa una opción del menú principal (siempre, aunque haya un submenú
    /// abierto: así se puede cambiar de una opción con submenú a otra, o
    /// ejecutar una acción normal que cierra el menú).
    fn activar_item_menu_principal(
        &mut self,
        indice: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.menu_cancion.clone() else {
            return;
        };
        if menu.cerrando {
            return;
        }
        let items = self.items_menu_principal(&menu);
        let Some(item) = items.get(indice).cloned() else {
            return;
        };
        if item.con_submenu {
            match item.accion {
                AccionMenu::AnadirLista => self.abrir_submenu_menu(
                    Submenu::Listas,
                    indice,
                    cx,
                ),
                AccionMenu::AnadirCola => {
                    self.abrir_submenu_menu(Submenu::Cola, indice, cx)
                }
                AccionMenu::Salida => {
                    self.abrir_submenu_menu(Submenu::Salida, indice, cx)
                }
                _ => {}
            }
        } else {
            self.ejecutar_accion_menu(item.accion, &menu, window, cx);
        }
    }

    fn activar_item_submenu(
        &mut self,
        indice: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.menu_cancion.clone() else {
            return;
        };
        if menu.cerrando {
            return;
        }
        match menu.submenu {
            Submenu::Listas => {
                let items = self.items_submenu_listas(&menu);
                if let Some(item) = items.get(indice).cloned() {
                    self.ejecutar_accion_menu(item.accion, &menu, window, cx);
                }
            }
            Submenu::Cola => {
                let items = self.items_submenu_cola(&menu);
                if let Some(item) = items.get(indice).cloned() {
                    self.ejecutar_accion_menu(item.accion, &menu, window, cx);
                }
            }
            Submenu::Salida => {
                let items = self.items_submenu_salida(&menu);
                if let Some(item) = items.get(indice).cloned() {
                    self.ejecutar_accion_menu(item.accion, &menu, window, cx);
                }
            }
            Submenu::Ninguno => {
                self.activar_item_menu_principal(indice, window, cx);
            }
        }
    }

    fn abrir_submenu_menu(&mut self, submenu: Submenu, padre: usize, cx: &mut Context<Self>) {
        if let Some(menu) = self.menu_cancion.as_mut() {
            if menu.submenu == submenu {
                menu.submenu = Submenu::Ninguno;
                menu.submenu_padre = None;
                menu.submenu_foco = None;
                menu.submenu_hover = None;
            } else {
                menu.submenu = submenu;
                menu.submenu_padre = Some(padre);
                menu.submenu_hover = None;
                menu.submenu_foco = if self.modo_teclado { Some(0) } else { None };
                self.generacion_submenu_menu =
                    self.generacion_submenu_menu.wrapping_add(1);
            }
        }
        self.scroll_submenu_listas.set_offset(Point::default());
        self.scroll_submenu_cola.set_offset(Point::default());
        cx.notify();
    }

    fn cerrar_submenu_menu(&mut self, cx: &mut Context<Self>) {
        let Some(menu) = self.menu_cancion.as_mut() else {
            return;
        };
        if menu.submenu == Submenu::Ninguno {
            return;
        }
        menu.submenu = Submenu::Ninguno;
        menu.submenu_hover = None;
        menu.submenu_foco = None;
        if let Some(padre) = menu.submenu_padre.take() {
            menu.foco = Some(padre);
        }
        cx.notify();
    }

    pub(super) fn manejar_tecla_menu_album(
        &mut self,
        clave: &str,
        mods: gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(menu) = self.menu_album.clone() else {
            return false;
        };
        if menu.cerrando {
            return true;
        }
        if clave == "escape" {
            if menu.submenu != Submenu::Ninguno {
                self.cerrar_submenu_album(cx);
            } else {
                self.cerrar_menu_album(cx);
            }
            return true;
        }
        let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
        if clave == "tab" && !mods.control && !mods.alt && !mods.platform {
            self.activar_modo_teclado(cx);
            let delta = if mods.shift { -1 } else { 1 };
            self.mover_foco_menu_album(delta, cx);
            return true;
        }
        if let Some(delta) = direccion_flecha_menu(clave) {
            if sin_mods && self.modo_teclado {
                self.mover_foco_menu_album(delta, cx);
            }
            return true;
        }
        if (clave == "enter" || clave == "space") && sin_mods && self.modo_teclado {
            let indice = match menu.submenu {
                Submenu::Ninguno => menu.foco.or(Some(0)),
                _ => menu.submenu_foco.or(Some(0)),
            };
            if let Some(indice) = indice {
                if menu.submenu == Submenu::Ninguno {
                    self.activar_item_menu_album(indice, window, cx);
                } else {
                    self.activar_item_submenu_album(indice, window, cx);
                }
            }
            return true;
        }
        true
    }

    fn mover_foco_menu_album(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(menu) = self.menu_album.clone() else {
            return;
        };
        let total = match menu.submenu {
            Submenu::Ninguno => self.items_menu_album(&menu).len(),
            Submenu::Listas => self.items_submenu_listas_album(&menu).len(),
            Submenu::Cola => self.items_submenu_cola_album(&menu).len(),
            Submenu::Salida => 0,
        };
        let (actual, siguiente) = match menu.submenu {
            Submenu::Ninguno => (menu.foco, mover_indice(menu.foco, total, delta)),
            _ => (
                menu.submenu_foco,
                mover_indice(menu.submenu_foco, total, delta),
            ),
        };
        let siguiente = match (actual, siguiente) {
            (None, Some(_)) => Some(0),
            (_, otro) => otro,
        };
        if let Some(menu) = self.menu_album.as_mut() {
            match menu.submenu {
                Submenu::Ninguno => {
                    menu.foco = siguiente;
                    menu.hover = siguiente;
                }
                _ => {
                    menu.submenu_foco = siguiente;
                    menu.submenu_hover = siguiente;
                }
            }
        }
        cx.notify();
    }

    fn activar_item_menu_album(
        &mut self,
        indice: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.menu_album.clone() else {
            return;
        };
        if menu.cerrando {
            return;
        }
        let items = self.items_menu_album(&menu);
        let Some(item) = items.get(indice).cloned() else {
            return;
        };
        if item.con_submenu {
            match item.accion {
                AccionMenu::AnadirLista => {
                    self.abrir_submenu_album(Submenu::Listas, indice, cx)
                }
                AccionMenu::AnadirCola => {
                    self.abrir_submenu_album(Submenu::Cola, indice, cx)
                }
                _ => {}
            }
            return;
        }
        self.cerrar_menu_album(cx);
        match item.accion {
            AccionMenu::Editar => self.abrir_editor_album(menu.album, window, cx),
            AccionMenu::BorrarAlbum => {
                self.abrir_confirmacion_borrar_album(menu.album, cx)
            }
            _ => {}
        }
        cx.notify();
    }

    fn activar_item_submenu_album(
        &mut self,
        indice: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.menu_album.clone() else {
            return;
        };
        if menu.cerrando {
            return;
        }
        match menu.submenu {
            Submenu::Listas => {
                if let Some(item) = self.items_submenu_listas_album(&menu).get(indice).cloned()
                {
                    self.ejecutar_accion_submenu_album(item.accion, &menu, window, cx);
                }
            }
            Submenu::Cola => {
                if let Some(item) = self.items_submenu_cola_album(&menu).get(indice).cloned() {
                    self.ejecutar_accion_submenu_album(item.accion, &menu, window, cx);
                }
            }
            Submenu::Ninguno | Submenu::Salida => {
                self.activar_item_menu_album(indice, window, cx)
            }
        }
    }

    fn abrir_submenu_album(&mut self, submenu: Submenu, padre: usize, cx: &mut Context<Self>) {
        if let Some(menu) = self.menu_album.as_mut() {
            if menu.submenu == submenu {
                menu.submenu = Submenu::Ninguno;
                menu.submenu_padre = None;
                menu.submenu_foco = None;
                menu.submenu_hover = None;
            } else {
                menu.submenu = submenu;
                menu.submenu_padre = Some(padre);
                menu.submenu_hover = None;
                menu.submenu_foco = if self.modo_teclado { Some(0) } else { None };
                self.generacion_submenu_menu = self.generacion_submenu_menu.wrapping_add(1);
            }
        }
        self.scroll_submenu_listas.set_offset(Point::default());
        self.scroll_submenu_cola.set_offset(Point::default());
        cx.notify();
    }

    fn cerrar_submenu_album(&mut self, cx: &mut Context<Self>) {
        let Some(menu) = self.menu_album.as_mut() else {
            return;
        };
        if menu.submenu == Submenu::Ninguno {
            return;
        }
        menu.submenu = Submenu::Ninguno;
        menu.submenu_hover = None;
        menu.submenu_foco = None;
        if let Some(padre) = menu.submenu_padre.take() {
            menu.foco = Some(padre);
        }
        cx.notify();
    }

    // -----------------------------------------------------------------
    // Construcción de opciones
    // -----------------------------------------------------------------

    fn colores_menu_interfaz(&self) -> ColoresMenu {
        let paleta = self.paleta_interfaz_estatica();
        ColoresMenu {
            acento: color(paleta.acento),
            tenue: color_texto_menu(&paleta),
            panel: color(paleta.panel_menu()),
            borde: color(paleta.borde),
            hover: color(paleta.hover()),
        }
    }

    fn colores_menu_cancion(
        &mut self,
        origen: OrigenCancion,
        cx: &mut Context<Self>,
    ) -> ColoresMenu {
        let en_inmersiva = self.estado_pantalla
            != crate::ui::reproductor::pantalla_completa::EstadoPantalla::Cerrada;
        let paleta: PaletaAlbum = if en_inmersiva {
            self.paleta_modal(cx)
        } else if origen == OrigenCancion::Reproductor {
            self.paleta_reproduccion(cx)
        } else {
            return self.colores_menu_interfaz();
        };
        ColoresMenu {
            acento: color(paleta.acento),
            tenue: color_texto_menu(&paleta),
            panel: color(paleta.panel_menu()),
            borde: color(paleta.borde),
            hover: color(paleta.hover()),
        }
    }

    fn puede_ir_al_album(&self, menu: &MenuCancion) -> bool {
        let compacto = menu.origen == OrigenCancion::Reproductor;
        let Some(pista) = self.pista_por_ruta_ref(&menu.ruta) else {
            return false;
        };
        let ya_en_su_album = match &self.vista {
            crate::ui::raiz::Vista::Album(indice) => self
                .coleccion
                .albums
                .get(*indice)
                .is_some_and(|album| album.pistas.iter().any(|otra| otra.ruta == pista.ruta)),
            _ => false,
        };
        compacto || (!ya_en_su_album && menu.origen != OrigenCancion::General
            || matches!(self.vista, crate::ui::raiz::Vista::Principal)
            || matches!(self.vista, crate::ui::raiz::Vista::Artista(_)))
    }

    fn items_menu_principal(&self, menu: &MenuCancion) -> Vec<ItemMenu> {
        let acento_c = menu.colores.acento;
        let tenue = menu.colores.tenue;
        let peligro_c = color(self.peligro_hex());
        let mut items = Vec::new();

        if !menu.seleccion.is_empty() {
            items.push(ItemMenu {
                accion: AccionMenu::QuitarSeleccion,
                icono: RUTA_ICONO_QUITAR,
                etiqueta: cadena(Clave::MenuQuitarSeleccion).into(),
                color: tenue,
                color_hover: acento_c,
                con_submenu: false,
                divisor_antes: false,
            });

            let todas_favoritas = menu
                .seleccion
                .iter()
                .all(|ruta| self.es_favorito(ruta));
            items.push(ItemMenu {
                accion: AccionMenu::Favorito {
                    quitar: todas_favoritas,
                },
                icono: if todas_favoritas {
                    RUTA_ICONO_FAVORITO_LLENO
                } else {
                    RUTA_ICONO_FAVORITOS
                },
                etiqueta: if todas_favoritas {
                    cadena(Clave::MenuQuitarFavoritos).into()
                } else {
                    cadena(Clave::MenuAnadirFavoritos).into()
                },
                color: tenue,
                color_hover: acento_c,
                con_submenu: false,
                divisor_antes: false,
            });
            items.push(ItemMenu {
                accion: AccionMenu::AnadirLista,
                icono: RUTA_ICONO_LISTA_REP,
                etiqueta: cadena(Clave::MenuAnadirLista).into(),
                color: tenue,
                color_hover: acento_c,
                con_submenu: true,
                divisor_antes: false,
            });
            items.push(ItemMenu {
                accion: AccionMenu::AnadirCola,
                icono: RUTA_ICONO_COLA,
                etiqueta: cadena(Clave::MenuAnadirCola).into(),
                color: tenue,
                color_hover: acento_c,
                con_submenu: true,
                divisor_antes: false,
            });
            let primera_en_album = menu
                .seleccion
                .first()
                .and_then(|ruta| {
                    self.coleccion.albums.iter().position(|album| {
                        album.pistas.iter().any(|pista| &pista.ruta == ruta)
                    })
                })
                .is_some_and(|indice| {
                    !matches!(&self.vista, crate::ui::raiz::Vista::Album(actual) if *actual == indice)
                });
            if primera_en_album {
                items.push(ItemMenu {
                    accion: AccionMenu::IrAlbumGrupo,
                    icono: RUTA_ICONO_ALBUMES,
                    etiqueta: cadena(Clave::MenuIrAlbum).into(),
                    color: tenue,
                    color_hover: acento_c,
                    con_submenu: false,
                    divisor_antes: false,
                });
            }

            let en_lista = match &self.vista {
                crate::ui::raiz::Vista::Lista(id) => Some(*id),
                _ => None,
            };
            let ambito = self.ambito_seleccion_actual();
            let en_cola = ambito == Some(crate::ui::seleccion::Ambito::Cola);
            let en_favoritos = ambito == Some(crate::ui::seleccion::Ambito::Favoritos);
            if let Some(id) = en_lista {
                items.push(ItemMenu {
                    accion: AccionMenu::QuitarListaGrupo,
                    icono: RUTA_ICONO_ELIMINAR,
                    etiqueta: cadena(Clave::MenuQuitarLista).into(),
                    color: peligro_c,
                    color_hover: peligro_c,
                    con_submenu: false,
                    divisor_antes: false,
                });
                let _ = id;
            }
            if en_cola {
                items.push(ItemMenu {
                    accion: AccionMenu::QuitarColaGrupo,
                    icono: RUTA_ICONO_ELIMINAR,
                    etiqueta: cadena(Clave::MenuQuitarLista).into(),
                    color: peligro_c,
                    color_hover: peligro_c,
                    con_submenu: false,
                    divisor_antes: true,
                });
            } else if !en_favoritos {
                items.push(ItemMenu {
                    accion: AccionMenu::EliminarGrupo,
                    icono: RUTA_ICONO_ELIMINAR,
                    etiqueta: cadena(Clave::ComunEliminar).into(),
                    color: peligro_c,
                    color_hover: peligro_c,
                    con_submenu: false,
                    divisor_antes: true,
                });
            }
            return items;
        }

        let compacto = menu.origen == OrigenCancion::Reproductor;
        let favorito = self.es_favorito(&menu.ruta);
        let con_seleccionar = !compacto && self.ambito_seleccion_actual().is_some();
        if con_seleccionar {
            items.push(ItemMenu {
                accion: AccionMenu::Seleccionar,
                icono: RUTA_ICONO_SELECCION_MULTIPLE,
                etiqueta: cadena(Clave::MenuSeleccionar).into(),
                color: tenue,
                color_hover: acento_c,
                con_submenu: false,
                divisor_antes: false,
            });
        }
        items.push(ItemMenu {
            accion: AccionMenu::Favorito { quitar: favorito },
            icono: if favorito {
                RUTA_ICONO_FAVORITO_LLENO
            } else {
                RUTA_ICONO_FAVORITOS
            },
            etiqueta: if favorito {
                cadena(Clave::MenuQuitarFavoritos).into()
            } else {
                cadena(Clave::MenuAnadirFavoritos).into()
            },
            color: tenue,
            color_hover: acento_c,
            con_submenu: false,
            divisor_antes: false,
        });
        items.push(ItemMenu {
            accion: AccionMenu::AnadirLista,
            icono: RUTA_ICONO_LISTA_REP,
            etiqueta: cadena(Clave::MenuAnadirLista).into(),
            color: tenue,
            color_hover: acento_c,
            con_submenu: true,
            divisor_antes: false,
        });
        if !compacto {
            items.push(ItemMenu {
                accion: AccionMenu::AnadirCola,
                icono: RUTA_ICONO_COLA,
                etiqueta: cadena(Clave::MenuAnadirCola).into(),
                color: tenue,
                color_hover: acento_c,
                con_submenu: true,
                divisor_antes: false,
            });
        }
        if menu.origen == OrigenCancion::General {
            items.push(ItemMenu {
                accion: AccionMenu::AbrirCarpeta,
                icono: RUTA_ICONO_CARPETA_ABIERTA,
                etiqueta: cadena(Clave::MenuAbrirCarpeta).into(),
                color: tenue,
                color_hover: acento_c,
                con_submenu: false,
                divisor_antes: false,
            });
        }
        if menu.origen != OrigenCancion::Lista
            && !compacto
            && self.pista_por_ruta_ref(&menu.ruta).is_some()
        {
            items.push(ItemMenu {
                accion: AccionMenu::Editar,
                icono: RUTA_ICONO_EDITAR,
                etiqueta: cadena(Clave::ComunEditar).into(),
                color: tenue,
                color_hover: acento_c,
                con_submenu: false,
                divisor_antes: false,
            });
        }
        if self.puede_ir_al_album(menu) {
            items.push(ItemMenu {
                accion: AccionMenu::IrAlbum,
                icono: RUTA_ICONO_ALBUMES,
                etiqueta: cadena(Clave::MenuIrAlbum).into(),
                color: tenue,
                color_hover: acento_c,
                con_submenu: false,
                divisor_antes: false,
            });
        }
        if compacto {
            items.push(ItemMenu {
                accion: AccionMenu::Salida,
                icono: RUTA_ICONO_VOLUMEN,
                etiqueta: cadena(Clave::MenuSalida).into(),
                color: tenue,
                color_hover: acento_c,
                con_submenu: true,
                divisor_antes: false,
            });
        }
        if menu.origen != OrigenCancion::Favoritos && !compacto {
            let (accion, icono, etiqueta) = match menu.origen {
                OrigenCancion::Cola => (
                    AccionMenu::QuitarCola,
                    RUTA_ICONO_ELIMINAR,
                    cadena(Clave::MenuQuitarLista).to_string(),
                ),
                OrigenCancion::Lista => (
                    AccionMenu::QuitarLista,
                    RUTA_ICONO_ELIMINAR,
                    cadena(Clave::MenuQuitarLista).to_string(),
                ),
                _ => (
                    AccionMenu::Eliminar,
                    RUTA_ICONO_ELIMINAR,
                    cadena(Clave::ComunEliminar).to_string(),
                ),
            };
            items.push(ItemMenu {
                accion,
                icono,
                etiqueta: etiqueta.into(),
                color: peligro_c,
                color_hover: peligro_c,
                con_submenu: false,
                divisor_antes: true,
            });
        }
        items
    }

    fn items_menu_album(&self, _menu: &MenuAlbum) -> Vec<ItemMenu> {
        let paleta = self.paleta_interfaz_estatica();
        let acento_c = color(paleta.acento);
        let tenue = color_texto_menu(&paleta);
        let peligro_c = color(self.peligro_hex());
        vec![
            ItemMenu {
                accion: AccionMenu::Editar,
                icono: RUTA_ICONO_EDITAR,
                etiqueta: cadena(Clave::MenuEditarAlbum).into(),
                color: tenue,
                color_hover: acento_c,
                con_submenu: false,
                divisor_antes: false,
            },
            ItemMenu {
                accion: AccionMenu::AnadirLista,
                icono: RUTA_ICONO_LISTA_REP,
                etiqueta: cadena(Clave::MenuAnadirLista).into(),
                color: tenue,
                color_hover: acento_c,
                con_submenu: true,
                divisor_antes: false,
            },
            ItemMenu {
                accion: AccionMenu::AnadirCola,
                icono: RUTA_ICONO_COLA,
                etiqueta: cadena(Clave::MenuAnadirCola).into(),
                color: tenue,
                color_hover: acento_c,
                con_submenu: true,
                divisor_antes: false,
            },
            ItemMenu {
                accion: AccionMenu::BorrarAlbum,
                icono: RUTA_ICONO_ELIMINAR,
                etiqueta: cadena(Clave::MenuBorrarAlbum).into(),
                color: peligro_c,
                color_hover: peligro_c,
                con_submenu: false,
                divisor_antes: false,
            },
        ]
    }

    fn rutas_album(&self, album: usize) -> Vec<PathBuf> {
        self.coleccion
            .albums
            .get(album)
            .map(|album| album.pistas.iter().map(|pista| pista.ruta.clone()).collect())
            .unwrap_or_default()
    }

    fn items_submenu_listas_para(
        &self,
        rutas: &[PathBuf],
        grupo: bool,
        lista_id: Option<u64>,
        colores: ColoresMenu,
    ) -> Vec<ItemMenu> {
        let acento_c = colores.acento;
        let tenue = colores.tenue;
        let mut items = vec![ItemMenu {
            accion: AccionMenu::CrearLista,
            icono: RUTA_ICONO_MAS,
            etiqueta: cadena(Clave::MenuNuevaLista).into(),
            color: acento_c,
            color_hover: acento_c,
            con_submenu: false,
            divisor_antes: false,
        }];
        for (id, nombre) in self
            .listas
            .listas
            .iter()
            .map(|lista| (lista.id, lista.nombre.clone()))
        {
            let en_todas = (grupo || lista_id == Some(id))
                && rutas.iter().all(|ruta| self.listas.contiene(id, ruta));
            let etiqueta = if en_todas {
                texto_con(
                    Clave::MenuQuitarListaNombre,
                    &[("{nombre}", &nombre)],
                )
            } else {
                nombre
            };
            items.push(ItemMenu {
                accion: AccionMenu::Lista {
                    id,
                    quitar: en_todas,
                },
                icono: RUTA_ICONO_LISTA_REP,
                etiqueta: etiqueta.into(),
                color: tenue,
                color_hover: tenue,
                con_submenu: false,
                divisor_antes: false,
            });
        }
        items
    }

    fn items_submenu_listas(&self, menu: &MenuCancion) -> Vec<ItemMenu> {
        let grupo = !menu.seleccion.is_empty();
        let rutas: &[PathBuf] = if grupo {
            &menu.seleccion
        } else {
            std::slice::from_ref(&menu.ruta)
        };
        self.items_submenu_listas_para(rutas, grupo, menu.lista_id, menu.colores)
    }

    fn items_submenu_listas_album(&self, menu: &MenuAlbum) -> Vec<ItemMenu> {
        let rutas = self.rutas_album(menu.album);
        self.items_submenu_listas_para(&rutas, true, None, self.colores_menu_interfaz())
    }

    fn items_submenu_cola_para(&self, rutas: &[PathBuf], colores: ColoresMenu) -> Vec<ItemMenu> {
        let tenue = colores.tenue;
        let es_actual = rutas.len() == 1
            && self
                .cola
                .actual()
                .is_some_and(|pista| pista.ruta == rutas[0]);
        let hay_otra = rutas
            .iter()
            .any(|ruta| self.cola.actual().is_none_or(|pista| pista.ruta != *ruta));
        let puede_anadir = !self.cola.pistas().is_empty() && (hay_otra || !es_actual);
        let tras_actual = puede_anadir && self.cola.indice_actual().is_some();
        let mut items = Vec::new();
        if puede_anadir {
            items.push(ItemMenu {
                accion: AccionMenu::ColaAlFinal,
                icono: RUTA_ICONO_COLA,
                etiqueta: cadena(Clave::MenuColaAlFinal).into(),
                color: tenue,
                color_hover: tenue,
                con_submenu: false,
                divisor_antes: false,
            });
        }
        if tras_actual {
            items.push(ItemMenu {
                accion: AccionMenu::ColaDespuesActual,
                icono: RUTA_ICONO_SIGUIENTE,
                etiqueta: cadena(Clave::MenuColaDespuesActual).into(),
                color: tenue,
                color_hover: tenue,
                con_submenu: false,
                divisor_antes: false,
            });
        }
        items.push(ItemMenu {
            accion: AccionMenu::ReproducirNuevaCola,
            icono: RUTA_ICONO_PLAY,
            etiqueta: cadena(Clave::MenuReproducirNuevaCola).into(),
            color: tenue,
            color_hover: tenue,
            con_submenu: false,
            divisor_antes: false,
        });
        items
    }

    fn items_submenu_cola(&self, menu: &MenuCancion) -> Vec<ItemMenu> {
        if menu.seleccion.is_empty() {
            self.items_submenu_cola_para(std::slice::from_ref(&menu.ruta), menu.colores)
        } else {
            self.items_submenu_cola_para(&menu.seleccion, menu.colores)
        }
    }

    fn items_submenu_cola_album(&self, menu: &MenuAlbum) -> Vec<ItemMenu> {
        let rutas = self.rutas_album(menu.album);
        self.items_submenu_cola_para(&rutas, self.colores_menu_interfaz())
    }

    fn items_submenu_salida(&self, menu: &MenuCancion) -> Vec<ItemMenu> {
        let activa = self.motor.as_ref().map(|motor| motor.salida().id);
        let tenue = menu.colores.tenue;
        let acento = menu.colores.acento;
        self.dispositivos_salida
            .iter()
            .map(|dispositivo| {
                let actual = activa.as_deref() == Some(dispositivo.id.as_str());
                ItemMenu {
                    accion: AccionMenu::SalidaDispositivo(dispositivo.id.clone()),
                    icono: if actual {
                        RUTA_ICONO_SELECCIONAR_LLENO
                    } else {
                        RUTA_ICONO_SELECCIONAR
                    },
                    etiqueta: dispositivo.nombre.clone().into(),
                    color: if actual { acento } else { tenue },
                    color_hover: acento,
                    con_submenu: false,
                    divisor_antes: false,
                }
            })
            .collect()
    }

    fn ejecutar_accion_submenu_album(
        &mut self,
        accion: AccionMenu,
        menu: &MenuAlbum,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rutas = self.rutas_album(menu.album);
        self.cerrar_menu_album(cx);
        match accion {
            AccionMenu::CrearLista => {
                self.abrir_formulario_lista(None, Some(rutas), window, cx);
            }
            AccionMenu::Lista { id, quitar } => {
                if quitar {
                    self.quitar_de_lista_muchas(id, &rutas, cx);
                } else {
                    self.anadir_a_lista_muchas(id, &rutas, cx);
                }
                cx.notify();
            }
            AccionMenu::ColaAlFinal => {
                self.anadir_a_cola(&rutas, false, cx);
                self.mostrar_aviso(cadena(Clave::AvisoHecho), false, cx);
                cx.notify();
            }
            AccionMenu::ColaDespuesActual => {
                self.anadir_a_cola(&rutas, true, cx);
                self.mostrar_aviso(cadena(Clave::AvisoHecho), false, cx);
                cx.notify();
            }
            AccionMenu::ReproducirNuevaCola => {
                self.reproducir_en_nueva_cola(&rutas, cx);
                self.mostrar_aviso(cadena(Clave::AvisoHecho), false, cx);
                cx.notify();
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------
    // Ejecución de opciones
    // -----------------------------------------------------------------

    fn ejecutar_accion_menu(
        &mut self,
        accion: AccionMenu,
        menu: &MenuCancion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rutas: Vec<PathBuf> = if menu.seleccion.is_empty() {
            vec![menu.ruta.clone()]
        } else {
            menu.seleccion.clone()
        };
        match accion {
            AccionMenu::Seleccionar => {
                self.cerrar_menu_cancion(cx);
                if let Some(ambito) = self.ambito_seleccion_actual() {
                    let ruta = menu.ruta.clone();
                    self.iniciar_seleccion(&ambito, &ruta, cx);
                }
            }
            AccionMenu::Favorito { quitar } => {
                self.cerrar_menu_cancion(cx);
                if menu.seleccion.is_empty() {
                    let estaba = self.es_favorito(&menu.ruta);
                    let ruta = menu.ruta.clone();
                    self.alternar_favorito(&ruta, cx);
                    let aviso = if estaba {
                        cadena(Clave::AvisoQuitadoFavoritos)
                    } else {
                        cadena(Clave::AvisoAnadidoFavoritos)
                    };
                    self.mostrar_aviso(aviso, false, cx);
                } else {
                    self.aplicar_favoritos_seleccion(&rutas, quitar, cx);
                }
            }
            AccionMenu::QuitarSeleccion => {
                self.cerrar_menu_cancion(cx);
                self.seleccion_lista = None;
                cx.notify();
            }
            AccionMenu::AbrirCarpeta => {
                self.cerrar_menu_cancion(cx);
                crate::utils::carpeta::abrir_contenedor(&menu.ruta);
            }
            AccionMenu::Editar => {
                self.cerrar_menu_cancion(cx);
                self.abrir_editor_pista(&menu.ruta, window, cx);
            }
            AccionMenu::IrAlbum | AccionMenu::IrAlbumGrupo => {
                self.cerrar_menu_cancion(cx);
                if let Some(ruta) = rutas.first() {
                let mut indice_album = None;
                    if let Some(album) = &self.coleccion.albums.iter().position(|album| {
                        album.pistas.iter().any(|pista| &pista.ruta == ruta)
                    }) {
                        indice_album = Some(*album);
                    }
                    if let Some(indice) = indice_album {
                        self.seleccion_lista = None;
                        self.abrir_album_sin_transicion(indice, cx);
                        self.cerrar_pantalla(cx);
                    }
                }
            }
            AccionMenu::QuitarLista => {
                self.cerrar_menu_cancion(cx);
                if let Some(id) = menu.lista_id {
                    let ruta = menu.ruta.clone();
                    self.quitar_de_lista_muchas(id, &[ruta], cx);
                }
                self.seleccion_lista = None;
                cx.notify();
            }
            AccionMenu::QuitarListaGrupo => {
                self.cerrar_menu_cancion(cx);
                if let crate::ui::raiz::Vista::Lista(id) = &self.vista {
                    let id = *id;
                    self.quitar_de_lista_muchas(id, &rutas, cx);
                }
                self.seleccion_lista = None;
                cx.notify();
            }
            AccionMenu::Eliminar => {
                self.cerrar_menu_cancion(cx);
                self.abrir_confirmacion_papelera(
                    menu.ruta.clone(),
                    menu.titulo.clone(),
                    cx,
                );
            }
            AccionMenu::EliminarGrupo => {
                self.cerrar_menu_cancion(cx);
                self.abrir_confirmacion_papelera_varias(rutas, cx);
            }
            AccionMenu::QuitarCola => {
                self.cerrar_menu_cancion(cx);
                if let Some(indice) = menu.indice_cola {
                    self.quitar_de_cola(indice, cx);
                }
                self.seleccion_lista = None;
                cx.notify();
            }
            AccionMenu::QuitarColaGrupo => {
                self.cerrar_menu_cancion(cx);
                self.quitar_varias_de_cola(&rutas, cx);
                self.seleccion_lista = None;
                cx.notify();
            }
            AccionMenu::CrearLista => {
                self.cerrar_menu_cancion(cx);
                let pendientes = if menu.seleccion.is_empty() {
                    vec![menu.ruta.clone()]
                } else {
                    menu.seleccion.clone()
                };
                self.abrir_formulario_lista(None, Some(pendientes), window, cx);
            }
            AccionMenu::Lista { id, quitar } => {
                self.cerrar_menu_cancion(cx);
                if quitar {
                    self.quitar_de_lista_muchas(id, &rutas, cx);
                } else {
                    self.anadir_a_lista_muchas(id, &rutas, cx);
                }
                self.seleccion_lista = None;
                cx.notify();
            }
            AccionMenu::ColaAlFinal => {
                self.cerrar_menu_cancion(cx);
                self.anadir_a_cola(&rutas, false, cx);
                self.seleccion_lista = None;
                self.mostrar_aviso(cadena(Clave::AvisoHecho), false, cx);
                cx.notify();
            }
            AccionMenu::ColaDespuesActual => {
                self.cerrar_menu_cancion(cx);
                self.anadir_a_cola(&rutas, true, cx);
                self.seleccion_lista = None;
                self.mostrar_aviso(cadena(Clave::AvisoHecho), false, cx);
                cx.notify();
            }
            AccionMenu::ReproducirNuevaCola => {
                self.cerrar_menu_cancion(cx);
                self.reproducir_en_nueva_cola(&rutas, cx);
                self.seleccion_lista = None;
                self.mostrar_aviso(cadena(Clave::AvisoHecho), false, cx);
                cx.notify();
            }
            AccionMenu::SalidaDispositivo(id) => {
                self.cerrar_menu_cancion(cx);
                self.elegir_salida_audio(id, cx);
            }
            AccionMenu::AnadirLista
            | AccionMenu::AnadirCola
            | AccionMenu::Salida
            | AccionMenu::BorrarAlbum => {}
        }
    }

    // -----------------------------------------------------------------
    // Render de los menús
    // -----------------------------------------------------------------

    pub(super) fn render_menu_cancion(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.menu_cancion.clone()?;
        let colores = menu.colores;
        let acento_c = colores.acento;
        let tenue = colores.tenue;
        let fondo_panel = colores.panel;
        let borde_c = colores.borde;
        let debil = cx.entity().downgrade();
        let viewport = window.viewport_size();
        let ancho_px = a_diseno(f32::from(viewport.width));
        let alto_px = a_diseno(f32::from(viewport.height));

        let items = self.items_menu_principal(&menu);
        let opciones = items.len();
        let con_divisor = items.iter().any(|item| item.divisor_antes);
        let alto_items = (alto_px - 76.0).max(120.0);
        let alto_estimado = alto_menu(opciones, con_divisor).min(alto_items + 64.0);
        let pos_x = a_diseno(f32::from(menu.posicion.x));
        let pos_y = a_diseno(f32::from(menu.posicion.y));
        let arriba_ancla = menu.anclar_arriba;
        let izquierda = if arriba_ancla || menu.anclar_derecha {
            // `posicion.x` es el borde derecho del botón que ancla el menú.
            (pos_x - ANCHO_MENU)
                .min(ancho_px - ANCHO_MENU - MARGEN_MENU)
                .max(MARGEN_MENU)
        } else {
            pos_x
                .min(ancho_px - ANCHO_MENU - MARGEN_MENU)
                .max(MARGEN_MENU)
        };
        let arriba = if arriba_ancla {
            // `posicion.y` es el borde superior del botón: el menú queda
            // encima, alineado por abajo con él.
            (pos_y - alto_estimado - MARGEN_MENU)
                .min(alto_px - alto_estimado - MARGEN_MENU)
                .max(MARGEN_MENU)
        } else {
            pos_y
                .min(alto_px - alto_estimado - MARGEN_MENU)
                .max(MARGEN_MENU)
        };
        let direccion_arriba =
            arriba_ancla || pos_y + alto_estimado + MARGEN_MENU > alto_px;

        let mut columna = div().flex().flex_col().w_full();
        let mut divisor_pendiente = false;
        for (indice, item) in items.iter().enumerate() {
            if item.divisor_antes && !divisor_pendiente {
                divisor_pendiente = true;
                columna = columna.child(
                    div()
                        .h(px(1.0))
                        .mx(px(ESPACIO_S))
                        .my(px(ESPACIO_S))
                        .bg(borde_c),
                );
            }
            let activo = menu.hover == Some(indice) || menu.foco == Some(indice);
            let enfocado = self.modo_teclado && menu.foco == Some(indice);
            let item_visual = item_menu_visual(
                SharedString::from(format!("menu_cancion_item_{indice}")),
                item.icono,
                item.etiqueta.clone(),
                if activo { item.color_hover } else { item.color },
                activo,
                enfocado,
                item.con_submenu,
                ANCHO_ETIQUETA,
                colores,
                if item.accion.es_peligrosa() {
                    peligro_hover()
                } else {
                    colores.hover
                },
                {
                    let debil = debil.clone();
                    move |_, window, cx| {
                        debil
                            .update(cx, |this, cx| {
                                this.activar_item_menu_principal(indice, window, cx)
                            })
                            .ok();
                    }
                },
                {
                    let debil = debil.clone();
                    move |hover, _window, cx| {
                        debil
                            .update(cx, |this, cx| {
                                if let Some(menu) = this.menu_cancion.as_mut() {
                                    let nuevo = if hover { Some(indice) } else { None };
                                    if hover {
                                        if menu.hover != nuevo {
                                            menu.hover = nuevo;
                                            if this.modo_teclado {
                                                menu.foco = nuevo;
                                            }
                                            cx.notify();
                                        }
                                    } else if menu.hover == nuevo {
                                        menu.hover = None;
                                        cx.notify();
                                    }
                                }
                            })
                            .ok();
                    }
                },
            );
            columna = columna.child(item_visual);
        }

        let fondo = div()
            .id("menu_cancion_fondo")
            .occlude()
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, {
                let debil = debil.clone();
                move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| this.cerrar_menu_cancion(cx))
                        .ok();
                }
            })
            .on_mouse_down(MouseButton::Right, {
                let debil = debil.clone();
                move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| this.cerrar_menu_cancion(cx))
                        .ok();
                }
            });
        let scroll_menu = self.scroll_menu.clone();
        let scroll_menu_rueda = self.scroll_menu.clone();
        let contenido_items = div()
            .relative()
            .flex()
            .flex_col()
            .min_h(px(0.0))
            .w_full()
            .max_h(px(alto_items))
            .child(
                div()
                    .id("menu_cancion_items")
                    .flex()
                    .flex_col()
                    .min_h(px(0.0))
                    .w_full()
                    .max_h(px(alto_items))
                    .overflow_y_scroll()
                    .track_scroll(&scroll_menu)
                    .child(columna),
            )
            .child(RuedaSuave::nueva("rueda_menu_cancion", scroll_menu_rueda));

        let contenido = div()
            .id("menu_cancion")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(ANCHO_MENU - 2.0))
            .px(px(PADDING_PANEL_H))
            .py(px(PADDING_PANEL_V))
            .gap(px(SEPARACION_PANEL))
            .child(
                div()
                    .px(px(ESPACIO_S))
                    .py(px(ESPACIO_S))
                    .text_size(px(TEXTO_S))
                    .text_color(tenue)
                    .font_family(familia_ui())
                    .truncate()
                    .child(menu.titulo.clone()),
            )
            .child(div().h(px(1.0)).mx(px(ESPACIO_S)).mb(px(ESPACIO_S)).bg(borde_c))
            .child(contenido_items);

        let panel = div()
            .occlude()
            .absolute()
            .rounded(px(6.0))
            .border_1()
            .border_color(borde_c)
            .bg(fondo_panel)
            .shadow(sombra_menu())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(contenido);

        let generacion = self.generacion_menu_cancion;
        let desde_derecha = pos_x > izquierda + 0.5;
        let esquina = match (desde_derecha, direccion_arriba) {
            (false, false) => EsquinaDespliegue::ArribaIzquierda,
            (true, false) => EsquinaDespliegue::ArribaDerecha,
            (false, true) => EsquinaDespliegue::AbajoIzquierda,
            (true, true) => EsquinaDespliegue::AbajoDerecha,
        };
        let animado = panel_desplegable(
            panel,
            "menu_cancion_anim",
            "menu_cancion",
            generacion,
            menu.cerrando,
            CajaDespliegue {
                izquierda,
                arriba,
                ancho: ANCHO_MENU,
                alto_estimado,
                borde: 1.0,
                esquina,
            },
            window,
            cx,
        );

        let mut raiz = div()
            .absolute()
            .inset_0()
            .child(fondo)
            .child(animado);

        // Bloqueo de rueda fuera de los paneles abiertos.
        let scroll_menu_rueda = self.scroll_menu.clone();
        let scroll_listas_rueda = self.scroll_submenu_listas.clone();
        let scroll_cola_rueda = self.scroll_submenu_cola.clone();
        let submenu_abierto = menu.submenu;
        raiz = raiz.child(
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let menu_handle = scroll_menu_rueda.clone();
                    let listas_handle = scroll_listas_rueda.clone();
                    let cola_handle = scroll_cola_rueda.clone();
                    window.on_mouse_event(move |evento: &ScrollEvent, fase, _window, cx| {
                        if fase != DispatchPhase::Capture {
                            return;
                        }
                        let pos = evento.position;
                        if menu_handle.bounds().contains(&pos) {
                            return;
                        }
                        if submenu_abierto == Submenu::Listas
                            && listas_handle.bounds().contains(&pos)
                        {
                            return;
                        }
                        if matches!(
                            submenu_abierto,
                            Submenu::Cola | Submenu::Salida
                        ) && cola_handle.bounds().contains(&pos)
                        {
                            return;
                        }
                        crate::comps::foco::marcar_raton();
                        cx.stop_propagation();
                    });
                },
            )
            .absolute()
            .inset_0(),
        );

        if menu.submenu == Submenu::Listas {
            let items = self.items_submenu_listas(&menu);
            raiz = raiz.child(self.render_submenu_listas(
                items,
                menu.submenu_hover,
                menu.submenu_foco,
                self.generacion_submenu_menu,
                false,
                ANCHO_MENU,
                izquierda,
                arriba,
                ancho_px,
                alto_px,
                colores,
                window,
                cx,
            ));
        } else if menu.submenu == Submenu::Cola {
            let items = self.items_submenu_cola(&menu);
            raiz = raiz.child(self.render_submenu_items(
                "submenu_cola",
                cadena(Clave::MenuAnadirCola).into(),
                items,
                None,
                menu.submenu_hover,
                menu.submenu_foco,
                self.generacion_submenu_menu,
                false,
                ANCHO_MENU,
                izquierda,
                arriba,
                ancho_px,
                alto_px,
                colores,
                window,
                cx,
            ));
        } else if menu.submenu == Submenu::Salida {
            let items = self.items_submenu_salida(&menu);
            let vacio: Option<SharedString> = self
                .dispositivos_salida
                .is_empty()
                .then(|| cadena(Clave::MenuSinSalida).into());
            raiz = raiz.child(self.render_submenu_items(
                "submenu_salida",
                cadena(Clave::MenuSalida).into(),
                items,
                vacio,
                menu.submenu_hover,
                menu.submenu_foco,
                self.generacion_submenu_menu,
                false,
                ANCHO_MENU,
                izquierda,
                arriba,
                ancho_px,
                alto_px,
                colores,
                window,
                cx,
            ));
        }

        let _ = acento_c;
        Some(raiz.into_any_element())
    }

    fn actualizar_submenu_hover(
        &mut self,
        es_album: bool,
        indice: usize,
        hover: bool,
        cx: &mut Context<Self>,
    ) {
        if es_album {
            if let Some(menu) = self.menu_album.as_mut() {
                if hover {
                    if menu.submenu_hover != Some(indice) {
                        menu.submenu_hover = Some(indice);
                        if self.modo_teclado {
                            menu.submenu_foco = Some(indice);
                        }
                        cx.notify();
                    }
                } else if menu.submenu_hover == Some(indice) {
                    menu.submenu_hover = None;
                    cx.notify();
                }
            }
        } else if let Some(menu) = self.menu_cancion.as_mut() {
            if hover {
                if menu.submenu_hover != Some(indice) {
                    menu.submenu_hover = Some(indice);
                    if self.modo_teclado {
                        menu.submenu_foco = Some(indice);
                    }
                    cx.notify();
                }
            } else if menu.submenu_hover == Some(indice) {
                menu.submenu_hover = None;
                cx.notify();
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_submenu_listas(
        &mut self,
        items: Vec<ItemMenu>,
        submenu_hover: Option<usize>,
        submenu_foco: Option<usize>,
        generacion: u64,
        es_album: bool,
        ancho_padre: f32,
        izquierda: f32,
        arriba: f32,
        ancho_px: f32,
        alto_px: f32,
        colores: ColoresMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let acento_c = colores.acento;
        let tenue = colores.tenue;
        let borde_c = colores.borde;
        let fondo_panel = colores.panel;
        let debil = cx.entity().downgrade();
        let sin_listas = self.listas.listas.is_empty();
        let abre_derecha =
            izquierda + ancho_padre + 6.0 + ANCHO_SUBMENU <= ancho_px - MARGEN_MENU;
        let izquierda_sub = if abre_derecha {
            izquierda + ancho_padre + 6.0
        } else {
            (izquierda - ANCHO_SUBMENU - 6.0).max(MARGEN_MENU)
        };
        let opciones_lista = items.len().saturating_sub(1).min(8);
        let alto_sub = alto_menu(1 + opciones_lista, false)
            + if sin_listas { 28.0 } else { 0.0 };
        let arriba_sub = arriba.min(alto_px - alto_sub - MARGEN_MENU).max(MARGEN_MENU);

        let mut contenido = div()
            .id("submenu_listas")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(ANCHO_SUBMENU - 2.0))
            .px(px(PADDING_PANEL_H))
            .py(px(PADDING_PANEL_V))
            .gap(px(SEPARACION_PANEL))
            .child(
                div()
                    .px(px(ESPACIO_S))
                    .py(px(ESPACIO_S))
                    .text_size(px(TEXTO_S))
                    .text_color(tenue)
                    .font_family(familia_ui())
                    .child(cadena(Clave::MenuAnadirLista)),
            )
            .child(div().h(px(1.0)).mx(px(ESPACIO_S)).mb(px(ESPACIO_S)).bg(borde_c));

        let mut items_submenu = div().flex().flex_col().w_full();
        let mut lista_items = div().flex().flex_col().flex_1().min_h(px(0.0)).w_full();
        for (indice, item) in items.iter().enumerate() {
            let activo = if indice == 0 {
                submenu_hover == Some(0) || submenu_foco == Some(0)
            } else {
                submenu_hover == Some(indice) || submenu_foco == Some(indice)
            };
            let enfocado = self.modo_teclado && submenu_foco == Some(indice);
            let color_texto = if indice == 0 {
                acento_c
            } else {
                item.color
            };
            let visual = item_menu_visual(
                SharedString::from(format!("submenu_lista_item_{indice}")),
                item.icono,
                item.etiqueta.clone(),
                color_texto,
                activo,
                enfocado,
                false,
                ANCHO_ETIQUETA_SUBMENU,
                colores,
                if item.accion.es_peligrosa() {
                    peligro_hover()
                } else {
                    colores.hover
                },
                {
                    let debil = debil.clone();
                    move |_, window, cx| {
                        debil
                            .update(cx, |this, cx| {
                                if es_album {
                                    this.activar_item_submenu_album(indice, window, cx)
                                } else {
                                    this.activar_item_submenu(indice, window, cx)
                                }
                            })
                            .ok();
                    }
                },
                {
                    let debil = debil.clone();
                    move |hover, _window, cx| {
                        debil
                            .update(cx, |this, cx| {
                                this.actualizar_submenu_hover(es_album, indice, hover, cx)
                            })
                            .ok();
                    }
                },
            );
            if indice == 0 {
                items_submenu = items_submenu.child(visual);
            } else {
                lista_items = lista_items.child(visual);
            }
        }
        if sin_listas {
            lista_items = lista_items.child(
                div()
                    .px(px(ESPACIO_S))
                    .py(px(ESPACIO_S))
                    .text_size(px(TEXTO_S))
                    .text_color(tenue)
                    .font_family(familia_ui())
                    .child(cadena(Clave::ComunSinListas)),
            );
        }
        let scroll = self.scroll_submenu_listas.clone();
        let scroll_rueda = self.scroll_submenu_listas.clone();
        items_submenu = items_submenu.child(
            div()
                .relative()
                .flex()
                .flex_col()
                .min_h(px(0.0))
                .w_full()
                .max_h(px(8.0 * ALTO_ITEM_MENU))
                .child(
                    div()
                        .id("submenu_listas_items")
                        .flex()
                        .flex_col()
                        .min_h(px(0.0))
                        .w_full()
                        .max_h(px(8.0 * ALTO_ITEM_MENU))
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .child(lista_items),
                )
                .child(RuedaSuave::nueva("rueda_submenu_listas", scroll_rueda)),
        );
        contenido = contenido.child(items_submenu);
        let panel = div()
            .occlude()
            .absolute()
            .rounded(px(6.0))
            .border_1()
            .border_color(borde_c)
            .bg(fondo_panel)
            .shadow(sombra_menu())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(contenido);
        panel_desplegable(
            panel,
            "submenu_listas_anim",
            "submenu_listas",
            generacion,
            false,
            CajaDespliegue {
                izquierda: izquierda_sub,
                arriba: arriba_sub,
                ancho: ANCHO_SUBMENU,
                alto_estimado: alto_sub,
                borde: 1.0,
                esquina: if abre_derecha {
                    EsquinaDespliegue::ArribaIzquierda
                } else {
                    EsquinaDespliegue::ArribaDerecha
                },
            },
            window,
            cx,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_submenu_items(
        &mut self,
        id: &'static str,
        titulo: SharedString,
        items: Vec<ItemMenu>,
        vacio: Option<SharedString>,
        submenu_hover: Option<usize>,
        submenu_foco: Option<usize>,
        generacion: u64,
        es_album: bool,
        ancho_padre: f32,
        izquierda: f32,
        arriba: f32,
        ancho_px: f32,
        alto_px: f32,
        colores: ColoresMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const MAX_VISIBLES: usize = 8;
        let tenue = colores.tenue;
        let borde_c = colores.borde;
        let fondo_panel = colores.panel;
        let debil = cx.entity().downgrade();
        let ancho_sub = ANCHO_SUBMENU;
        let abre_derecha = izquierda + ancho_padre + 6.0 + ancho_sub <= ancho_px - 8.0;
        let izquierda_sub = if abre_derecha {
            izquierda + ancho_padre + 6.0
        } else {
            (izquierda - ancho_sub - 6.0).max(MARGEN_MENU)
        };
        let visibles = items.len().clamp(1, MAX_VISIBLES);
        let alto = alto_menu(1 + visibles, false)
            + if vacio.is_some() { 28.0 } else { 0.0 };
        let arriba_sub = arriba.min(alto_px - alto - MARGEN_MENU).max(MARGEN_MENU);
        let alto_lista = visibles as f32 * ALTO_ITEM_MENU;

        let mut contenido = div()
            .id(SharedString::from(id))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(ancho_sub - 2.0))
            .px(px(PADDING_PANEL_H))
            .py(px(PADDING_PANEL_V))
            .gap(px(SEPARACION_PANEL))
            .child(
                div()
                    .px(px(ESPACIO_S))
                    .py(px(ESPACIO_S))
                    .text_size(px(TEXTO_S))
                    .text_color(tenue)
                    .font_family(familia_ui())
                    .truncate()
                    .child(titulo),
            )
            .child(div().h(px(1.0)).mx(px(ESPACIO_S)).mb(px(ESPACIO_S)).bg(borde_c));
        let mut lista_items = div().flex().flex_col().w_full();
        for (indice, item) in items.iter().enumerate() {
            let activo = submenu_hover == Some(indice) || submenu_foco == Some(indice);
            let enfocado = self.modo_teclado && submenu_foco == Some(indice);
            lista_items = lista_items.child(item_menu_visual(
                SharedString::from(format!("{id}_item_{indice}")),
                item.icono,
                item.etiqueta.clone(),
                if activo { item.color_hover } else { item.color },
                activo,
                enfocado,
                false,
                ANCHO_ETIQUETA_SUBMENU,
                colores,
                if item.accion.es_peligrosa() {
                    peligro_hover()
                } else {
                    colores.hover
                },
                {
                    let debil = debil.clone();
                    move |_, window, cx| {
                        debil
                            .update(cx, |this, cx| {
                                if es_album {
                                    this.activar_item_submenu_album(indice, window, cx)
                                } else {
                                    this.activar_item_submenu(indice, window, cx)
                                }
                            })
                            .ok();
                    }
                },
                {
                    let debil = debil.clone();
                    move |hover, _window, cx| {
                        debil
                            .update(cx, |this, cx| {
                                this.actualizar_submenu_hover(es_album, indice, hover, cx)
                            })
                            .ok();
                    }
                },
            ));
        }
        let scroll = self.scroll_submenu_cola.clone();
        let scroll_rueda = self.scroll_submenu_cola.clone();
        contenido = contenido.child(
            div()
                .relative()
                .flex()
                .flex_col()
                .min_h(px(0.0))
                .w_full()
                .max_h(px(alto_lista))
                .child(
                    div()
                        .id(SharedString::from(format!("{id}_items")))
                        .flex()
                        .flex_col()
                        .min_h(px(0.0))
                        .w_full()
                        .max_h(px(alto_lista))
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .child(lista_items),
                )
                .child(RuedaSuave::nueva(
                    SharedString::from(format!("rueda_{id}")),
                    scroll_rueda,
                )),
        );
        if let Some(vacio) = vacio {
            contenido = contenido.child(
                div()
                    .px(px(ESPACIO_S))
                    .py(px(ESPACIO_S))
                    .text_size(px(TEXTO_S))
                    .text_color(tenue)
                    .font_family(familia_ui())
                    .child(vacio),
            );
        }
        let panel = div()
            .occlude()
            .absolute()
            .rounded(px(6.0))
            .border_1()
            .border_color(borde_c)
            .bg(fondo_panel)
            .shadow(sombra_menu())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(contenido);
        panel_desplegable(
            panel,
            SharedString::from(format!("{id}_anim")),
            SharedString::from(id),
            generacion,
            false,
            CajaDespliegue {
                izquierda: izquierda_sub,
                arriba: arriba_sub,
                ancho: ancho_sub,
                alto_estimado: alto,
                borde: 1.0,
                esquina: if abre_derecha {
                    EsquinaDespliegue::ArribaIzquierda
                } else {
                    EsquinaDespliegue::ArribaDerecha
                },
            },
            window,
            cx,
        )
    }

    // -----------------------------------------------------------------
    // Menú «Opciones» del álbum
    // -----------------------------------------------------------------

    pub(super) fn alternar_menu_album(&mut self, cx: &mut Context<Self>) {
        if self
            .menu_album
            .as_ref()
            .is_some_and(|menu| !menu.cerrando)
        {
            self.cerrar_menu_album(cx);
            return;
        }
        let crate::ui::raiz::Vista::Album(album) = self.vista else {
            return;
        };
        self.generacion_menu_album = self.generacion_menu_album.wrapping_add(1);
        self.menu_album = Some(MenuAlbum {
            album,
            cerrando: false,
            hover: None,
            foco: if self.modo_teclado { Some(0) } else { None },
            submenu: Submenu::Ninguno,
            submenu_padre: None,
            submenu_hover: None,
            submenu_foco: None,
        });
        cx.notify();
    }

    pub(super) fn cerrar_menu_album(&mut self, cx: &mut Context<Self>) {
        if self
            .menu_album
            .as_ref()
            .is_some_and(|menu| !menu.cerrando)
        {
            self.generacion_menu_album = self.generacion_menu_album.wrapping_add(1);
            let generacion = self.generacion_menu_album;
            if let Some(menu) = self.menu_album.as_mut() {
                menu.cerrando = true;
                menu.submenu = Submenu::Ninguno;
                menu.submenu_padre = None;
            }
            let espera = espera_cierre_menu(cx.reduce_motion());
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(espera).await;
                this.update(cx, |this, cx| {
                    if this.generacion_menu_album == generacion
                        && this
                            .menu_album
                            .as_ref()
                            .is_some_and(|menu| menu.cerrando)
                    {
                        this.menu_album = None;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
            cx.notify();
        }
    }

    pub(super) fn cerrar_menu_album_sin_animacion(&mut self, _cx: &mut Context<Self>) {
        if self.menu_album.take().is_some() {
            self.generacion_menu_album = self.generacion_menu_album.wrapping_add(1);
        }
    }

    pub(super) fn render_menu_album(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.menu_album.clone()?;
        let colores = self.colores_menu_interfaz();
        let borde_c = colores.borde;
        let fondo_panel = colores.panel;
        let debil = cx.entity().downgrade();
        let bounds = self.bounds_opciones_album.get();
        let viewport = window.viewport_size();
        let ancho_px = a_diseno(f32::from(viewport.width));
        let alto_px = a_diseno(f32::from(viewport.height));
        let items = self.items_menu_album(&menu);
        let alto = alto_menu_sin_cabecera(items.len());
        let valido = f32::from(bounds.size.width) > 0.5
            && f32::from(bounds.size.height) > 0.5;
        let derecha = if valido {
            a_diseno(f32::from(bounds.origin.x + bounds.size.width))
        } else {
            ancho_px - 12.0
        };
        let izquierda = (derecha - ANCHO_MENU_ALBUM)
            .max(MARGEN_MENU)
            .min(ancho_px - ANCHO_MENU_ALBUM - MARGEN_MENU);
        let debajo = if valido {
            a_diseno(f32::from(bounds.origin.y + bounds.size.height)) + 6.0
        } else {
            44.0
        };
        let direccion_arriba = valido && debajo + alto + MARGEN_MENU > alto_px;
        let arriba = if direccion_arriba {
            (a_diseno(f32::from(bounds.origin.y)) - alto - 6.0).max(MARGEN_MENU)
        } else {
            debajo
        };

        let mut columna = div().flex().flex_col().w_full();
        for (indice, item) in items.into_iter().enumerate() {
            let activo = menu.hover == Some(indice) || menu.foco == Some(indice);
            let enfocado = self.modo_teclado && menu.foco == Some(indice);
            let id = match item.accion {
                AccionMenu::Editar => "opcion_editar_album",
                AccionMenu::AnadirLista => "opcion_anadir_lista_album",
                AccionMenu::AnadirCola => "opcion_anadir_cola_album",
                _ => "opcion_borrar_album",
            };
            columna = columna.child(item_menu_visual(
                SharedString::from(id),
                item.icono,
                item.etiqueta.clone(),
                if activo { item.color_hover } else { item.color },
                activo,
                enfocado,
                item.con_submenu,
                ANCHO_ETIQUETA,
                colores,
                if item.accion.es_peligrosa() {
                    peligro_hover()
                } else {
                    colores.hover
                },
                {
                    let debil = debil.clone();
                    move |_, window, cx| {
                        debil
                            .update(cx, |this, cx| {
                                this.activar_item_menu_album(indice, window, cx)
                            })
                            .ok();
                    }
                },
                {
                    let debil = debil.clone();
                    move |hover, _window, cx| {
                        debil
                            .update(cx, |this, cx| {
                                if let Some(menu) = this.menu_album.as_mut() {
                                    if hover {
                                        if menu.hover != Some(indice) {
                                            menu.hover = Some(indice);
                                            if this.modo_teclado {
                                                menu.foco = Some(indice);
                                            }
                                            cx.notify();
                                        }
                                    } else if menu.hover == Some(indice) {
                                        menu.hover = None;
                                        cx.notify();
                                    }
                                }
                            })
                            .ok();
                    }
                },
            ));
        }

        let fondo = div()
            .id("menu_album_fondo")
            .occlude()
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, {
                let debil = debil.clone();
                move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| this.cerrar_menu_album(cx))
                        .ok();
                }
            })
            .on_mouse_down(MouseButton::Right, {
                let debil = debil.clone();
                move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| this.cerrar_menu_album(cx))
                        .ok();
                }
            });
        let contenido = div()
            .id("menu_album")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(ANCHO_MENU_ALBUM - 2.0))
            .px(px(PADDING_PANEL_H))
            .py(px(PADDING_PANEL_V))
            .gap(px(SEPARACION_PANEL))
            .child(columna)
            .child(crate::comps::scroll::bloqueo_rueda("rueda_menu_album"));
        let panel = div()
            .occlude()
            .absolute()
            .rounded(px(6.0))
            .border_1()
            .border_color(borde_c)
            .bg(fondo_panel)
            .shadow(sombra_menu())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(contenido);
        let generacion = self.generacion_menu_album;
        let desde_derecha = (izquierda + ANCHO_MENU_ALBUM - derecha).abs() < 0.5;
        let esquina = match (desde_derecha, direccion_arriba) {
            (false, false) => EsquinaDespliegue::ArribaIzquierda,
            (true, false) => EsquinaDespliegue::ArribaDerecha,
            (false, true) => EsquinaDespliegue::AbajoIzquierda,
            (true, true) => EsquinaDespliegue::AbajoDerecha,
        };
        let animado = panel_desplegable(
            panel,
            "menu_album_anim",
            "menu_album",
            generacion,
            menu.cerrando,
            CajaDespliegue {
                izquierda,
                arriba,
                ancho: ANCHO_MENU_ALBUM,
                alto_estimado: alto,
                borde: 1.0,
                esquina,
            },
            window,
            cx,
        );
        let mut raiz = div()
            .absolute()
            .inset_0()
            .child(fondo)
            .child(animado);

        // Bloqueo de rueda fuera de los paneles abiertos.
        let scroll_listas_rueda = self.scroll_submenu_listas.clone();
        let scroll_cola_rueda = self.scroll_submenu_cola.clone();
        let submenu_abierto = menu.submenu;
        raiz = raiz.child(
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let listas_handle = scroll_listas_rueda.clone();
                    let cola_handle = scroll_cola_rueda.clone();
                    window.on_mouse_event(move |evento: &ScrollEvent, fase, _window, cx| {
                        if fase != DispatchPhase::Capture {
                            return;
                        }
                        let pos = evento.position;
                        if submenu_abierto == Submenu::Listas
                            && listas_handle.bounds().contains(&pos)
                        {
                            return;
                        }
                        if matches!(
                            submenu_abierto,
                            Submenu::Cola | Submenu::Salida
                        ) && cola_handle.bounds().contains(&pos)
                        {
                            return;
                        }
                        crate::comps::foco::marcar_raton();
                        cx.stop_propagation();
                    });
                },
            )
            .absolute()
            .inset_0(),
        );

        if menu.submenu == Submenu::Listas {
            let items = self.items_submenu_listas_album(&menu);
            raiz = raiz.child(self.render_submenu_listas(
                items,
                menu.submenu_hover,
                menu.submenu_foco,
                self.generacion_submenu_menu,
                true,
                ANCHO_MENU_ALBUM,
                izquierda,
                arriba,
                ancho_px,
                alto_px,
                colores,
                window,
                cx,
            ));
        } else if menu.submenu == Submenu::Cola {
            let items = self.items_submenu_cola_album(&menu);
            raiz = raiz.child(self.render_submenu_items(
                "submenu_cola",
                cadena(Clave::MenuAnadirCola).into(),
                items,
                None,
                menu.submenu_hover,
                menu.submenu_foco,
                self.generacion_submenu_menu,
                true,
                ANCHO_MENU_ALBUM,
                izquierda,
                arriba,
                ancho_px,
                alto_px,
                colores,
                window,
                cx,
            ));
        }
        Some(raiz.into_any_element())
    }

    /// Paleta de la interfaz sin pedir un `Context` (para construir opciones).
    pub(super) fn alternar_menu_lista(&mut self, cx: &mut Context<Self>) {
        if self
            .menu_lista
            .as_ref()
            .is_some_and(|menu| !menu.cerrando)
        {
            self.cerrar_menu_lista(cx);
            return;
        }
        let crate::ui::raiz::Vista::Lista(id) = &self.vista else {
            return;
        };
        let lista = *id;
        self.generacion_menu_lista = self.generacion_menu_lista.wrapping_add(1);
        self.menu_lista = Some(MenuLista {
            lista,
            cerrando: false,
            hover: None,
            foco: if self.modo_teclado { Some(0) } else { None },
        });
        self.menu_cancion = None;
        self.menu_album = None;
        self.orden_abierto = false;
        cx.notify();
    }

    pub(super) fn cerrar_menu_lista(&mut self, cx: &mut Context<Self>) {
        if self
            .menu_lista
            .as_ref()
            .is_some_and(|menu| !menu.cerrando)
        {
            self.generacion_menu_lista = self.generacion_menu_lista.wrapping_add(1);
            let generacion = self.generacion_menu_lista;
            if let Some(menu) = self.menu_lista.as_mut() {
                menu.cerrando = true;
            }
            let espera = espera_cierre_menu(cx.reduce_motion());
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(espera).await;
                this.update(cx, |this, cx| {
                    if this.generacion_menu_lista == generacion
                        && this
                            .menu_lista
                            .as_ref()
                            .is_some_and(|menu| menu.cerrando)
                    {
                        this.menu_lista = None;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
            cx.notify();
        }
    }

    pub(super) fn cerrar_menu_lista_sin_animacion(&mut self, cx: &mut Context<Self>) {
        if self.menu_lista.take().is_some() {
            self.generacion_menu_lista = self.generacion_menu_lista.wrapping_add(1);
            cx.notify();
        }
    }

    pub(super) fn manejar_tecla_menu_lista(
        &mut self,
        clave: &str,
        mods: gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(menu) = self.menu_lista.clone() else {
            return false;
        };
        if menu.cerrando {
            return true;
        }
        if clave == "escape" {
            self.cerrar_menu_lista(cx);
            return true;
        }
        let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
        if clave == "tab" && !mods.control && !mods.alt && !mods.platform {
            self.activar_modo_teclado(cx);
            let delta = if mods.shift { -1 } else { 1 };
            if let Some(menu) = self.menu_lista.as_mut() {
                menu.foco = mover_indice(menu.foco, 4, delta);
                menu.hover = menu.foco;
            }
            cx.notify();
            return true;
        }
        if let Some(delta) = direccion_flecha_menu(clave) {
            if sin_mods && self.modo_teclado {
                if let Some(menu) = self.menu_lista.as_mut() {
                    menu.foco = mover_indice(menu.foco, 4, delta);
                    menu.hover = menu.foco;
                }
                cx.notify();
            }
            return true;
        }
        if (clave == "enter" || clave == "space") && sin_mods && self.modo_teclado {
            let indice = menu.foco.unwrap_or(0);
            self.activar_item_menu_lista(menu.lista, indice, window, cx);
        }
        true
    }

    fn activar_item_menu_lista(
        &mut self,
        lista: u64,
        indice: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu_lista.as_ref().is_none_or(|menu| menu.cerrando) {
            return;
        }
        self.cerrar_menu_lista(cx);
        match indice {
            0 => self.exportar_lista(lista, cx),
            1 => self.importar_a_lista(lista, cx),
            2 => self.abrir_formulario_lista(Some(lista), None, window, cx),
            3 => self.abrir_confirmacion_borrar_lista(lista, cx),
            _ => {}
        }
    }

    pub(super) fn render_menu_lista(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.menu_lista.clone()?;
        let colores = self.colores_menu_interfaz();
        let acento_c = colores.acento;
        let tenue = colores.tenue;
        let peligro_c = color(crate::tema::peligro());
        let borde_c = colores.borde;
        let fondo_c = colores.panel;
        let debil = cx.entity().downgrade();
        let viewport = window.viewport_size();
        let ancho_px = a_diseno(f32::from(viewport.width));
        let alto_px = a_diseno(f32::from(viewport.height));
        let bounds = self.bounds_opciones_lista.get();
        let ancho = 200.0;
        let opciones = 4.0;
        let alto = alto_menu_sin_cabecera(opciones as usize);
        let derecha = a_diseno(f32::from(bounds.origin.x + bounds.size.width));
        let izquierda = (derecha - ancho).max(8.0).min(ancho_px - ancho - 8.0);
        let debajo = a_diseno(f32::from(bounds.origin.y + bounds.size.height)) + 6.0;
        let direccion_arriba = debajo + alto + 8.0 > alto_px;
        let arriba = if direccion_arriba {
            (a_diseno(f32::from(bounds.origin.y)) - alto - 6.0).max(8.0)
        } else {
            debajo
        };
        let items: [(&'static str, &'static str, &'static str, Hsla, Hsla); 4] = [
            (
                "lista_exportar",
                RUTA_ICONO_EXPORTAR,
                cadena(Clave::ComunExportar),
                tenue,
                acento_c,
            ),
            (
                "lista_importar",
                RUTA_ICONO_IMPORTAR,
                cadena(Clave::ComunImportar),
                tenue,
                acento_c,
            ),
            (
                "lista_editar",
                RUTA_ICONO_EDITAR,
                cadena(Clave::MenuEditarLista),
                tenue,
                acento_c,
            ),
            (
                "lista_borrar",
                RUTA_ICONO_ELIMINAR,
                cadena(Clave::MenuBorrarLista),
                peligro_c,
                peligro_c,
            ),
        ];
        let mut columna = div().flex().flex_col().w_full();
        for (indice, (id, icono, etiqueta, color_base, color_hover)) in
            items.into_iter().enumerate()
        {
            let activo = menu.hover == Some(indice) || menu.foco == Some(indice);
            let enfocado = self.modo_teclado && menu.foco == Some(indice);
            columna = columna.child(item_menu_visual(
                SharedString::from(id),
                icono,
                etiqueta.into(),
                if activo { color_hover } else { color_base },
                activo,
                enfocado,
                false,
                ANCHO_ETIQUETA_MENU_LISTA,
                colores,
                if color_base == peligro_c {
                    peligro_hover()
                } else {
                    colores.hover
                },
                {
                    let debil = debil.clone();
                    move |_, window, cx| {
                        debil
                            .update(cx, |this, cx| {
                                this.activar_item_menu_lista(menu.lista, indice, window, cx)
                            })
                            .ok();
                    }
                },
                {
                    let debil = debil.clone();
                    move |hover, _window, cx| {
                        debil
                            .update(cx, |this, cx| {
                                if let Some(menu) = this.menu_lista.as_mut() {
                                    if hover {
                                        if menu.hover != Some(indice) {
                                            menu.hover = Some(indice);
                                            if this.modo_teclado {
                                                menu.foco = Some(indice);
                                            }
                                            cx.notify();
                                        }
                                    } else if menu.hover == Some(indice) {
                                        menu.hover = None;
                                        cx.notify();
                                    }
                                }
                            })
                            .ok();
                    }
                },
            ));
        }
        let contenido = div()
            .id("menu_lista")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(ancho - 2.0))
            .px(px(PADDING_PANEL_H))
            .py(px(PADDING_PANEL_V))
            .gap(px(SEPARACION_PANEL))
            .child(columna)
            .child(crate::comps::scroll::bloqueo_rueda("rueda_menu_lista"));
        let panel = div()
            .occlude()
            .absolute()
            .rounded(px(6.0))
            .bg(fondo_c)
            .border_1()
            .border_color(borde_c)
            .shadow(sombra_menu())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(contenido);
        let generacion = self.generacion_menu_lista;
        let desde_derecha = (izquierda + ancho - derecha).abs() < 0.5;
        let esquina = match (desde_derecha, direccion_arriba) {
            (false, false) => EsquinaDespliegue::ArribaIzquierda,
            (true, false) => EsquinaDespliegue::ArribaDerecha,
            (false, true) => EsquinaDespliegue::AbajoIzquierda,
            (true, true) => EsquinaDespliegue::AbajoDerecha,
        };
        let animado = panel_desplegable(
            panel,
            "menu_lista_anim",
            "menu_lista",
            generacion,
            menu.cerrando,
            CajaDespliegue {
                izquierda,
                arriba,
                ancho,
                alto_estimado: alto,
                borde: 1.0,
                esquina,
            },
            window,
            cx,
        );
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .id("menu_lista_fondo")
                        .occlude()
                        .absolute()
                        .inset_0()
                        .on_mouse_down(MouseButton::Left, {
                            let debil = debil.clone();
                            move |_, _, cx| {
                                debil
                                    .update(cx, |this, cx| this.cerrar_menu_lista(cx))
                                    .ok();
                                cx.stop_propagation();
                            }
                        })
                        .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                            debil
                                .update(cx, |this, cx| this.cerrar_menu_lista(cx))
                                .ok();
                            cx.stop_propagation();
                        }),
                )
                .child(animado)
                .into_any_element(),
        )
    }

    /// Paleta de los menús sin pedir un `Context` (para construir opciones).
    ///
    /// Fuera de una página adaptada usa la paleta completa de la pista en
    /// curso, no solo sus superficies: el texto tenue del menú se lee igual
    /// que en el detalle del álbum y en el reproductor.
    pub(super) fn paleta_interfaz_estatica(&self) -> crate::paleta_album::PaletaAlbum {
        use crate::paleta_album::PaletaAlbum;
        if self.pagina_con_paleta_adaptada() {
            let caratula = match &self.vista {
                crate::ui::raiz::Vista::Album(indice) => self
                    .coleccion
                    .albums
                    .get(*indice)
                    .and_then(|album| album.caratula.clone()),
                crate::ui::raiz::Vista::Lista(id) => self
                    .listas
                    .obtener(*id)
                    .and_then(|lista| lista.caratula_ruta()),
                _ => None,
            };
            if let Some(paleta) = caratula
                .as_ref()
                .and_then(|ruta| self.paletas_album.get(ruta).copied().flatten())
                .map(|paletas| paletas.segun_tema())
            {
                let mut paleta = paleta;
                if !self.ajustes.usa_fondos_color() {
                    paleta.fondo = crate::tema::fondo();
                }
                return paleta;
            }
            return PaletaAlbum::del_tema();
        }
        if self.ajustes.usa_colores_interfaz() {
            let ruta = self.cola.actual().and_then(|pista| pista.caratula.clone());
            if let Some(ruta) = ruta {
                if let Some(paletas) = self.paletas_album.get(&ruta).copied().flatten() {
                    return paletas.segun_tema();
                }
                if let Some(anterior) = self.ultima_paleta_interfaz {
                    return anterior;
                }
            }
        }
        PaletaAlbum::del_tema()
    }

    fn peligro_hex(&self) -> u32 {
        crate::tema::peligro()
    }
}

/// Color del texto de las opciones de menú: el tenue de la paleta de la portada
/// o, si la paleta es la del tema, el texto claro para no quedar apagado.
fn color_texto_menu(paleta: &PaletaAlbum) -> Hsla {
    let hex = if paleta.texto_tenue == crate::tema::texto_tenue() {
        crate::tema::texto()
    } else {
        paleta.texto_tenue
    };
    color(hex)
}

/// Fondo de hover de una opción de menú animado (`tema::MS_HOVER`,
/// 200 ms). En modo teclado el resalte del foco es directo.
pub(super) fn fondo_hover_menu(
    item: Stateful<Div>,
    id: SharedString,
    activo: bool,
    enfocado: bool,
    fondo: Hsla,
) -> AnyElement {
    if enfocado {
        return item.bg(fondo).into_any_element();
    }
    let animacion = SpringAnimation::new(SpringConfig::new(625.0, 50.0, 1.0))
        .to(if activo { 1.0f32 } else { 0.0 })
        .with_epsilon(0.01);
    item.with_spring(
        SharedString::from(format!("menu_hover_{id}")),
        animacion,
        move |el, valor| {
            let alfa = valor.clamp(0.0, 1.0);
            el.bg(Hsla {
                a: fondo.a * alfa,
                ..fondo
            })
        },
    )
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn item_menu_visual(
    id: SharedString,
    icono: &'static str,
    etiqueta: SharedString,
    color_texto: Hsla,
    activo: bool,
    enfocado: bool,
    con_submenu: bool,
    ancho_label: f32,
    colores: ColoresMenu,
    fondo_hover: Hsla,
    al_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    al_hover: impl Fn(bool, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let etiqueta_accesible = etiqueta.clone();
    let id_hover = id.clone();
    // 2 px de borde siempre reservados (8 = 6 de relleno + 2 de
    // borde): el anillo de foco y el marco de las opciones con submenú no
    // desplazan el icono ni la etiqueta.
    let color_borde_item = if enfocado {
        color(anillo_foco())
    } else if con_submenu {
        colores.borde
    } else {
        Hsla::transparent_black()
    };
    let mut item = div()
        .id(gpui::ElementId::Name(id))
        .aria_label(etiqueta_accesible)
        .relative()
        .flex()
        .items_center()
        .gap(px(SEPARACION_ICONO_TEXTO))
        .h(px(ALTO_ITEM_MENU))
        .w_full()
        .px(px(ESPACIO_S))
        .border_2()
        .border_color(color_borde_item)
        .rounded(px(4.0))
        .text_size(px(TEXTO_M))
        .font_family(familia_ui())
        .child(
            svg()
                .path(icono)
                .size(px(ICONO_M))
                .flex_shrink_0()
                .text_color(color_texto),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    Marquesina::nueva(etiqueta, color_texto)
                        .hasta(ancho_label)
                        .activar(activo),
                ),
        );
    if con_submenu {
        // El borde izquierdo opaco de 4 px marca la opción con submenú; se
        // compensa con 4 px de relleno para alinear el contenido con el resto
        // (4 de borde + 4 de relleno = 2 + 6 de las opciones normales).
        item = item.border_l_4().pl(px(ESPACIO_S));
    }
    item = item
        .on_hover(move |hovered, window, cx| al_hover(*hovered, window, cx))
        .on_click(move |evento, window, cx| al_click(evento, window, cx));
    fondo_hover_menu(item, id_hover, activo, enfocado, fondo_hover)
}
