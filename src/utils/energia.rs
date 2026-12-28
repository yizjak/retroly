//! Vigilancia del modo de ahorro de batería / bajo consumo del sistema.
//!
//! Windows: evento WinRT `PowerManager::EnergySaverStatusChanged`.
//! Linux: señal `PropertiesChanged` de power-profiles-daemon (hilo dedicado).

use std::sync::mpsc::Sender;

/// Suscripción viva a los cambios de ahorro de batería. Envía el estado
/// inicial y cada cambio por el canal.
pub struct VigilanciaEnergia {
    #[cfg(windows)]
    token: Option<i64>,
}

#[cfg(windows)]
impl VigilanciaEnergia {
    pub fn nueva(emisor: Sender<bool>) -> Self {
        use windows::Foundation::EventHandler;
        use windows::System::Power::{EnergySaverStatus, PowerManager};

        let activo = PowerManager::EnergySaverStatus()
            .map(|estado| estado == EnergySaverStatus::On)
            .unwrap_or_else(|_| ahorro_sistema());
        let _ = emisor.send(activo);

        let manejador = EventHandler::<windows::core::IInspectable>::new(move |_, _| {
            let activo = PowerManager::EnergySaverStatus()
                .map(|estado| estado == EnergySaverStatus::On)
                .unwrap_or(false);
            let _ = emisor.send(activo);
            Ok(())
        });
        let token = PowerManager::EnergySaverStatusChanged(&manejador).ok();
        if token.is_none() {
            crate::utils::diagnostico::anotar("energia: sin suscripcion al ahorro de bateria");
        }
        Self { token }
    }
}

#[cfg(windows)]
impl Drop for VigilanciaEnergia {
    fn drop(&mut self) {
        if let Some(token) = self.token.take() {
            let _ = windows::System::Power::PowerManager::RemoveEnergySaverStatusChanged(token);
        }
    }
}

/// Respaldo directo si WinRT no está disponible.
#[cfg(windows)]
fn ahorro_sistema() -> bool {
    let mut estado = EstadoEnergia::default();
    // SAFETY: `GetSystemPowerStatus` escribe la estructura completa y solo
    // toca el puntero recibido.
    let ok = unsafe { GetSystemPowerStatus(&mut estado) };
    ok != 0 && estado.system_status_flag & 1 != 0
}

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct EstadoEnergia {
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
    system_status_flag: u8,
    battery_life_time: u32,
    battery_full_life_time: u32,
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemPowerStatus(estado: *mut EstadoEnergia) -> i32;
}

//NoRevisadoLinux
#[cfg(target_os = "linux")]
impl VigilanciaEnergia {
    pub fn nueva(emisor: Sender<bool>) -> Self {
        std::thread::spawn(move || vigilar_linux(emisor));
        Self {}
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
impl VigilanciaEnergia {
    pub fn nueva(_emisor: Sender<bool>) -> Self {
        Self {}
    }
}

#[cfg(target_os = "linux")]
fn vigilar_linux(emisor: Sender<bool>) {
    use zbus::blocking::{Connection, Proxy};

    let Ok(conexion) = Connection::system() else {
        return;
    };
    let Ok(proxy) = Proxy::new(
        &conexion,
        "net.hadess.PowerProfiles",
        "/net/hadess/PowerProfiles",
        "net.hadess.PowerProfiles",
    ) else {
        return;
    };
    let Ok(perfil) = proxy.get_property::<String>("ActiveProfile") else {
        return;
    };
    if emisor.send(perfil_es_ahorro(&perfil)).is_err() {
        return;
    }
    for cambio in proxy.receive_property_changed::<String>("ActiveProfile") {
        let Ok(perfil) = cambio.get() else {
            continue;
        };
        if emisor.send(perfil_es_ahorro(&perfil)).is_err() {
            return;
        }
    }
}

#[cfg(target_os = "linux")]
fn perfil_es_ahorro(perfil: &str) -> bool {
    matches!(perfil.trim(), "power-saver" | "low-power")
}

#[cfg(all(test, target_os = "linux"))]
mod pruebas {
    use super::perfil_es_ahorro;

    #[test]
    fn reconoce_los_perfiles_de_ahorro() {
        assert!(perfil_es_ahorro("power-saver"));
        assert!(perfil_es_ahorro("low-power\n"));
        assert!(!perfil_es_ahorro("balanced"));
        assert!(!perfil_es_ahorro("performance"));
    }
}
