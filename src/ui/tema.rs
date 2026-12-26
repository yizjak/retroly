//! Traducción del tema Retroly a los tokens de `gpui-base`.

use gpui::{Hsla, rgb, rgba};
use crate::comps::tokens::px;
use gpui_base::{
    ScrollbarMode, ScrollbarStyles, ScrollbarTheme, Theme, ThemeAppearance,
};

use crate::tema::{
    FAMILIA_FUENTE, FAMILIA_UI, ICONO_CERRAR_HOVER, ROJO_CERRAR_VENTANA, acento, borde, fondo,
    oscuro_activo, panel, panel_alt, sobre_acento, texto, texto_tenue,
};

pub fn color(valor: u32) -> Hsla {
    rgb(valor).into()
}

pub fn instalar_tema_base(cx: &mut gpui::App) {
    let oscuro = oscuro_activo();
    let tema = Theme::global_mut(cx);
    tema.appearance = if oscuro {
        ThemeAppearance::Dark
    } else {
        ThemeAppearance::Light
    };

    let colores = &mut tema.tokens.colors;
    colores.background = color(fondo());
    colores.foreground = color(texto());
    colores.surface = color(panel());
    colores.surface_foreground = color(texto());
    colores.primary = color(acento());
    colores.primary_foreground = color(sobre_acento());
    colores.secondary = color(panel_alt());
    colores.secondary_foreground = color(texto());
    colores.muted = color(panel_alt());
    colores.muted_foreground = color(texto_tenue());
    colores.accent = color(panel_alt());
    colores.accent_foreground = color(acento());
    colores.destructive = color(ROJO_CERRAR_VENTANA);
    colores.destructive_foreground = color(ICONO_CERRAR_HOVER);
    colores.border = color(borde());
    colores.input = color(panel_alt());
    colores.ring = color(acento());
    colores.selection = Hsla::from(rgba((acento() << 8) | 0x40));

    let radio = &mut tema.tokens.radius;
    radio.sm = px(4.0);
    radio.md = px(6.0);
    radio.lg = px(8.0);
    radio.xl = px(12.0);

    let tipografia = &mut tema.tokens.typography;
    tipografia.sans = FAMILIA_UI.into();
    tipografia.mono = FAMILIA_FUENTE.into();

    tema.scrollbar = ScrollbarTheme::new()
        .with_mode(ScrollbarMode::Hover)
        .with_styles(
            ScrollbarStyles::default()
                .thumb(|s| s.bg(color(acento())).width(px(6.0)).radius(px(3.0)))
                .thumb_hover(|s| s.bg(color(acento())).width(px(6.0)).radius(px(3.0)))
                .thumb_active(|s| s.bg(color(acento())).width(px(6.0)).radius(px(3.0))),
        );
}
