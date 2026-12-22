use crate::models::{AppSource, AppSizeEntry, InstalledApp};
use crate::safety;
use crate::win32;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use sysinfo::System;
use walkdir::WalkDir;
use winreg::enums::*;
use winreg::RegKey;

pub fn collect_installed_apps() -> Vec<InstalledApp> {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let running_proc_paths = collect_running_process_paths(&sys);

    let (win32_apps, store_apps) = std::thread::scope(|s| {
        let h_reg = s.spawn(|| scan_registry_apps(&running_proc_paths));
        let h_store = s.spawn(scan_store_apps);
        (
            h_reg.join().unwrap_or_default(),
            h_store.join().unwrap_or_default(),
        )
    });

    let mut all = Vec::with_capacity(win32_apps.len() + store_apps.len());
    all.extend(win32_apps);
    all.extend(store_apps);

    // Deduplicate by (normalized name + source + version) when HKLM and HKCU/WOW6432 repeat the exact same app
    let mut seen: HashSet<String> = HashSet::new();
    let mut deduped = Vec::with_capacity(all.len());
    for app in all {
        let key = format!(
            "{}|{:?}|{}",
            app.name.trim().to_ascii_lowercase(),
            app.source,
            app.version.trim().to_ascii_lowercase()
        );
        if seen.insert(key) {
            deduped.push(app);
        }
    }

    deduped.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    deduped
}

fn collect_running_process_paths(sys: &System) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    for (pid, proc_info) in sys.processes() {
        if let Some(exe) = proc_info.exe() {
            out.push((pid.as_u32(), exe.to_string_lossy().to_ascii_lowercase()));
        }
    }
    out
}

fn find_running_pids_for_app(
    install_location: Option<&str>,
    display_icon: Option<&str>,
    proc_paths: &[(u32, String)],
) -> Vec<u32> {
    let mut pids = Vec::new();
    let loc_norm = install_location
        .map(safety::normalize_path_key)
        .filter(|s| s.len() > 4);
    let exe_norm = display_icon
        .and_then(win32::clean_exe_path_from_spec)
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| s.ends_with(".exe"));

    for (pid, ppath) in proc_paths {
        let matched = loc_norm
            .as_ref()
            .map_or(false, |loc| ppath.starts_with(&format!("{loc}\\")) || ppath == loc)
            || exe_norm.as_ref().map_or(false, |exe| ppath == exe);
        if matched && !pids.contains(pid) {
            pids.push(*pid);
        }
    }
    pids
}

fn scan_registry_apps(proc_paths: &[(u32, String)]) -> Vec<InstalledApp> {
    let branches = [
        (
            HKEY_LOCAL_MACHINE,
            "HKLM",
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            "HKLM",
            "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            HKEY_CURRENT_USER,
            "HKCU",
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
    ];

    let mut out = Vec::new();
    for (hive_const, hive_label, sub_path) in branches {
        let root = RegKey::predef(hive_const);
        let Ok(uninstall_key) = root.open_subkey_with_flags(sub_path, KEY_READ) else {
            continue;
        };

        for sub_name in uninstall_key.enum_keys().flatten() {
            let Ok(app_key) = uninstall_key.open_subkey_with_flags(&sub_name, KEY_READ) else {
                continue;
            };

            let name: String = app_key.get_value("DisplayName").unwrap_or_default();
            let name = name.trim().to_string();
            if name.is_empty() {
                continue;
            }

            let sys_comp: u32 = app_key.get_value("SystemComponent").unwrap_or(0);
            let parent_key: String = app_key.get_value("ParentKeyName").unwrap_or_default();
            let release_type: String = app_key.get_value("ReleaseType").unwrap_or_default();
            // Skip Windows security updates / KB hotfixes without uninstall UI
            if !parent_key.is_empty()
                || release_type.eq_ignore_ascii_case("Security Update")
                || release_type.eq_ignore_ascii_case("Hotfix")
            {
                continue;
            }

            let uninstall_str: Option<String> = app_key
                .get_value::<String, _>("UninstallString")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let quiet_str: Option<String> = app_key
                .get_value::<String, _>("QuietUninstallString")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            let no_remove: u32 = app_key.get_value("NoRemove").unwrap_or(0);
            if uninstall_str.is_none() && quiet_str.is_none() && sys_comp == 1 {
                continue;
            }
            if no_remove == 1 && uninstall_str.is_none() {
                continue;
            }

            let publisher: String = app_key
                .get_value::<String, _>("Publisher")
                .unwrap_or_default()
                .trim()
                .to_string();
            let version: String = app_key
                .get_value::<String, _>("DisplayVersion")
                .unwrap_or_default()
                .trim()
                .to_string();
            let install_date: Option<String> = app_key
                .get_value::<String, _>("InstallDate")
                .ok()
                .map(|s| format_install_date(&s))
                .filter(|s| !s.is_empty());
            let install_location: Option<String> = app_key
                .get_value::<String, _>("InstallLocation")
                .ok()
                .map(|s| s.trim().trim_matches('"').to_string())
                .filter(|s| !s.is_empty());
            let display_icon: Option<String> = app_key
                .get_value::<String, _>("DisplayIcon")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let estimated_size_kb: Option<u64> = app_key
                .get_value::<u32, _>("EstimatedSize")
                .ok()
                .map(|v| v as u64)
                .filter(|&v| v > 0);
            let windows_installer: u32 = app_key.get_value("WindowsInstaller").unwrap_or(0);

            let full_reg_key = format!("{hive_label}\\{sub_path}\\{sub_name}");
            let source = classify_source(
                &sub_name,
                uninstall_str.as_deref(),
                install_location.as_deref(),
                windows_installer,
            );
            let (is_sys, prot_reason) =
                safety::classify_protection(&name, &publisher, sys_comp == 1);
            let is_broken = detect_broken_entry(
                uninstall_str.as_deref(),
                install_location.as_deref(),
                display_icon.as_deref(),
            );

            let running_pids = find_running_pids_for_app(
                install_location.as_deref(),
                display_icon.as_deref(),
                proc_paths,
            );

            out.push(InstalledApp {
                id: full_reg_key.clone(),
                name,
                publisher: if publisher.is_empty() {
                    "Editor desconocido".to_string()
                } else {
                    publisher
                },
                version: if version.is_empty() {
                    "—".to_string()
                } else {
                    version
                },
                install_date,
                install_location,
                uninstall_string: uninstall_str,
                quiet_uninstall_string: quiet_str,
                display_icon,
                registry_key: Some(full_reg_key),
                package_full_name: None,
                estimated_size_kb,
                actual_size_bytes: None,
                source,
                is_system_component: is_sys,
                protection_reason: prot_reason,
                is_broken,
                icon_data_url: None,
                running_pids,
            });
        }
    }
    out
}

fn classify_source(
    sub_name: &str,
    uninstall_str: Option<&str>,
    install_location: Option<&str>,
    windows_installer: u32,
) -> AppSource {
    let sub_l = sub_name.to_ascii_lowercase();
    let uninst_l = uninstall_str.unwrap_or("").to_ascii_lowercase();
    let loc_l = install_location.unwrap_or("").to_ascii_lowercase();

    if sub_l.starts_with("steam app ")
        || loc_l.contains("\\steamapps\\common\\")
        || uninst_l.contains("steam.exe")
        || loc_l.contains("\\epic games\\")
        || uninst_l.contains("epicgameslauncher")
        || loc_l.contains("\\gog galaxy\\games\\")
        || sub_l.contains("_is1") && loc_l.contains("\\gog games\\")
        || loc_l.contains("\\ubisoft game launcher\\games\\")
        || loc_l.contains("\\ea games\\")
        || loc_l.contains("\\riot games\\")
    {
        return AppSource::Game;
    }

    if windows_installer == 1
        || uninst_l.contains("msiexec")
        || (sub_name.starts_with('{') && sub_name.ends_with('}'))
    {
        return AppSource::Msi;
    }

    AppSource::Win32
}

fn detect_broken_entry(
    uninstall_str: Option<&str>,
    install_location: Option<&str>,
    display_icon: Option<&str>,
) -> bool {
    let loc_missing = install_location
        .map(|l| !Path::new(l).exists())
        .unwrap_or(true);

    if !loc_missing {
        return false;
    }

    if let Some(uninst) = uninstall_str {
        let lower = uninst.to_ascii_lowercase();
        // msiexec uses Windows Installer cache; treat as valid unless MSI is gone
        if lower.contains("msiexec") || lower.contains("rundll32") {
            return false;
        }
        if let Some(exe) = win32::clean_exe_path_from_spec(uninst) {
            if exe.to_ascii_lowercase().ends_with(".exe") && !Path::new(&exe).exists() {
                return true;
            }
            if Path::new(&exe).exists() {
                return false;
            }
        }
    }

    if let Some(icon) = display_icon {
        if let Some(exe) = win32::clean_exe_path_from_spec(icon) {
            if exe.to_ascii_lowercase().ends_with(".exe") && !Path::new(&exe).exists() {
                return true;
            }
        }
    }

    false
}

fn format_install_date(raw: &str) -> String {
    let s = raw.trim();
    if s.len() == 8 && s.chars().all(|c| c.is_ascii_digit()) {
        format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8])
    } else {
        s.to_string()
    }
}

#[derive(Debug, Deserialize)]
struct RawStoreApp {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "PackageFullName")]
    package_full_name: String,
    #[serde(rename = "Publisher")]
    publisher: Option<String>,
    #[serde(rename = "Version")]
    version: Option<String>,
    #[serde(rename = "InstallLocation")]
    install_location: Option<String>,
    #[serde(rename = "DisplayName")]
    display_name: Option<String>,
}

fn scan_store_apps() -> Vec<InstalledApp> {
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$pkgs = Get-AppxPackage | Where-Object {
  -not $_.IsFramework -and -not $_.IsResourcePackage -and $_.SignatureKind -ne 'System' -and -not $_.NonRemovable
}
$result = foreach ($p in $pkgs) {
  $disp = $p.Name
  $manifestPath = Join-Path $p.InstallLocation 'AppxManifest.xml'
  if (Test-Path $manifestPath) {
    try {
      [xml]$xml = Get-Content -LiteralPath $manifestPath -Raw
      $cand = $xml.Package.Properties.DisplayName
      if ($cand -and -not $cand.StartsWith('ms-resource:')) {
        $disp = $cand
      }
    } catch {}
  }
  [PSCustomObject]@{
    Name = $p.Name
    PackageFullName = $p.PackageFullName
    Publisher = $p.Publisher
    Version = $p.Version.ToString()
    InstallLocation = $p.InstallLocation
    DisplayName = $disp
  }
}
@($result) | ConvertTo-Json -Compress -Depth 3
"#;

    let Ok(out) = win32::run_powershell_with_timeout(script, 25) else {
        return Vec::new();
    };
    let text = out.stdout.trim();
    if text.is_empty() || text == "null" {
        return Vec::new();
    }

    let parsed: Vec<RawStoreApp> = if text.starts_with('[') {
        serde_json::from_str(text).unwrap_or_default()
    } else if text.starts_with('{') {
        serde_json::from_str::<RawStoreApp>(text)
            .map(|single| vec![single])
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    parsed
        .into_iter()
        .filter_map(|raw| {
            let pkg = raw.package_full_name.trim().to_string();
            if pkg.is_empty() {
                return None;
            }
            let display = raw
                .display_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&raw.name)
                .to_string();
            let clean_name = clean_store_display_name(&display);
            let publisher = clean_store_publisher(raw.publisher.as_deref().unwrap_or(""));
            let (is_sys, prot_reason) = safety::classify_protection(&clean_name, &publisher, false);

            Some(InstalledApp {
                id: format!("APPX::{pkg}"),
                name: clean_name,
                publisher,
                version: raw.version.unwrap_or_else(|| "Store".to_string()),
                install_date: None,
                install_location: raw.install_location.filter(|s| !s.trim().is_empty()),
                uninstall_string: None,
                quiet_uninstall_string: None,
                display_icon: None,
                registry_key: None,
                package_full_name: Some(pkg),
                estimated_size_kb: None,
                actual_size_bytes: None,
                source: AppSource::Store,
                is_system_component: is_sys,
                protection_reason: prot_reason,
                is_broken: false,
                icon_data_url: None,
                running_pids: Vec::new(),
            })
        })
        .collect()
}

fn clean_store_display_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(after_dot) = trimmed.strip_prefix("Microsoft.") {
        return after_dot.replace('.', " ");
    }
    trimmed.to_string()
}

fn clean_store_publisher(raw: &str) -> String {
    for part in raw.split(',') {
        let p = part.trim();
        if let Some(cn) = p.strip_prefix("CN=") {
            return cn.trim().to_string();
        }
    }
    if raw.trim().is_empty() {
        "Microsoft Store".to_string()
    } else {
        raw.trim().to_string()
    }
}

pub fn hydrate_batch_details(apps: Vec<InstalledApp>) -> Vec<AppSizeEntry> {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let proc_paths = collect_running_process_paths(&sys);

    let len = apps.len();
    if len == 0 {
        return Vec::new();
    }
    let workers = 4.min(len);
    let chunk_size = (len + workers - 1) / workers;
    let proc_ref = &proc_paths;

    let mut out = Vec::with_capacity(len);
    std::thread::scope(|s| {
        let handles: Vec<_> = apps
            .chunks(chunk_size)
            .map(|chunk| {
                s.spawn(move || {
                    chunk
                        .iter()
                        .map(|app| {
                            let size_bytes = app
                                .install_location
                                .as_deref()
                                .and_then(compute_dir_size_fast)
                                .or_else(|| app.estimated_size_kb.map(|kb| kb * 1024));

                            let icon_data_url = win32::extract_icon_data_url(
                                app.display_icon.as_deref(),
                                app.install_location.as_deref(),
                            );
                            let running_pids = find_running_pids_for_app(
                                app.install_location.as_deref(),
                                app.display_icon.as_deref(),
                                proc_ref,
                            );

                            AppSizeEntry {
                                id: app.id.clone(),
                                size_bytes,
                                icon_data_url,
                                running_pids,
                            }
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();

        for h in handles {
            if let Ok(mut part) = h.join() {
                out.append(&mut part);
            }
        }
    });
    out
}

pub fn compute_dir_size_fast(dir: &str) -> Option<u64> {
    let p = Path::new(dir);
    if !p.is_dir() {
        return None;
    }
    // Never measure root system folders if an app erroneously registered "C:\Program Files" as InstallLocation
    if safety::is_path_forbidden(dir).is_some() {
        return None;
    }
    let mut total: u64 = 0;
    let mut file_count: usize = 0;
    for entry in WalkDir::new(p)
        .follow_links(false)
        .max_depth(8)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                total = total.saturating_add(meta.len());
            }
            file_count += 1;
            if file_count > 35_000 {
                break;
            }
        }
    }
    Some(total)
}

pub fn resolve_dropped_target(dropped_path: &str, apps: &[InstalledApp]) -> Option<String> {
    let mut resolved = dropped_path.trim().trim_matches('"').to_string();
    if resolved.to_ascii_lowercase().ends_with(".lnk") {
        let ps = "$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:EP_LNK_PATH); if ($s.TargetPath) { Write-Output $s.TargetPath }";
        if let Ok(out) = win32::run_powershell_with_env_and_timeout(ps, &[("EP_LNK_PATH", &resolved)], 8) {
            let t = out.stdout.trim();
            if !t.is_empty() {
                resolved = t.to_string();
            }
        }
    }

    let norm_target = safety::normalize_path_key(&resolved);
    if norm_target.is_empty() {
        return None;
    }
    let parent_dir = Path::new(&norm_target)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    // 1. Direct InstallLocation match
    let mut best_match: Option<(usize, String)> = None;
    for app in apps {
        if let Some(ref loc) = app.install_location {
            let loc_norm = safety::normalize_path_key(loc);
            if loc_norm.len() > 4
                && (norm_target.starts_with(&format!("{loc_norm}\\")) || norm_target == loc_norm)
            {
                let score = loc_norm.len();
                if best_match.as_ref().map_or(true, |(s, _)| score > *s) {
                    best_match = Some((score, app.id.clone()));
                }
            }
        }
        if let Some(exe) = app
            .display_icon
            .as_deref()
            .and_then(win32::clean_exe_path_from_spec)
        {
            if safety::normalize_path_key(&exe) == norm_target {
                return Some(app.id.clone());
            }
        }
        if let Some(exe) = app
            .uninstall_string
            .as_deref()
            .and_then(win32::clean_exe_path_from_spec)
        {
            if !parent_dir.is_empty()
                && safety::normalize_path_key(&exe).starts_with(&format!("{parent_dir}\\"))
            {
                best_match.get_or_insert((parent_dir.len(), app.id.clone()));
            }
        }
    }

    if best_match.is_some() {
        return best_match.map(|(_, id)| id);
    }

    // 2. Fallback by exe file stem matching app name
    if let Some(stem) = Path::new(&norm_target).file_stem().and_then(|s| s.to_str()) {
        if !safety::is_generic_token(stem) {
            let mut map: HashMap<String, String> = HashMap::new();
            for app in apps {
                map.insert(app.name.to_ascii_lowercase(), app.id.clone());
            }
            for (name_l, id) in map {
                if name_l.contains(stem) {
                    return Some(id);
                }
            }
        }
    }

    None
}
