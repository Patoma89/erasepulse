use crate::inventory::compute_dir_size_fast;
use crate::models::{ConfidenceLevel, InstalledApp, OrphanScanResult, ResidualItem, ResidualKind};
use crate::safety;
use crate::scanner::{collect_all_shortcuts, normalize_token};
use crate::win32;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use winreg::enums::*;
use winreg::RegKey;

const ORPHAN_FOLDER_WHITELIST: &[&str] = &[
    "microsoft",
    "windows",
    "packages",
    "temp",
    "programs",
    "assembly",
    "google",
    "mozilla",
    "brave",
    "edge",
    "opera",
    "vivaldi",
    "nvidia",
    "nvidia corporation",
    "amd",
    "ati",
    "intel",
    "realtek",
    "vulkan",
    "directx",
    "dotnet",
    "pip",
    "python",
    "npm",
    "npm-cache",
    "node-gyp",
    "cargo",
    "rustup",
    "uv",
    "tauri",
    "ebwebview",
    "crashdumps",
    "d3dscache",
    "elevateddiagnostics",
    "history",
    "iconcache",
    "squirreltemp",
    "package cache",
    "usoprivate",
    "usoshared",
    "ssh",
    "gnupg",
    "git",
    "github",
    "vscode",
    "antigravity",
    "gemini",
    "erasepulse",
    "tunigpulse",
    "mediapulse",
    "netpulse",
    "steam",
    "valve",
    "epic",
    "discord",
    "spotify",
    "obs-studio",
    "obs-studio-portable",
    "squirrel",
];

pub fn scan_orphans(installed_apps: &[InstalledApp]) -> OrphanScanResult {
    let start = Instant::now();

    // 1. Ghost entries (broken uninstall keys)
    let mut ghost_entries = Vec::new();
    for app in installed_apps {
        if app.is_broken && !app.is_system_component {
            if let Some(ref rk) = app.registry_key {
                if safety::is_registry_key_forbidden(rk).is_none() {
                    ghost_entries.push(ResidualItem {
                        id: format!("ghost_{}", ghost_entries.len() + 1),
                        kind: ResidualKind::RegistryKey,
                        path: rk.clone(),
                        display_name: format!("{} ({})", app.name, app.version),
                        size_bytes: 0,
                        confidence: ConfidenceLevel::Safe,
                        confidence_score: 95,
                        reason: "Entrada fantasma: ni su desinstalador ni su carpeta existen ya en el disco.".to_string(),
                        locked_by: Vec::new(),
                        selected_by_default: true,
                    });
                }
            }
        }
    }

    // Run the 4 independent heavy orphan scans concurrently
    let (broken_shortcuts, orphaned_folders, orphaned_services, orphaned_tasks) =
        std::thread::scope(|s| {
            let h_lnk = s.spawn(scan_broken_shortcuts);
            let h_folders = s.spawn(|| scan_orphaned_folders(installed_apps));
            let h_svcs = s.spawn(scan_orphaned_services);
            let h_tasks = s.spawn(scan_orphaned_tasks);
            (
                h_lnk.join().unwrap_or_default(),
                h_folders.join().unwrap_or_default(),
                h_svcs.join().unwrap_or_default(),
                h_tasks.join().unwrap_or_default(),
            )
        });

    let total_safe_bytes = broken_shortcuts
        .iter()
        .chain(orphaned_folders.iter())
        .filter(|i| i.confidence == ConfidenceLevel::Safe)
        .map(|i| i.size_bytes)
        .sum();

    OrphanScanResult {
        ghost_entries,
        broken_shortcuts,
        orphaned_folders,
        orphaned_services,
        orphaned_tasks,
        total_safe_bytes,
        elapsed_ms: start.elapsed().as_millis() as u64,
    }
}

fn scan_broken_shortcuts() -> Vec<ResidualItem> {
    let mut broken_shortcuts = Vec::new();
    for (lnk, target) in collect_all_shortcuts() {
        if target.starts_with("\\\\") || target.trim().is_empty() {
            continue;
        }
        // Only check fixed local drives (C:..Z:) when drive root actually exists (avoid removable drives unplugged)
        let bytes = target.as_bytes();
        if bytes.len() >= 3 && bytes[1] == b':' {
            let drive_root = format!("{}\\", target.chars().next().unwrap_or('C'));
            if !Path::new(&drive_root).exists() {
                continue;
            }
            if !Path::new(&target).exists() && safety::is_path_forbidden(&lnk).is_none() {
                let sz = std::fs::metadata(&lnk).map(|m| m.len()).unwrap_or(0);
                broken_shortcuts.push(ResidualItem {
                    id: format!("lnk_{}", broken_shortcuts.len() + 1),
                    kind: ResidualKind::Shortcut,
                    path: lnk.clone(),
                    display_name: Path::new(&lnk)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&lnk)
                        .to_string(),
                    size_bytes: sz,
                    confidence: ConfidenceLevel::Safe,
                    confidence_score: 95,
                    reason: format!("Acceso directo muerto: apunta a '{target}', que ya no existe."),
                    locked_by: Vec::new(),
                    selected_by_default: true,
                });
            }
        }
    }
    broken_shortcuts
}

fn scan_orphaned_folders(installed_apps: &[InstalledApp]) -> Vec<ResidualItem> {
    let known_tokens = build_known_app_tokens(installed_apps);
    let mut orphaned_folders = Vec::new();
    let mut folder_roots = Vec::new();
    if let Ok(v) = std::env::var("APPDATA") {
        folder_roots.push((PathBuf::from(v), "AppData\\Roaming"));
    }
    if let Ok(v) = std::env::var("LOCALAPPDATA") {
        folder_roots.push((PathBuf::from(v), "AppData\\Local"));
    }
    if let Ok(v) = std::env::var("ProgramData") {
        folder_roots.push((PathBuf::from(v), "ProgramData"));
    }

    let thirty_days = Duration::from_secs(30 * 24 * 3600);
    let now = SystemTime::now();

    for (root, label) in folder_roots {
        if !root.is_dir() {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let full = p.to_string_lossy().to_string();
            if safety::is_path_forbidden(&full).is_some() {
                continue;
            }
            let name_lower = name.to_ascii_lowercase();
            let name_norm = normalize_token(name);
            if ORPHAN_FOLDER_WHITELIST.contains(&name_lower.as_str())
                || name_norm.len() < 4
                || known_tokens.iter().any(|kt| kt == &name_norm || (name_norm.len() >= 5 && kt.contains(&name_norm)))
            {
                continue;
            }

            let size = compute_dir_size_fast(&full).unwrap_or(0);
            if size == 0 {
                orphaned_folders.push(ResidualItem {
                    id: format!("ofolder_{}", orphaned_folders.len() + 1),
                    kind: ResidualKind::Folder,
                    path: full,
                    display_name: format!("{label}\\{name}"),
                    size_bytes: 0,
                    confidence: ConfidenceLevel::Safe,
                    confidence_score: 90,
                    reason: "Carpeta vacía huérfana que no corresponde a ninguna app instalada.".to_string(),
                    locked_by: Vec::new(),
                    selected_by_default: true,
                });
            } else {
                // Only propose non-empty folders if unmodified for >30 days (safe conservative heuristic)
                let old_enough = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .map(|mtime| now.duration_since(mtime).unwrap_or_default() >= thirty_days)
                    .unwrap_or(false);
                if old_enough {
                    orphaned_folders.push(ResidualItem {
                        id: format!("ofolder_{}", orphaned_folders.len() + 1),
                        kind: ResidualKind::Folder,
                        path: full,
                        display_name: format!("{label}\\{name}"),
                        size_bytes: size,
                        confidence: ConfidenceLevel::Review,
                        confidence_score: 68,
                        reason: "Sin coincidencias en tus apps instaladas y sin actividad en +30 días. Revisá antes de borrar.".to_string(),
                        locked_by: Vec::new(),
                        selected_by_default: false,
                    });
                }
            }
        }
    }
    orphaned_folders
}

fn scan_orphaned_services() -> Vec<ResidualItem> {
    let mut orphaned_services = Vec::new();
    let root_hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(svcs) = root_hklm.open_subkey_with_flags("SYSTEM\\CurrentControlSet\\Services", KEY_READ) {
        for svc_name in svcs.enum_keys().flatten() {
            if safety::is_service_forbidden(&svc_name).is_some() {
                continue;
            }
            let Ok(sk) = svcs.open_subkey_with_flags(&svc_name, KEY_READ) else {
                continue;
            };
            let svc_type: u32 = sk.get_value("Type").unwrap_or(0);
            // Skip kernel/filesystem drivers (Type 1, 2, 4, 8) - only inspect Win32 services (16, 32)
            if svc_type != 16 && svc_type != 32 {
                continue;
            }
            let img: String = sk.get_value("ImagePath").unwrap_or_default();
            if img.is_empty() {
                continue;
            }
            let img_l = img.to_ascii_lowercase();
            if img_l.contains("\\windows\\") || img_l.contains("svchost.exe") || img_l.contains("system32") {
                continue;
            }
            if let Some(exe) = win32::clean_exe_path_from_spec(&img) {
                let bytes = exe.as_bytes();
                if bytes.len() >= 3 && bytes[1] == b':' && exe.to_ascii_lowercase().ends_with(".exe") && !Path::new(&exe).exists() {
                    orphaned_services.push(ResidualItem {
                        id: format!("osvc_{}", orphaned_services.len() + 1),
                        kind: ResidualKind::Service,
                        path: svc_name.clone(),
                        display_name: svc_name,
                        size_bytes: 0,
                        confidence: ConfidenceLevel::Review,
                        confidence_score: 75,
                        reason: format!("Servicio cuyo binario '{exe}' ya no existe en disco."),
                        locked_by: Vec::new(),
                        selected_by_default: false,
                    });
                }
            }
        }
    }
    orphaned_services
}

fn scan_orphaned_tasks() -> Vec<ResidualItem> {
    let mut orphaned_tasks = Vec::new();
    let ps_tasks = r#"
$ErrorActionPreference='SilentlyContinue'
$out = Get-ScheduledTask | Where-Object { $_.TaskPath -notlike '\Microsoft\*' } | ForEach-Object {
  $exe = ($_.Actions | Select-Object -First 1).Execute
  if ($exe) {
    [PSCustomObject]@{ TaskName = $_.TaskName; TaskPath = $_.TaskPath; Execute = $exe }
  }
}
@($out) | ConvertTo-Json -Compress
"#;
    if let Ok(out) = win32::run_powershell_with_timeout(ps_tasks, 15) {
        let text = out.stdout.trim();
        if !text.is_empty() && text != "null" {
            #[derive(Deserialize)]
            struct Row {
                #[serde(rename = "TaskName")]
                task_name: String,
                #[serde(rename = "TaskPath")]
                task_path: String,
                #[serde(rename = "Execute")]
                execute: String,
            }
            let rows: Vec<Row> = if text.starts_with('[') {
                serde_json::from_str(text).unwrap_or_default()
            } else if text.starts_with('{') {
                serde_json::from_str::<Row>(text).map(|x| vec![x]).unwrap_or_default()
            } else {
                Vec::new()
            };
            for r in rows {
                let expanded = expand_env_vars(&r.execute);
                if let Some(exe) = win32::clean_exe_path_from_spec(&expanded) {
                    let exe_l = exe.to_ascii_lowercase();
                    let bytes = exe.as_bytes();
                    if bytes.len() >= 3
                        && bytes[1] == b':'
                        && !exe_l.contains("\\windows\\")
                        && exe_l.ends_with(".exe")
                        && !Path::new(&exe).exists()
                    {
                        let full_task = format!("{}{}", r.task_path, r.task_name);
                        if safety::is_scheduled_task_forbidden(&full_task).is_none() {
                            orphaned_tasks.push(ResidualItem {
                                id: format!("otask_{}", orphaned_tasks.len() + 1),
                                kind: ResidualKind::ScheduledTask,
                                path: full_task,
                                display_name: r.task_name,
                                size_bytes: 0,
                                confidence: ConfidenceLevel::Review,
                                confidence_score: 76,
                                reason: format!("Tarea programada que apunta a '{exe}', inexistente en disco."),
                                locked_by: Vec::new(),
                                selected_by_default: false,
                            });
                        }
                    }
                }
            }
        }
    }
    orphaned_tasks
}

fn expand_env_vars(s: &str) -> String {
    let mut out = s.trim().trim_matches('"').to_string();
    for var in [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "APPDATA",
        "LOCALAPPDATA",
        "USERPROFILE",
        "SystemRoot",
        "WINDIR",
    ] {
        let pattern = format!("%{var}%");
        if out.to_ascii_lowercase().contains(&pattern.to_ascii_lowercase()) {
            if let Ok(val) = std::env::var(var) {
                // Case-insensitive replace
                let lower = out.to_ascii_lowercase();
                let pat_l = pattern.to_ascii_lowercase();
                if let Some(idx) = lower.find(&pat_l) {
                    out = format!("{}{val}{}", &out[..idx], &out[idx + pat_l.len()..]);
                }
            }
        }
    }
    out
}

fn build_known_app_tokens(apps: &[InstalledApp]) -> HashSet<String> {
    let mut set = HashSet::new();
    for app in apps {
        if app.is_broken {
            continue;
        }
        let n = normalize_token(&app.name);
        if n.len() >= 4 {
            set.insert(n);
        }
        let p = normalize_token(&safety::normalize_publisher(&app.publisher));
        if p.len() >= 4 {
            set.insert(p);
        }
        let p_raw = normalize_token(&app.publisher);
        if p_raw.len() >= 4 {
            set.insert(p_raw);
        }
        if let Some(ref loc) = app.install_location {
            if let Some(leaf) = Path::new(loc).file_name().and_then(|s| s.to_str()) {
                let ln = normalize_token(leaf);
                if ln.len() >= 4 {
                    set.insert(ln);
                }
            }
        }
        if let Some(ref pkg) = app.package_full_name {
            if let Some(prefix) = pkg.split('_').next() {
                let pn = normalize_token(prefix);
                if pn.len() >= 4 {
                    set.insert(pn);
                }
            }
        }
    }
    set
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_env_vars_handles_case_insensitive_vars() {
        let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
        assert_eq!(
            expand_env_vars("%windir%\\System32\\notepad.exe"),
            format!("{win}\\System32\\notepad.exe")
        );
        assert_eq!(
            expand_env_vars("\"%WINDIR%\\explorer.exe\""),
            format!("{win}\\explorer.exe")
        );
        assert_eq!(
            expand_env_vars("C:\\Static\\app.exe"),
            "C:\\Static\\app.exe"
        );
    }
}
