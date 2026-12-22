use crate::models::AppSettings;
use crate::safety;
use std::path::PathBuf;
use std::sync::Mutex;
use winreg::enums::*;
use winreg::RegKey;

static SETTINGS_LOCK: Mutex<()> = Mutex::new(());

fn settings_file_path() -> PathBuf {
    safety::app_data_dir().join("settings.json")
}

pub fn load_settings() -> AppSettings {
    let path = settings_file_path();
    let mut cfg: AppSettings = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    cfg.context_menu_enabled = is_context_menu_registered();
    cfg
}

pub fn save_settings(mut settings: AppSettings) -> Result<AppSettings, String> {
    let _guard = SETTINGS_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    toggle_context_menu(settings.context_menu_enabled)?;
    settings.context_menu_enabled = is_context_menu_registered();

    let path = settings_file_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear carpeta de configuración: {e}"))?;
    }
    let json = serde_json::to_string_pretty(&settings)
        .map_err(|e| format!("Error serializando ajustes: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json.as_bytes())
        .map_err(|e| format!("Error escribiendo ajustes temporales: {e}"))?;
    std::fs::rename(&tmp, &path)
        .map_err(|e| format!("Error guardando ajustes: {e}"))?;
    Ok(settings)
}

fn is_context_menu_registered() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    hkcu.open_subkey_with_flags("Software\\Classes\\exefile\\shell\\ErasePulse", KEY_READ)
        .is_ok()
}

pub fn toggle_context_menu(enabled: bool) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let subpaths = [
        "Software\\Classes\\exefile\\shell\\ErasePulse",
        "Software\\Classes\\lnkfile\\shell\\ErasePulse",
    ];

    if !enabled {
        for sp in subpaths {
            let _ = hkcu.delete_subkey_all(sp);
        }
        return Ok(());
    }

    let exe = std::env::current_exe()
        .map_err(|e| format!("No se pudo obtener la ruta de ErasePulse: {e}"))?;
    let exe_str = exe.to_string_lossy().to_string();
    let cmd_val = format!("\"{exe_str}\" --target \"%1\"");

    for sp in subpaths {
        let (key, _) = hkcu
            .create_subkey(sp)
            .map_err(|e| format!("No se pudo registrar menú contextual: {e}"))?;
        let _ = key.set_value("", &"Desinstalar con ErasePulse");
        let _ = key.set_value("Icon", &format!("\"{exe_str}\",0"));
        let (cmd_key, _) = key
            .create_subkey("command")
            .map_err(|e| format!("No se pudo registrar comando contextual: {e}"))?;
        cmd_key
            .set_value("", &cmd_val)
            .map_err(|e| format!("No se pudo guardar comando contextual: {e}"))?;
    }
    Ok(())
}
