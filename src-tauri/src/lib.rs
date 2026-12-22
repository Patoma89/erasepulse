mod inventory;
mod journal;
mod models;
mod orphans;
mod safety;
mod scanner;
mod settings;
mod uninstaller;
mod updater;
mod win32;

use chrono::Local;
use models::{
    AppInventoryResponse, AppSettings, AppSizeEntry, CleanupRequest, CleanupResult, InstalledApp,
    JournalSummary, OrphanScanResult, PreflightResult, ResidualScanResult, UninstallRunResult,
    UpdateInfo,
};
use std::sync::Mutex;
use tauri::State;

pub struct AppState {
    pub initial_target: Mutex<Option<String>>,
}

#[tauri::command]
async fn get_installed_apps(state: State<'_, AppState>) -> Result<AppInventoryResponse, String> {
    let initial_target_path = state.initial_target.lock().ok().and_then(|mut g| g.take());
    tauri::async_runtime::spawn_blocking(move || {
        let apps = inventory::collect_installed_apps();
        let total_count = apps.len();
        AppInventoryResponse {
            apps,
            is_admin: win32::is_elevated(),
            total_count,
            scanned_at: Local::now().format("%H:%M:%S").to_string(),
            initial_target_path,
        }
    })
    .await
    .map_err(|e| format!("Error interno escaneando apps: {e}"))
}

#[tauri::command]
async fn hydrate_app_details(apps: Vec<InstalledApp>) -> Result<Vec<AppSizeEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || inventory::hydrate_batch_details(apps))
        .await
        .map_err(|e| format!("Error hidratando tamaños e íconos: {e}"))
}

#[tauri::command]
async fn resolve_dropped_target(
    path: String,
    apps: Vec<InstalledApp>,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || inventory::resolve_dropped_target(&path, &apps))
        .await
        .map_err(|e| format!("Error resolviendo ruta arrastrada: {e}"))
}

#[tauri::command]
async fn preflight_app(app: InstalledApp) -> Result<PreflightResult, String> {
    tauri::async_runtime::spawn_blocking(move || uninstaller::preflight_app(&app))
        .await
        .map_err(|e| format!("Error en preflight: {e}"))
}

#[tauri::command]
async fn close_app_processes(pids: Vec<u32>) -> Result<Vec<u32>, String> {
    tauri::async_runtime::spawn_blocking(move || uninstaller::close_processes(pids))
        .await
        .map_err(|e| format!("Error cerrando procesos: {e}"))?
}

#[tauri::command]
async fn run_official_uninstaller(
    app: InstalledApp,
    silent: bool,
) -> Result<UninstallRunResult, String> {
    tauri::async_runtime::spawn_blocking(move || uninstaller::run_official_uninstaller(&app, silent))
        .await
        .map_err(|e| format!("Error ejecutando desinstalador: {e}"))?
}

#[tauri::command]
async fn scan_app_residuals(
    app: InstalledApp,
    remaining_apps: Vec<InstalledApp>,
) -> Result<ResidualScanResult, String> {
    tauri::async_runtime::spawn_blocking(move || scanner::scan_residuals(&app, &remaining_apps))
        .await
        .map_err(|e| format!("Error escaneando residuos: {e}"))
}

#[tauri::command]
async fn execute_cleanup(request: CleanupRequest) -> Result<CleanupResult, String> {
    tauri::async_runtime::spawn_blocking(move || scanner::execute_cleanup(request))
        .await
        .map_err(|e| format!("Error ejecutando limpieza: {e}"))?
}

#[tauri::command]
async fn scan_orphaned_leftovers(apps: Vec<InstalledApp>) -> Result<OrphanScanResult, String> {
    tauri::async_runtime::spawn_blocking(move || orphans::scan_orphans(&apps))
        .await
        .map_err(|e| format!("Error escaneando huérfanos: {e}"))
}

#[tauri::command]
async fn get_journal_summary() -> Result<JournalSummary, String> {
    tauri::async_runtime::spawn_blocking(journal::get_summary)
        .await
        .map_err(|e| format!("Error leyendo historial: {e}"))
}

#[tauri::command]
async fn restore_registry_backup(reg_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || safety::restore_reg_backup(&reg_path))
        .await
        .map_err(|e| format!("Error restaurando respaldo: {e}"))?
}

#[tauri::command]
async fn create_restore_point(description: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || win32::create_restore_point(&description))
        .await
        .map_err(|e| format!("Error creando punto de restauración: {e}"))?
}

#[tauri::command]
async fn get_settings() -> Result<AppSettings, String> {
    tauri::async_runtime::spawn_blocking(settings::load_settings)
        .await
        .map_err(|e| format!("Error cargando ajustes: {e}"))
}

#[tauri::command]
async fn save_settings(new_settings: AppSettings) -> Result<AppSettings, String> {
    tauri::async_runtime::spawn_blocking(move || settings::save_settings(new_settings))
        .await
        .map_err(|e| format!("Error guardando ajustes: {e}"))?
}

#[tauri::command]
async fn open_in_explorer(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || win32::open_path_in_explorer(&path))
        .await
        .map_err(|e| format!("Error abriendo explorador: {e}"))?
}

#[tauri::command]
async fn open_in_regedit(key_path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || win32::open_regedit_at(&key_path))
        .await
        .map_err(|e| format!("Error abriendo regedit: {e}"))?
}

#[tauri::command]
async fn open_external_url(url: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || win32::open_url_safe(&url))
        .await
        .map_err(|e| format!("Error abriendo enlace: {e}"))?
}

#[tauri::command]
async fn relaunch_as_admin(app_handle: tauri::AppHandle) -> Result<(), String> {
    win32::relaunch_as_admin()?;
    app_handle.exit(0);
    Ok(())
}

#[tauri::command]
async fn check_app_update() -> UpdateInfo {
    updater::check_github_update().await
}

fn parse_cli_target() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--target" {
            return args.next();
        }
        if let Some(val) = arg.strip_prefix("--target=") {
            return Some(val.to_string());
        }
    }
    None
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_target = parse_cli_target();
    tauri::Builder::default()
        .manage(AppState {
            initial_target: Mutex::new(initial_target),
        })
        .invoke_handler(tauri::generate_handler![
            get_installed_apps,
            hydrate_app_details,
            resolve_dropped_target,
            preflight_app,
            close_app_processes,
            run_official_uninstaller,
            scan_app_residuals,
            execute_cleanup,
            scan_orphaned_leftovers,
            get_journal_summary,
            restore_registry_backup,
            create_restore_point,
            get_settings,
            save_settings,
            open_in_explorer,
            open_in_regedit,
            open_external_url,
            relaunch_as_admin,
            check_app_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ErasePulse");
}
