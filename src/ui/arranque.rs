//! Inicio del shell GPUI y apertura de su ventana principal.

use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gpui::{
    AnimationExt as _, App, AppContext as _, IntoElement, ParentElement, QuitMode, Styled,
    TaskExt as _, TitlebarOptions, Window, WindowAppearance, WindowBackgroundAppearance,
    WindowBounds, WindowOptions, div, ease_out_quint, size,
};
use crate::comps::tokens::px;

use crate::ajustes::TemaAplicacion;
use crate::arranque::{self, Proceso};
use crate::ui::raiz::Raiz;
use crate::utils::ventana;

/// Estado vigente de Mica Alt para reaplicarlo si cambia la apariencia del SO.
static MICA_ACTIVA: AtomicBool = AtomicBool::new(false);

/// Aplica Mica Alt (o su ausencia) en caliente y recuerda el estado para los
/// cambios de apariencia del sistema.
pub(crate) fn fijar_mica_ventana(window: &Window, activo: bool) {
    MICA_ACTIVA.store(activo, Ordering::Relaxed);
    ventana::aplicar_fondo_ventana(window, activo);
}



pub fn iniciar(cx: &mut App, proceso: Proceso) {
    arranque::preparar_almacenamiento();

    gpui_base::init(cx);
    // Espera antes de mostrar cada tooltip y ocultación
    // inmediata al salir del elemento, de modo que al saltar de un control a
    // otro el anterior desaparece y el siguiente vuelve a esperar su turno.
    // Retardo de 500 ms.
    gpui_base::TooltipDefaults::new()
        .with_show_delay(Duration::from_millis(500))
        .with_grace_period(Duration::ZERO)
        .install(cx);
    // Rebinda `Tab`/`Shift+Tab` por encima de `Root`: la app decide entre
    // secciones (y los modales atrapan el foco en su propio ámbito).
    cx.bind_keys([
        gpui::KeyBinding::new(
            "tab",
            crate::comps::foco::AreaSiguiente,
            Some("Root"),
        ),
        gpui::KeyBinding::new(
            "shift-tab",
            crate::comps::foco::AreaAnterior,
            Some("Root"),
        ),
    ]);
    gpui_base::Root::register_plugin::<crate::comps::controles::TooltipsRoot>(
        cx,
        |window, cx| {
            let overlay = cx.new(|_| {
                gpui_base::TooltipOverlay::new().render_with(|vista, transicion, _window, _cx| {
                    let epoch = match transicion {
                        gpui_base::TooltipTransition::Enter { epoch }
                        | gpui_base::TooltipTransition::Switch { epoch, .. } => epoch,
                    };
                    div()
                        .with_animation(
                            gpui::SharedString::from(format!("tooltip-{epoch}")),
                            gpui::Animation::new(Duration::from_millis(160))
                                .with_easing(ease_out_quint()),
                            |el, progreso| el.opacity(progreso),
                        )
                        .child(vista)
                        .into_any_element()
                })
            });
            crate::comps::controles::registrar_tooltips_ventana(
                window.window_handle(),
                overlay.clone(),
            );
            crate::comps::controles::TooltipsRoot { overlay }
        },
    );

    let _ = cx.text_system().add_fonts(vec![
        Cow::Borrowed(crate::recursos::FUENTE_UI),
        Cow::Borrowed(crate::recursos::FUENTE_TITULOS),
    ]);

    let ajustes = arranque::cargar_ajustes();
    let aparece_oscuro = matches!(
        cx.window_appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    );
    crate::tema::aplicar_tema(ajustes.tema, aparece_oscuro);
    crate::tema::aplicar_escala(ajustes.escala_ui);
    crate::ui::tema::instalar_tema_base(cx);
    arranque::registrar_integracion(&ajustes);

    let (bounds, display_id) = ventana::bounds_iniciales(
        cx,
        ajustes.tamano_ventana,
        ajustes.ventana_posicion,
        ajustes.ventana_pantalla.as_deref(),
    );
    let ventana_bounds = if ajustes.ventana_maximizada {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    };

    let window_decorations =
        cfg!(target_os = "linux").then(|| ventana::decoraciones_linux());

    let Proceso {
        rutas,
        receptor_archivos,
    } = proceso;
    let hay_archivos = !rutas.is_empty();
    let fondo = if cfg!(windows) && ajustes.efecto_mica {
        WindowBackgroundAppearance::MicaAltBackdrop
    } else {
        WindowBackgroundAppearance::Opaque
    };
    MICA_ACTIVA.store(ajustes.efecto_mica, Ordering::Relaxed);
    let tema_elegido = ajustes.tema;
    let ajustes_raiz = ajustes;

    cx.set_quit_mode(QuitMode::LastWindowClosed);

    cx.open_window(
        WindowOptions {
            window_bounds: Some(ventana_bounds),
            display_id,
            window_min_size: Some(size(
                px(ventana::ANCHO_MINIMO_VENTANA),
                px(ventana::ALTO_MINIMO_VENTANA),
            )),
            show: !hay_archivos,
            titlebar: Some(TitlebarOptions {
                title: Some("Retroly".into()),
                appears_transparent: cfg!(not(target_os = "linux")),
                ..Default::default()
            }),
            window_background: fondo,
            window_decorations,
            app_id: Some("Retroly".into()),
            icon: ventana::icono_ventana(),
            ..Default::default()
        },
        move |window, cx| {
            // Aplica también el marco extendido de Mica Alt sobre la ventana
            // recién creada (GPUI solo fija el atributo de backdrop).
            ventana::aplicar_fondo_ventana(window, MICA_ACTIVA.load(Ordering::Relaxed));
            window
                .observe_window_appearance(move |window, cx| {
                    if tema_elegido == TemaAplicacion::Sistema {
                        let oscura = matches!(
                            window.appearance(),
                            WindowAppearance::Dark | WindowAppearance::VibrantDark
                        );
                        crate::tema::aplicar_tema(TemaAplicacion::Sistema, oscura);
                        crate::ui::tema::instalar_tema_base(cx);
                        let mica = MICA_ACTIVA.load(Ordering::Relaxed);
                        ventana::aplicar_fondo_ventana(window, mica);
                        cx.refresh_windows();
                    }
                })
                .detach();

            crate::utils::diagnostico::anotar(&format!(
                "ventana: escala {:.2}",
                ventana::escala_ventana(window)
            ));

            let raiz = cx.new(|cx| {
                Raiz::nueva(ajustes_raiz, receptor_archivos, rutas, window, cx)
            });
            let raiz_cierre = raiz.clone();
            let raiz_mini = raiz.clone();
            window.on_window_should_close(cx, move |_window, cx| {
                raiz_cierre.update(cx, |raiz, _cx| raiz.volcar_ajustes_ahora());
                true
            });
            let root = cx.new(|cx| gpui_base::Root::new(raiz, window, cx));
            // Con archivos por línea de comandos, la principal nace oculta y
            // se abre la mini encima, como en `main`.
            if hay_archivos {
                // GPUI 0.3 solo respeta `show: false` en Windows/macOS; en X11
                // la ventana se mapea igualmente y se oculta aquí.
                #[cfg(target_os = "linux")]
                ventana::ocultar_ventana(window);
                window.defer(cx, move |window, cx| {
                    raiz_mini.update(cx, |raiz, cx| raiz.abrir_mini(window, cx));
                });
            }
            root
        },
    )
    .detach_and_log_err(cx);

    cx.activate(true);
}
