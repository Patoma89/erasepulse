use crate::inventory::compute_dir_size_fast;
use crate::journal;
use crate::models::{
    CleanupItemOutcome, CleanupRequest, CleanupResult, ConfidenceLevel, InstalledApp,
    JournalEntry, ResidualItem, ResidualKind, ResidualScanResult,
};
use crate::safety;
use crate::win32;
use chrono::Local;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;
use winreg::enums::*;
use winreg::RegKey;

pub fn scan_residuals(
    app: &InstalledApp,
    remaining_apps: &[InstalledApp],
) -> ResidualScanResult {
    let start = Instant::now();
    let sibling_apps = safety::find_sibling_apps(&app.id, &app.publisher, remaining_apps);

    let product_tokens = build_product_tokens(app);
    let pub_norm = safety::normalize_publisher(&app.publisher);
    let pub_raw = app.publisher.trim().to_string();

    let mut items: Vec<ResidualItem> = Vec::new();
    let mut seen_paths: HashSet<String> = HashSet::new();

    // 1. Remaining InstallLocation
    if let Some(ref loc) = app.install_location {
        let p = Path::new(loc);
        if p.exists() && safety::is_path_forbidden(loc).is_none() {
            let norm = safety::normalize_path_key(loc);
            if seen_paths.insert(norm) {
                let sz = compute_dir_size_fast(loc).unwrap_or(0);
                let locks = win32::get_file_locks(loc);
                items.push(ResidualItem {
                    id: format!("res_{}", items.len() + 1),
                    kind: ResidualKind::Folder,
                    path: loc.clone(),
                    display_name: p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(loc)
                        .to_string(),
                    size_bytes: sz,
                    confidence: ConfidenceLevel::Safe,
                    confidence_score: 98,
                    reason: "Carpeta de instalación remanente del programa desinstalado.".to_string(),
                    locked_by: locks,
                    selected_by_default: true,
                });
            }
        }
    }

    // 2. AppData / LocalAppData / LocalLow / ProgramData / Program Files
    let roots = collect_app_search_roots();
    for (root_path, root_label) in &roots {
        if !root_path.is_dir() {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(root_path) else {
            continue;
        };
        for entry in entries.flatten() {
            let entry_path = entry.path();
            if !entry_path.is_dir() {
                continue;
            }
            let Some(dir_name) = entry_path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let full_str = entry_path.to_string_lossy().to_string();
            if safety::is_path_forbidden(&full_str).is_some() {
                continue;
            }

            let dir_norm = normalize_token(dir_name);
            let is_product_match = product_tokens.iter().any(|t| dir_norm == *t);

            if is_product_match {
                let key = safety::normalize_path_key(&full_str);
                if seen_paths.insert(key) {
                    let sz = compute_dir_size_fast(&full_str).unwrap_or(0);
                    let locks = win32::get_file_locks(&full_str);
                    items.push(ResidualItem {
                        id: format!("res_{}", items.len() + 1),
                        kind: ResidualKind::Folder,
                        path: full_str,
                        display_name: format!("{root_label}\\{dir_name}"),
                        size_bytes: sz,
                        confidence: ConfidenceLevel::Safe,
                        confidence_score: 93,
                        reason: format!("Carpeta de datos/caché con coincidencia exacta en {root_label}."),
                        locked_by: locks,
                        selected_by_default: true,
                    });
                }
                continue;
            }

            // Check publisher folder (<Root>\<Publisher> or <Root>\<Publisher>\<Product>)
            let is_publisher_match = !pub_norm.is_empty()
                && !safety::is_generic_token(&pub_norm)
                && (normalize_token(dir_name) == pub_norm
                    || dir_name.eq_ignore_ascii_case(&pub_raw));

            if is_publisher_match {
                // First look inside for <Publisher>\<Product>
                let mut found_child_product = false;
                if let Ok(sub_entries) = std::fs::read_dir(&entry_path) {
                    for sub in sub_entries.flatten() {
                        let sub_path = sub.path();
                        if !sub_path.is_dir() {
                            continue;
                        }
                        if let Some(sub_name) = sub_path.file_name().and_then(|n| n.to_str()) {
                            let sub_norm = normalize_token(sub_name);
                            if product_tokens.iter().any(|t| sub_norm == *t) {
                                let sub_str = sub_path.to_string_lossy().to_string();
                                if safety::is_path_forbidden(&sub_str).is_none()
                                    && seen_paths.insert(safety::normalize_path_key(&sub_str))
                                {
                                    let sz = compute_dir_size_fast(&sub_str).unwrap_or(0);
                                    let locks = win32::get_file_locks(&sub_str);
                                    items.push(ResidualItem {
                                        id: format!("res_{}", items.len() + 1),
                                        kind: ResidualKind::Folder,
                                        path: sub_str,
                                        display_name: format!("{root_label}\\{dir_name}\\{sub_name}"),
                                        size_bytes: sz,
                                        confidence: ConfidenceLevel::Safe,
                                        confidence_score: 94,
                                        reason: "Subcarpeta exacta del producto dentro de la carpeta del fabricante.".to_string(),
                                        locked_by: locks,
                                        selected_by_default: true,
                                    });
                                    found_child_product = true;
                                }
                            }
                        }
                    }
                }

                // Evaluate publisher root folder itself via Sibling Publisher Guard
                if !found_child_product {
                    let key = safety::normalize_path_key(&full_str);
                    if seen_paths.insert(key) {
                        let sz = compute_dir_size_fast(&full_str).unwrap_or(0);
                        if !sibling_apps.is_empty() {
                            items.push(ResidualItem {
                                id: format!("res_{}", items.len() + 1),
                                kind: ResidualKind::Folder,
                                path: full_str,
                                display_name: format!("{root_label}\\{dir_name}"),
                                size_bytes: sz,
                                confidence: ConfidenceLevel::Blocked,
                                confidence_score: 0,
                                reason: format!(
                                    "Protegida por Sibling Guard: sigue instalada {}.",
                                    sibling_apps.iter().take(2).cloned().collect::<Vec<_>>().join(", ")
                                ),
                                locked_by: Vec::new(),
                                selected_by_default: false,
                            });
                        } else {
                            items.push(ResidualItem {
                                id: format!("res_{}", items.len() + 1),
                                kind: ResidualKind::Folder,
                                path: full_str,
                                display_name: format!("{root_label}\\{dir_name}"),
                                size_bytes: sz,
                                confidence: ConfidenceLevel::Review,
                                confidence_score: 72,
                                reason: "Carpeta del fabricante sin otras apps hermanas detectadas; revisá si guardás perfiles.".to_string(),
                                locked_by: Vec::new(),
                                selected_by_default: false,
                            });
                        }
                    }
                }
            }
        }
    }

    // 3. Documents (ALWAYS Review, never Safe)
    if let Ok(user_prof) = std::env::var("USERPROFILE") {
        let docs = PathBuf::from(&user_prof).join("Documents");
        if docs.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&docs) {
                for entry in entries.flatten() {
                    let ep = entry.path();
                    if !ep.is_dir() {
                        continue;
                    }
                    if let Some(name) = ep.file_name().and_then(|n| n.to_str()) {
                        let norm = normalize_token(name);
                        if product_tokens.iter().any(|t| norm == *t) {
                            let full = ep.to_string_lossy().to_string();
                            if safety::is_path_forbidden(&full).is_none()
                                && seen_paths.insert(safety::normalize_path_key(&full))
                            {
                                let sz = compute_dir_size_fast(&full).unwrap_or(0);
                                items.push(ResidualItem {
                                    id: format!("res_{}", items.len() + 1),
                                    kind: ResidualKind::Folder,
                                    path: full,
                                    display_name: format!("Documents\\{name}"),
                                    size_bytes: sz,
                                    confidence: ConfidenceLevel::Review,
                                    confidence_score: 65,
                                    reason: "Está en Documentos: puede contener partidas guardadas, presets o proyectos.".to_string(),
                                    locked_by: Vec::new(),
                                    selected_by_default: false,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // Run independent PowerShell queries (shortcuts + services/tasks) in parallel with filesystem & registry scan
    let (shortcuts_res, svc_tasks_res) = std::thread::scope(|s| {
        let h_lnk = s.spawn(collect_all_shortcuts);
        let h_svc = s.spawn(|| {
            if let Some(ref loc) = app.install_location {
                if loc.len() > 4 {
                    return collect_app_services_and_tasks(loc);
                }
            }
            Vec::new()
        });

        // 4. Shortcuts are merged after scope finishes
        // 5. Registry leftovers
        scan_app_registry(app, &product_tokens, &pub_norm, &sibling_apps, &mut seen_paths, &mut items);

        (
            h_lnk.join().unwrap_or_default(),
            h_svc.join().unwrap_or_default(),
        )
    });

    // 4. Merge shortcuts pointing to InstallLocation or matching product name when target missing
    merge_app_shortcuts(app, &product_tokens, &shortcuts_res, &mut seen_paths, &mut items);

    // 6. Merge Services & Scheduled Tasks pointing to missing InstallLocation
    for item in svc_tasks_res {
        let dedup_key = match item.kind {
            ResidualKind::Service => format!("svc::{}", item.path).to_ascii_lowercase(),
            ResidualKind::ScheduledTask => format!("task::{}", item.path).to_ascii_lowercase(),
            _ => item.path.to_ascii_lowercase(),
        };
        if seen_paths.insert(dedup_key) {
            let mut next = item;
            next.id = format!("res_{}", items.len() + 1);
            items.push(next);
        }
    }

    // Sort: Safe first, then Review, then Blocked, highest bytes first
    items.sort_by(|a, b| {
        let rank = |c: ConfidenceLevel| match c {
            ConfidenceLevel::Safe => 0,
            ConfidenceLevel::Review => 1,
            ConfidenceLevel::Blocked => 2,
        };
        rank(a.confidence)
            .cmp(&rank(b.confidence))
            .then_with(|| b.size_bytes.cmp(&a.size_bytes))
    });

    let safe_count = items.iter().filter(|i| i.confidence == ConfidenceLevel::Safe).count();
    let review_count = items.iter().filter(|i| i.confidence == ConfidenceLevel::Review).count();
    let blocked_count = items.iter().filter(|i| i.confidence == ConfidenceLevel::Blocked).count();
    let safe_bytes = items
        .iter()
        .filter(|i| i.confidence == ConfidenceLevel::Safe)
        .map(|i| i.size_bytes)
        .sum();
    let review_bytes = items
        .iter()
        .filter(|i| i.confidence == ConfidenceLevel::Review)
        .map(|i| i.size_bytes)
        .sum();

    ResidualScanResult {
        app_id: app.id.clone(),
        app_name: app.name.clone(),
        sibling_apps,
        items,
        safe_count,
        review_count,
        blocked_count,
        safe_bytes,
        review_bytes,
        elapsed_ms: start.elapsed().as_millis() as u64,
    }
}

fn collect_app_search_roots() -> Vec<(PathBuf, &'static str)> {
    let mut roots = Vec::new();
    if let Ok(v) = std::env::var("APPDATA") {
        roots.push((PathBuf::from(v), "AppData\\Roaming"));
    }
    if let Ok(v) = std::env::var("LOCALAPPDATA") {
        let p = PathBuf::from(&v);
        roots.push((p.clone(), "AppData\\Local"));
        if let Some(parent) = p.parent() {
            roots.push((parent.join("LocalLow"), "AppData\\LocalLow"));
        }
    }
    if let Ok(v) = std::env::var("ProgramData") {
        roots.push((PathBuf::from(v), "ProgramData"));
    }
    if let Ok(v) = std::env::var("ProgramFiles") {
        roots.push((PathBuf::from(v), "Program Files"));
    }
    if let Ok(v) = std::env::var("ProgramFiles(x86)") {
        roots.push((PathBuf::from(v), "Program Files (x86)"));
    }
    roots
}

fn build_product_tokens(app: &InstalledApp) -> Vec<String> {
    let mut raw_candidates = Vec::new();
    raw_candidates.push(app.name.clone());

    // Strip version numbers / arch tags: e.g. "7-Zip 24.08 (x64)" -> "7-Zip"
    let stripped = strip_version_and_arch(&app.name);
    if !stripped.is_empty() {
        raw_candidates.push(stripped);
    }

    if let Some(ref loc) = app.install_location {
        if let Some(leaf) = Path::new(loc).file_name().and_then(|n| n.to_str()) {
            raw_candidates.push(leaf.to_string());
        }
    }
    if let Some(exe) = app
        .display_icon
        .as_deref()
        .and_then(win32::clean_exe_path_from_spec)
    {
        if let Some(stem) = Path::new(&exe).file_stem().and_then(|n| n.to_str()) {
            raw_candidates.push(stem.to_string());
        }
    }

    let mut tokens = Vec::new();
    for c in raw_candidates {
        let norm = normalize_token(&c);
        if !safety::is_generic_token(&norm) && !tokens.contains(&norm) {
            tokens.push(norm);
        }
    }
    tokens
}

pub fn normalize_token(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase()
}

fn strip_version_and_arch(name: &str) -> String {
    let mut parts = Vec::new();
    for word in name.split_whitespace() {
        let wl = word.to_ascii_lowercase();
        if wl.starts_with('(')
            || wl == "x64"
            || wl == "x86"
            || wl == "64-bit"
            || wl == "32-bit"
            || wl.chars().next().map_or(false, |c| c.is_ascii_digit() && word.contains('.'))
        {
            break;
        }
        parts.push(word);
    }
    parts.join(" ")
}

#[derive(Debug, Deserialize)]
struct ShortcutInfo {
    #[serde(rename = "LnkPath")]
    lnk_path: String,
    #[serde(rename = "TargetPath")]
    target_path: String,
}

pub fn collect_all_shortcuts() -> Vec<(String, String)> {
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$dirs = @(
  [Environment]::GetFolderPath('Desktop'),
  [Environment]::GetFolderPath('CommonDesktopDirectory'),
  [Environment]::GetFolderPath('StartMenu'),
  [Environment]::GetFolderPath('CommonStartMenu')
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -Unique
$sh = New-Object -ComObject WScript.Shell
$out = foreach ($d in $dirs) {
  Get-ChildItem -LiteralPath $d -Filter '*.lnk' -Recurse -File | ForEach-Object {
    try {
      $sc = $sh.CreateShortcut($_.FullName)
      if ($sc.TargetPath) {
        [PSCustomObject]@{ LnkPath = $_.FullName; TargetPath = $sc.TargetPath }
      }
    } catch {}
  }
}
@($out) | ConvertTo-Json -Compress
"#;

    let Ok(out) = win32::run_powershell_with_timeout(script, 15) else {
        return Vec::new();
    };
    let text = out.stdout.trim();
    if text.is_empty() || text == "null" {
        return Vec::new();
    }
    let parsed: Vec<ShortcutInfo> = if text.starts_with('[') {
        serde_json::from_str(text).unwrap_or_default()
    } else if text.starts_with('{') {
        serde_json::from_str::<ShortcutInfo>(text)
            .map(|x| vec![x])
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    parsed
        .into_iter()
        .map(|s| (s.lnk_path, s.target_path))
        .collect()
}

fn merge_app_shortcuts(
    app: &InstalledApp,
    product_tokens: &[String],
    shortcuts: &[(String, String)],
    seen_paths: &mut HashSet<String>,
    items: &mut Vec<ResidualItem>,
) {
    let loc_norm = app
        .install_location
        .as_deref()
        .map(safety::normalize_path_key)
        .filter(|s| s.len() > 4);

    for (lnk, target) in shortcuts {
        let target_norm = safety::normalize_path_key(target);
        let points_to_app = loc_norm
            .as_ref()
            .map_or(false, |loc| target_norm.starts_with(&format!("{loc}\\")) || target_norm == *loc);
        let lnk_stem = Path::new(lnk)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(normalize_token)
            .unwrap_or_default();
        let name_match = !lnk_stem.is_empty() && product_tokens.iter().any(|t| lnk_stem == *t);

        if (points_to_app || name_match) && !Path::new(target).exists() {
            if safety::is_path_forbidden(lnk).is_none()
                && seen_paths.insert(safety::normalize_path_key(lnk))
            {
                let sz = std::fs::metadata(lnk).map(|m| m.len()).unwrap_or(0);
                items.push(ResidualItem {
                    id: format!("res_{}", items.len() + 1),
                    kind: ResidualKind::Shortcut,
                    path: lnk.clone(),
                    display_name: Path::new(lnk)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(lnk)
                        .to_string(),
                    size_bytes: sz,
                    confidence: ConfidenceLevel::Safe,
                    confidence_score: 96,
                    reason: format!("Acceso directo roto (apunta a '{target}', que ya no existe)."),
                    locked_by: Vec::new(),
                    selected_by_default: true,
                });
            }
        }
    }
}

fn scan_app_registry(
    app: &InstalledApp,
    product_tokens: &[String],
    pub_norm: &str,
    sibling_apps: &[String],
    seen_paths: &mut HashSet<String>,
    items: &mut Vec<ResidualItem>,
) {
    // 1. Residual Uninstall registry key if uninstaller left it behind (or skipped official uninstaller)
    if let Some(ref reg_key) = app.registry_key {
        if safety::reg_key_exists(reg_key)
            && safety::is_registry_key_forbidden(reg_key).is_none()
            && seen_paths.insert(reg_key.to_ascii_lowercase())
        {
            items.push(ResidualItem {
                id: format!("res_{}", items.len() + 1),
                kind: ResidualKind::RegistryKey,
                path: reg_key.clone(),
                display_name: format!("Entrada de desinstalación: {}", app.name),
                size_bytes: 0,
                confidence: ConfidenceLevel::Safe,
                confidence_score: 97,
                reason: "Clave residual en la lista de Programas Instalados de Windows.".to_string(),
                locked_by: Vec::new(),
                selected_by_default: true,
            });
        }
    }

    // 2. HKCU\Software & HKLM\SOFTWARE product/publisher keys
    let sw_roots = [
        (HKEY_CURRENT_USER, "HKCU", "Software"),
        (HKEY_LOCAL_MACHINE, "HKLM", "SOFTWARE"),
        (HKEY_LOCAL_MACHINE, "HKLM", "SOFTWARE\\WOW6432Node"),
    ];

    for (hive_c, hive_lbl, base_sub) in sw_roots {
        let root = RegKey::predef(hive_c);
        let Ok(sw_key) = root.open_subkey_with_flags(base_sub, KEY_READ) else {
            continue;
        };
        for sub_name in sw_key.enum_keys().flatten() {
            let sub_norm = normalize_token(&sub_name);
            let full = format!("{hive_lbl}\\{base_sub}\\{sub_name}");

            if product_tokens.iter().any(|t| sub_norm == *t) {
                if safety::is_registry_key_forbidden(&full).is_none()
                    && seen_paths.insert(full.to_ascii_lowercase())
                {
                    items.push(ResidualItem {
                        id: format!("res_{}", items.len() + 1),
                        kind: ResidualKind::RegistryKey,
                        path: full.clone(),
                        display_name: full,
                        size_bytes: 0,
                        confidence: ConfidenceLevel::Safe,
                        confidence_score: 92,
                        reason: "Clave de configuración residual con nombre exacto del producto.".to_string(),
                        locked_by: Vec::new(),
                        selected_by_default: true,
                    });
                }
                continue;
            }

            if !pub_norm.is_empty()
                && !safety::is_generic_token(pub_norm)
                && sub_norm == pub_norm
            {
                if let Ok(pub_key) = sw_key.open_subkey_with_flags(&sub_name, KEY_READ) {
                    let mut child_matched = false;
                    for child in pub_key.enum_keys().flatten() {
                        if product_tokens.iter().any(|t| normalize_token(&child) == *t) {
                            let child_full = format!("{full}\\{child}");
                            if safety::is_registry_key_forbidden(&child_full).is_none()
                                && seen_paths.insert(child_full.to_ascii_lowercase())
                            {
                                items.push(ResidualItem {
                                    id: format!("res_{}", items.len() + 1),
                                    kind: ResidualKind::RegistryKey,
                                    path: child_full.clone(),
                                    display_name: child_full,
                                    size_bytes: 0,
                                    confidence: ConfidenceLevel::Safe,
                                    confidence_score: 94,
                                    reason: "Subclave exacta del producto bajo la clave del fabricante.".to_string(),
                                    locked_by: Vec::new(),
                                    selected_by_default: true,
                                });
                                child_matched = true;
                            }
                        }
                    }

                    if !child_matched
                        && safety::is_registry_key_forbidden(&full).is_none()
                        && seen_paths.insert(full.to_ascii_lowercase())
                    {
                        if !sibling_apps.is_empty() {
                            items.push(ResidualItem {
                                id: format!("res_{}", items.len() + 1),
                                kind: ResidualKind::RegistryKey,
                                path: full.clone(),
                                display_name: full,
                                size_bytes: 0,
                                confidence: ConfidenceLevel::Blocked,
                                confidence_score: 0,
                                reason: format!(
                                    "Protegida por Sibling Guard: sigue instalada {}.",
                                    sibling_apps[0]
                                ),
                                locked_by: Vec::new(),
                                selected_by_default: false,
                            });
                        } else {
                            items.push(ResidualItem {
                                id: format!("res_{}", items.len() + 1),
                                kind: ResidualKind::RegistryKey,
                                path: full.clone(),
                                display_name: full,
                                size_bytes: 0,
                                confidence: ConfidenceLevel::Review,
                                confidence_score: 70,
                                reason: "Clave del fabricante en el Registro; revisá antes de borrar.".to_string(),
                                locked_by: Vec::new(),
                                selected_by_default: false,
                            });
                        }
                    }
                }
            }
        }
    }

    // 3. Startup Run/RunOnce values pointing to InstallLocation
    if let Some(ref loc) = app.install_location {
        let loc_norm = safety::normalize_path_key(loc);
        if loc_norm.len() > 4 {
            let run_paths = [
                (HKEY_CURRENT_USER, "HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
                (HKEY_CURRENT_USER, "HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce"),
                (HKEY_LOCAL_MACHINE, "HKLM", "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run"),
                (HKEY_LOCAL_MACHINE, "HKLM", "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run"),
            ];
            for (hive_c, hive_lbl, sub) in run_paths {
                let root = RegKey::predef(hive_c);
                let Ok(rk) = root.open_subkey_with_flags(sub, KEY_READ) else {
                    continue;
                };
                for (val_name, val_data) in rk.enum_values().flatten() {
                    let s = val_data.to_string().to_ascii_lowercase();
                    if s.contains(&loc_norm) {
                        let spec = format!("{hive_lbl}\\{sub}::{val_name}");
                        if seen_paths.insert(spec.to_ascii_lowercase()) {
                            items.push(ResidualItem {
                                id: format!("res_{}", items.len() + 1),
                                kind: ResidualKind::Startup,
                                path: spec,
                                display_name: format!("Inicio automático: {val_name}"),
                                size_bytes: 0,
                                confidence: ConfidenceLevel::Safe,
                                confidence_score: 95,
                                reason: "Entrada de inicio automático que apunta a la carpeta eliminada.".to_string(),
                                locked_by: Vec::new(),
                                selected_by_default: true,
                            });
                        }
                    }
                }
            }
        }
    }
}

fn collect_app_services_and_tasks(install_location: &str) -> Vec<ResidualItem> {
    let mut items = Vec::new();
    let loc_norm = safety::normalize_path_key(install_location);
    let root = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(svcs) = root.open_subkey_with_flags("SYSTEM\\CurrentControlSet\\Services", KEY_READ) {
        for svc_name in svcs.enum_keys().flatten() {
            if safety::is_service_forbidden(&svc_name).is_some() {
                continue;
            }
            let Ok(sk) = svcs.open_subkey_with_flags(&svc_name, KEY_READ) else {
                continue;
            };
            let img: String = sk.get_value("ImagePath").unwrap_or_default();
            if img.is_empty() {
                continue;
            }
            let img_norm = safety::normalize_path_key(&img);
            if img_norm.contains(&loc_norm) {
                let exe_missing = win32::clean_exe_path_from_spec(&img)
                    .map(|p| !Path::new(&p).exists())
                    .unwrap_or(false);
                if exe_missing {
                    items.push(ResidualItem {
                        id: String::new(),
                        kind: ResidualKind::Service,
                        path: svc_name.clone(),
                        display_name: format!("Servicio huérfano: {svc_name}"),
                        size_bytes: 0,
                        confidence: ConfidenceLevel::Safe,
                        confidence_score: 94,
                        reason: "Servicio de Windows cuyo ejecutable pertenecía a esta app y ya no existe.".to_string(),
                        locked_by: Vec::new(),
                        selected_by_default: true,
                    });
                }
            }
        }
    }

    // Scheduled tasks pointing to InstallLocation
    let ps = "$ErrorActionPreference='SilentlyContinue'; $target=$env:EP_LOC_NORM; Get-ScheduledTask | Where-Object { $_.TaskPath -notlike '\\Microsoft\\*' } | ForEach-Object { $acts = ($_.Actions | ForEach-Object { $_.Execute + ' ' + $_.Arguments }) -join ' '; if ($acts.ToLower().Contains($target)) { [PSCustomObject]@{ TaskName = $_.TaskName; TaskPath = $_.TaskPath; Execute = $acts } } } | ConvertTo-Json -Compress";
    if let Ok(out) = win32::run_powershell_with_env_and_timeout(ps, &[("EP_LOC_NORM", &loc_norm)], 12) {
        let text = out.stdout.trim();
        if !text.is_empty() && text != "null" {
            #[derive(Deserialize)]
            struct TaskRow {
                #[serde(rename = "TaskName")]
                task_name: String,
                #[serde(rename = "TaskPath")]
                task_path: String,
            }
            let rows: Vec<TaskRow> = if text.starts_with('[') {
                serde_json::from_str(text).unwrap_or_default()
            } else if text.starts_with('{') {
                serde_json::from_str::<TaskRow>(text).map(|x| vec![x]).unwrap_or_default()
            } else {
                Vec::new()
            };
            for r in rows {
                let full_task = format!("{}{}", r.task_path, r.task_name);
                if safety::is_scheduled_task_forbidden(&full_task).is_none() {
                    items.push(ResidualItem {
                        id: String::new(),
                        kind: ResidualKind::ScheduledTask,
                        path: full_task,
                        display_name: format!("Tarea programada: {}", r.task_name),
                        size_bytes: 0,
                        confidence: ConfidenceLevel::Safe,
                        confidence_score: 94,
                        reason: "Tarea programada que ejecutaba binarios de la carpeta eliminada.".to_string(),
                        locked_by: Vec::new(),
                        selected_by_default: true,
                    });
                }
            }
        }
    }
    items
}

pub fn execute_cleanup(req: CleanupRequest) -> Result<CleanupResult, String> {
    // 1. Export all Registry keys/Startups to automatic .reg backup BEFORE deleting any
    let reg_keys: Vec<String> = req
        .items
        .iter()
        .filter(|i| matches!(i.kind, ResidualKind::RegistryKey | ResidualKind::Startup))
        .map(|i| i.path.clone())
        .collect();

    let backup_reg_path = if !reg_keys.is_empty() {
        safety::export_registry_keys_to_backup(&req.app_name, &reg_keys)?
    } else {
        None
    };

    let mut outcomes = Vec::with_capacity(req.items.len());
    let mut removed_count = 0usize;
    let mut deferred_count = 0usize;
    let mut failed_count = 0usize;
    let mut freed_bytes = 0u64;

    for item in &req.items {
        let outcome = match item.kind {
            ResidualKind::Folder | ResidualKind::File | ResidualKind::Shortcut => {
                match safety::delete_filesystem_item(&item.path, req.permanent, req.defer_if_locked) {
                    Ok(deferred) => {
                        if deferred {
                            deferred_count += 1;
                        } else {
                            removed_count += 1;
                            freed_bytes = freed_bytes.saturating_add(item.size_bytes);
                        }
                        CleanupItemOutcome {
                            id: item.id.clone(),
                            path: item.path.clone(),
                            kind: item.kind,
                            deleted: !deferred,
                            deferred_reboot: deferred,
                            freed_bytes: if deferred { 0 } else { item.size_bytes },
                            error: None,
                        }
                    }
                    Err(err) => {
                        failed_count += 1;
                        CleanupItemOutcome {
                            id: item.id.clone(),
                            path: item.path.clone(),
                            kind: item.kind,
                            deleted: false,
                            deferred_reboot: false,
                            freed_bytes: 0,
                            error: Some(err),
                        }
                    }
                }
            }
            ResidualKind::RegistryKey | ResidualKind::Startup => {
                match safety::delete_registry_item(&item.path) {
                    Ok(()) => {
                        removed_count += 1;
                        CleanupItemOutcome {
                            id: item.id.clone(),
                            path: item.path.clone(),
                            kind: item.kind,
                            deleted: true,
                            deferred_reboot: false,
                            freed_bytes: 0,
                            error: None,
                        }
                    }
                    Err(err) => {
                        failed_count += 1;
                        CleanupItemOutcome {
                            id: item.id.clone(),
                            path: item.path.clone(),
                            kind: item.kind,
                            deleted: false,
                            deferred_reboot: false,
                            freed_bytes: 0,
                            error: Some(err),
                        }
                    }
                }
            }
            ResidualKind::Service => {
                if let Some(reason) = safety::is_service_forbidden(&item.path) {
                    failed_count += 1;
                    CleanupItemOutcome {
                        id: item.id.clone(),
                        path: item.path.clone(),
                        kind: item.kind,
                        deleted: false,
                        deferred_reboot: false,
                        freed_bytes: 0,
                        error: Some(reason.to_string()),
                    }
                } else {
                    let stop_res = win32::run_command_with_timeout("sc.exe", &["stop", &item.path], 10, true);
                    let _ = stop_res;
                    match win32::run_command_with_timeout("sc.exe", &["delete", &item.path], 10, true) {
                        Ok(out) if out.exit_code == Some(0) => {
                            removed_count += 1;
                            CleanupItemOutcome {
                                id: item.id.clone(),
                                path: item.path.clone(),
                                kind: item.kind,
                                deleted: true,
                                deferred_reboot: false,
                                freed_bytes: 0,
                                error: None,
                            }
                        }
                        Ok(out) => {
                            failed_count += 1;
                            CleanupItemOutcome {
                                id: item.id.clone(),
                                path: item.path.clone(),
                                kind: item.kind,
                                deleted: false,
                                deferred_reboot: false,
                                freed_bytes: 0,
                                error: Some(format!("sc.exe delete falló (requiere Admin): {}", out.stdout.trim())),
                            }
                        }
                        Err(e) => {
                            failed_count += 1;
                            CleanupItemOutcome {
                                id: item.id.clone(),
                                path: item.path.clone(),
                                kind: item.kind,
                                deleted: false,
                                deferred_reboot: false,
                                freed_bytes: 0,
                                error: Some(e),
                            }
                        }
                    }
                }
            }
            ResidualKind::ScheduledTask => {
                if let Some(reason) = safety::is_scheduled_task_forbidden(&item.path) {
                    failed_count += 1;
                    CleanupItemOutcome {
                        id: item.id.clone(),
                        path: item.path.clone(),
                        kind: item.kind,
                        deleted: false,
                        deferred_reboot: false,
                        freed_bytes: 0,
                        error: Some(reason.to_string()),
                    }
                } else {
                    match win32::run_command_with_timeout(
                        "schtasks.exe",
                        &["/Delete", "/TN", &item.path, "/F"],
                        12,
                        true,
                    ) {
                        Ok(out) if out.exit_code == Some(0) => {
                            removed_count += 1;
                            CleanupItemOutcome {
                                id: item.id.clone(),
                                path: item.path.clone(),
                                kind: item.kind,
                                deleted: true,
                                deferred_reboot: false,
                                freed_bytes: 0,
                                error: None,
                            }
                        }
                        Ok(out) => {
                            failed_count += 1;
                            CleanupItemOutcome {
                                id: item.id.clone(),
                                path: item.path.clone(),
                                kind: item.kind,
                                deleted: false,
                                deferred_reboot: false,
                                freed_bytes: 0,
                                error: Some(format!("schtasks falló: {}", out.stderr.trim())),
                            }
                        }
                        Err(e) => {
                            failed_count += 1;
                            CleanupItemOutcome {
                                id: item.id.clone(),
                                path: item.path.clone(),
                                kind: item.kind,
                                deleted: false,
                                deferred_reboot: false,
                                freed_bytes: 0,
                                error: Some(e),
                            }
                        }
                    }
                }
            }
        };
        outcomes.push(outcome);
    }

    if removed_count > 0 || deferred_count > 0 || backup_reg_path.is_some() {
        let entry = JournalEntry {
            id: format!("j_{}", Local::now().timestamp_millis()),
            timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            app_name: req.app_name,
            publisher: req.app_publisher,
            action_type: "cleanup".to_string(),
            freed_bytes,
            removed_items: removed_count,
            deferred_items: deferred_count,
            delete_mode: if req.permanent {
                "permanent".to_string()
            } else {
                "trash".to_string()
            },
            backup_reg_path: backup_reg_path.clone(),
        };
        let _ = journal::append_entry(entry);
    }

    Ok(CleanupResult {
        removed_count,
        deferred_count,
        failed_count,
        freed_bytes,
        backup_reg_path,
        outcomes,
    })
}
