use crate::models::InstalledApp;
use crate::win32;
use chrono::Local;
use std::path::{Path, PathBuf};
use winreg::enums::*;
use winreg::RegKey;

const GENERIC_TOKENS: &[&str] = &[
    "microsoft",
    "windows",
    "system",
    "system32",
    "syswow64",
    "common",
    "shared",
    "data",
    "temp",
    "tmp",
    "cache",
    "caches",
    "logs",
    "log",
    "config",
    "configs",
    "bin",
    "app",
    "apps",
    "software",
    "default",
    "public",
    "drivers",
    "driver",
    "update",
    "updates",
    "updater",
    "installer",
    "installers",
    "packages",
    "package",
    "programs",
    "program",
    "tools",
    "tool",
    "local",
    "roaming",
    "locallow",
    "low",
    "client",
    "server",
    "service",
    "services",
    "runtime",
    "redistributable",
    "edition",
    "setup",
    "uninstaller",
    "uninstall",
    "helper",
    "launcher",
    "desktop",
    "documents",
    "downloads",
    "users",
    "user",
    "files",
    "file",
    "core",
    "main",
    "base",
    "win32",
    "win64",
    "x64",
    "x86",
    "amd64",
    "release",
    "debug",
    "build",
    "assets",
    "resources",
];

pub fn normalize_path_key(path: &str) -> String {
    let mut s = path.trim().replace('/', "\\").to_ascii_lowercase();
    if let Some(rest) = s.strip_prefix("\\\\?\\unc\\") {
        s = format!("\\\\{rest}");
    } else if let Some(rest) = s.strip_prefix("\\\\?\\") {
        s = rest.to_string();
    } else if let Some(rest) = s.strip_prefix("\\\\.\\") {
        s = rest.to_string();
    }
    while s.ends_with('\\') && s.len() > 3 {
        s.pop();
    }
    s
}

pub fn is_generic_token(token: &str) -> bool {
    let clean = token.trim().to_ascii_lowercase();
    if clean.len() < 4 {
        return true;
    }
    is_explicitly_generic_name(&clean)
}

pub fn is_explicitly_generic_name(name: &str) -> bool {
    let clean = name.trim().to_ascii_lowercase();
    if clean.len() < 2 {
        return true;
    }
    if clean.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-' || c == '_') {
        return true;
    }
    GENERIC_TOKENS.contains(&clean.as_str())
}

pub fn is_path_forbidden(path: &str) -> Option<&'static str> {
    let raw_trimmed = path.trim();
    if raw_trimmed.is_empty() {
        return Some("Ruta vacía.");
    }
    if Path::new(raw_trimmed)
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Some("Bloqueado: la ruta contiene segmentos '..' no permitidos.");
    }
    let norm = normalize_path_key(raw_trimmed);
    if norm.is_empty() {
        return Some("Ruta vacía.");
    }
    // Block drive roots like "c:", "c:\"
    if norm.len() <= 3 && norm.as_bytes().get(1) == Some(&b':') {
        return Some("Bloqueado: raíz de disco.");
    }
    if norm.starts_with("\\\\") {
        return Some("Bloqueado: ruta de red UNC.");
    }

    let win_dir = std::env::var("WINDIR")
        .unwrap_or_else(|_| "C:\\Windows".to_string())
        .to_ascii_lowercase();
    let prog_files = std::env::var("ProgramFiles")
        .unwrap_or_else(|_| "C:\\Program Files".to_string())
        .to_ascii_lowercase();
    let prog_files_x86 = std::env::var("ProgramFiles(x86)")
        .unwrap_or_else(|_| "C:\\Program Files (x86)".to_string())
        .to_ascii_lowercase();
    let prog_data = std::env::var("ProgramData")
        .unwrap_or_else(|_| "C:\\ProgramData".to_string())
        .to_ascii_lowercase();
    let user_profile = std::env::var("USERPROFILE")
        .unwrap_or_else(|_| "C:\\Users\\Default".to_string())
        .to_ascii_lowercase();
    let appdata = std::env::var("APPDATA")
        .unwrap_or_else(|_| format!("{user_profile}\\AppData\\Roaming"))
        .to_ascii_lowercase();
    let local_appdata = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| format!("{user_profile}\\AppData\\Local"))
        .to_ascii_lowercase();
    let locallow = format!("{user_profile}\\appdata\\locallow");

    // Block Windows tree entirely
    if norm == win_dir || norm.starts_with(&format!("{win_dir}\\")) {
        return Some("Bloqueado: pertenece al directorio del sistema Windows.");
    }

    let exact_protected = [
        prog_files.as_str(),
        prog_files_x86.as_str(),
        prog_data.as_str(),
        user_profile.as_str(),
        appdata.as_str(),
        local_appdata.as_str(),
        locallow.as_str(),
        "c:\\users",
        "c:\\program files",
        "c:\\program files (x86)",
        "c:\\programdata",
        "c:\\windows",
        "c:\\recovery",
        "c:\\$recycle.bin",
        "c:\\system volume information",
    ];
    if exact_protected.contains(&norm.as_str()) {
        return Some("Bloqueado: carpeta raíz protegida del sistema o usuario.");
    }

    let user_subdirs = [
        format!("{user_profile}\\appdata"),
        format!("{user_profile}\\documents"),
        format!("{user_profile}\\desktop"),
        format!("{user_profile}\\downloads"),
        format!("{user_profile}\\pictures"),
        format!("{user_profile}\\videos"),
        format!("{user_profile}\\music"),
        format!("{appdata}\\microsoft"),
        format!("{appdata}\\microsoft\\windows"),
        format!("{appdata}\\microsoft\\windows\\start menu"),
        format!("{appdata}\\microsoft\\windows\\start menu\\programs"),
        format!("{appdata}\\microsoft\\windows\\start menu\\programs\\startup"),
        format!("{local_appdata}\\microsoft"),
        format!("{local_appdata}\\packages"),
        format!("{local_appdata}\\programs"),
        format!("{local_appdata}\\temp"),
        format!("{prog_data}\\microsoft"),
        format!("{prog_data}\\microsoft\\windows"),
        format!("{prog_data}\\microsoft\\windows\\start menu"),
        format!("{prog_data}\\microsoft\\windows\\start menu\\programs"),
        format!("{prog_files}\\common files"),
        format!("{prog_files_x86}\\common files"),
        format!("{prog_files}\\windowsapps"),
    ];
    if user_subdirs.iter().any(|p| p == &norm) {
        return Some("Bloqueado: carpeta base protegida de Windows o del perfil.");
    }

    // Protect our own Suite Pulse folders
    if let Some(leaf) = Path::new(&norm).file_name().and_then(|n| n.to_str()) {
        if matches!(leaf, "erasepulse" | "tunigpulse" | "mediapulse" | "netpulse") {
            return Some("Bloqueado: carpeta protegida de Suite Pulse.");
        }
        if is_explicitly_generic_name(leaf) {
            return Some("Bloqueado: el nombre de la carpeta objetivo es demasiado genérico.");
        }
    }

    // Check minimum depth for critical roots (must be at least a child folder, never root)
    let segments: Vec<&str> = norm.split('\\').filter(|s| !s.is_empty()).collect();
    if segments.len() < 2 {
        return Some("Bloqueado: profundidad de ruta insuficiente.");
    }

    None
}

pub fn is_registry_key_forbidden(key: &str) -> Option<&'static str> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Some("Clave de registro vacía.");
    }
    let is_value_spec = trimmed.contains("::");
    let (key_only, value_name) = match trimmed.split_once("::") {
        Some((k, v)) => (k, Some(v.trim())),
        None => (trimmed, None),
    };
    let norm = key_only.trim().trim_end_matches('\\').to_ascii_lowercase();

    if is_value_spec {
        let Some(val) = value_name else {
            return Some("Bloqueado: nombre de valor vacío.");
        };
        if val.is_empty() || val.len() < 2 {
            return Some("Bloqueado: nombre de valor de registro inválido.");
        }
        // Only allow ::Value deletion inside Run / RunOnce startup keys
        if !norm.ends_with("\\currentversion\\run") && !norm.ends_with("\\currentversion\\runonce") {
            return Some("Bloqueado: eliminación individual de valores solo permitida en Run/RunOnce.");
        }
        return None;
    }

    let forbidden_exact = [
        "hklm",
        "hkcu",
        "hkcr",
        "hkey_local_machine",
        "hkey_current_user",
        "hklm\\software",
        "hkcu\\software",
        "hklm\\software\\wow6432node",
        "hklm\\system",
        "hklm\\system\\currentcontrolset",
        "hklm\\system\\currentcontrolset\\services",
        "hklm\\software\\microsoft",
        "hkcu\\software\\microsoft",
        "hklm\\software\\microsoft\\windows",
        "hklm\\software\\microsoft\\windows\\currentversion",
        "hklm\\software\\microsoft\\windows\\currentversion\\uninstall",
        "hklm\\software\\wow6432node\\microsoft\\windows\\currentversion\\uninstall",
        "hkcu\\software\\microsoft\\windows\\currentversion\\uninstall",
        "hklm\\software\\microsoft\\windows\\currentversion\\run",
        "hkcu\\software\\microsoft\\windows\\currentversion\\run",
        "hklm\\software\\microsoft\\windows\\currentversion\\app paths",
        "hkcu\\software\\classes",
        "hklm\\software\\classes",
    ];

    if forbidden_exact.contains(&norm.as_str()) {
        return Some("Bloqueado: clave raíz crítica del Registro.");
    }

    let segments: Vec<&str> = norm.split('\\').filter(|s| !s.is_empty()).collect();
    if segments.len() < 3 {
        return Some("Bloqueado: clave de registro demasiado superficial.");
    }

    if norm.starts_with("hklm\\software\\microsoft\\windows nt\\")
        || norm.starts_with("hklm\\system\\currentcontrolset\\control\\")
    {
        return Some("Bloqueado: rama protegida del núcleo de Windows.");
    }

    // If deleting an entire key (not a ::Value), ensure leaf isn't generic
    if !trimmed.contains("::") {
        if let Some(leaf) = segments.last() {
            if is_explicitly_generic_name(leaf) {
                return Some("Bloqueado: nombre de clave de registro demasiado genérico.");
            }
        }
    }

    None
}

pub fn is_service_forbidden(service_name: &str) -> Option<&'static str> {
    let trimmed = service_name.trim();
    if trimmed.is_empty() {
        return Some("Nombre de servicio vacío.");
    }
    if trimmed.starts_with('-')
        || trimmed.starts_with('/')
        || trimmed.chars().any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '\r' | '\n' | '\0'))
    {
        return Some("Bloqueado: nombre de servicio inválido.");
    }
    let lower = trimmed.to_ascii_lowercase();
    const CRITICAL_SERVICES: &[&str] = &[
        "wuauserv",
        "windefend",
        "mpssvc",
        "eventlog",
        "rpcss",
        "dcomlaunch",
        "dhcp",
        "dnscache",
        "lanmanserver",
        "lanmanworkstation",
        "bfe",
        "cryptsvc",
        "bits",
        "trustedinstaller",
        "sppsvc",
        "samss",
        "lsm",
        "plugplay",
        "power",
        "profsvc",
        "schedule",
        "winmgmt",
        "wscsvc",
        "securityhealthservice",
        "sense",
        "wdnisdrv",
        "wininit",
        "lsass",
    ];
    if CRITICAL_SERVICES.contains(&lower.as_str()) {
        return Some("Bloqueado: servicio crítico de Windows.");
    }
    None
}

pub fn is_scheduled_task_forbidden(task_path: &str) -> Option<&'static str> {
    let trimmed = task_path.trim();
    if trimmed.is_empty() {
        return Some("Ruta de tarea programada vacía.");
    }
    if trimmed.starts_with('/')
        || trimmed.starts_with('-')
        || trimmed.chars().any(|c| matches!(c, '"' | '\r' | '\n' | '\0'))
    {
        return Some("Bloqueado: ruta de tarea programada inválida.");
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("\\microsoft\\") || lower == "\\microsoft" {
        return Some("Bloqueado: tarea programada protegida de Microsoft.");
    }
    None
}

pub fn normalize_publisher(publisher: &str) -> String {
    let mut s = publisher.to_ascii_lowercase();
    for suffix in [
        "incorporated",
        "corporation",
        "limited",
        "company",
        "gmbh",
        "corp.",
        "corp",
        "inc.",
        "inc",
        "ltd.",
        "ltd",
        "llc",
        "s.a.",
        "s.r.l.",
        "co.",
        "pte.",
        "b.v.",
    ] {
        s = s.replace(suffix, " ");
    }
    let cleaned: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn find_sibling_apps(
    target_id: &str,
    target_publisher: &str,
    all_apps: &[InstalledApp],
) -> Vec<String> {
    let norm_target = normalize_publisher(target_publisher);
    if norm_target.len() < 3 || is_generic_token(&norm_target) {
        return Vec::new();
    }
    let mut siblings = Vec::new();
    for app in all_apps {
        if app.id == target_id {
            continue;
        }
        let other_pub = normalize_publisher(&app.publisher);
        if other_pub.is_empty() {
            continue;
        }
        if other_pub == norm_target
            || (norm_target.len() >= 5 && other_pub.contains(&norm_target))
            || (other_pub.len() >= 5 && norm_target.contains(&other_pub))
        {
            siblings.push(app.name.clone());
        }
    }
    siblings
}

pub fn classify_protection(name: &str, publisher: &str, sys_flag: bool) -> (bool, Option<String>) {
    let n = name.to_ascii_lowercase();
    let p = publisher.to_ascii_lowercase();

    if n.contains("erasepulse") || n.contains("tunigpulse") || n.contains("mediapulse") || n.contains("netpulse") {
        return (true, Some("Aplicación de tu Suite Pulse (protegida por defecto)".to_string()));
    }
    if n.contains("visual c++") && (n.contains("redistributable") || n.contains("runtime")) {
        return (true, Some("Runtime compartido requerido por múltiples apps y juegos".to_string()));
    }
    if (n.contains(".net") || n.contains("dotnet"))
        && (n.contains("runtime") || n.contains("desktop runtime") || n.contains("sdk") || n.contains("framework"))
    {
        return (true, Some("Runtime .NET compartido por aplicaciones Windows".to_string()));
    }
    if n.contains("webview2") || n.contains("microsoft edge webview") {
        return (true, Some("Motor WebView2 usado por apps modernas (incluyendo Suite Pulse)".to_string()));
    }
    if n.contains("directx") && (n.contains("runtime") || n.contains("end-user")) {
        return (true, Some("Runtime gráfico DirectX compartido por juegos".to_string()));
    }
    if (p.contains("nvidia") && (n.contains("graphics driver") || n.contains("physx") || n.contains("hd audio driver")))
        || (p.contains("advanced micro devices") && (n.contains("chipset") || n.contains("radeon software") || n.contains("amd software")))
        || (p.contains("intel") && (n.contains("chipset") || n.contains("graphics driver") || n.contains("management engine")))
        || (p.contains("realtek") && (n.contains("audio") || n.contains("ethernet") || n.contains("pci")))
    {
        return (true, Some("Driver de hardware crítico del sistema".to_string()));
    }
    if n.contains("windows sdk") || n.contains("windows software development kit") {
        return (true, Some("Componente SDK de Windows".to_string()));
    }
    if sys_flag {
        return (true, Some("Marcado por Windows como componente del sistema".to_string()));
    }
    (false, None)
}

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("ErasePulse")
}

pub fn backups_dir() -> PathBuf {
    app_data_dir().join("backups")
}

pub fn slugify(s: &str) -> String {
    let out: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect();
    let collapsed = out
        .split('_')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    if collapsed.is_empty() {
        "app".to_string()
    } else {
        collapsed.chars().take(40).collect()
    }
}

pub fn parse_reg_hive(full_key: &str) -> Option<(RegKey, String)> {
    let trimmed = full_key.trim();
    if let Some(sub) = trimmed.strip_prefix("HKLM\\").or_else(|| trimmed.strip_prefix("HKEY_LOCAL_MACHINE\\")) {
        return Some((RegKey::predef(HKEY_LOCAL_MACHINE), sub.to_string()));
    }
    if let Some(sub) = trimmed.strip_prefix("HKCU\\").or_else(|| trimmed.strip_prefix("HKEY_CURRENT_USER\\")) {
        return Some((RegKey::predef(HKEY_CURRENT_USER), sub.to_string()));
    }
    None
}

pub fn reg_key_exists(full_key: &str) -> bool {
    let key_only = full_key.split("::").next().unwrap_or(full_key);
    if let Some((hive, sub)) = parse_reg_hive(key_only) {
        hive.open_subkey_with_flags(&sub, KEY_READ).is_ok()
    } else {
        false
    }
}

pub fn export_registry_keys_to_backup(app_name: &str, keys: &[String]) -> Result<Option<String>, String> {
    let mut existing_keys: Vec<String> = Vec::new();
    for k in keys {
        let base_key = k.split("::").next().unwrap_or(k).trim().to_string();
        if !existing_keys.contains(&base_key) && reg_key_exists(&base_key) {
            existing_keys.push(base_key);
        }
    }
    if existing_keys.is_empty() {
        return Ok(None);
    }

    let bdir = backups_dir();
    std::fs::create_dir_all(&bdir).map_err(|e| format!("No se pudo crear carpeta de respaldos: {e}"))?;
    let stamp = Local::now().format("%Y%m%d_%H%M%S").to_string();
    let final_path = bdir.join(format!("{stamp}_{}.reg", slugify(app_name)));

    let mut merged = String::from("Windows Registry Editor Version 5.00\r\n\r\n");
    let mut exported_any = false;

    for (idx, k) in existing_keys.iter().enumerate() {
        let tmp_file = bdir.join(format!("tmp_{stamp}_{idx}.reg"));
        let tmp_str = tmp_file.to_string_lossy().to_string();
        let reg_cmd_key = if let Some(rest) = k.strip_prefix("HKLM\\") {
            format!("HKEY_LOCAL_MACHINE\\{rest}")
        } else if let Some(rest) = k.strip_prefix("HKCU\\") {
            format!("HKEY_CURRENT_USER\\{rest}")
        } else {
            k.clone()
        };

        let out = win32::run_command_with_timeout(
            "reg.exe",
            &["export", &reg_cmd_key, &tmp_str, "/y"],
            15,
            true,
        )?;
        if out.exit_code != Some(0) {
            let _ = std::fs::remove_file(&tmp_file);
            return Err(format!(
                "Se abortó la limpieza del Registro porque falló el respaldo previo de '{reg_cmd_key}': {}",
                out.stderr.trim()
            ));
        }
        if let Ok(bytes) = std::fs::read(&tmp_file) {
            let text = decode_reg_bytes(&bytes);
            let stripped = text
                .strip_prefix("Windows Registry Editor Version 5.00")
                .unwrap_or(&text)
                .trim_start_matches(['\r', '\n']);
            merged.push_str(stripped);
            merged.push_str("\r\n");
            exported_any = true;
        }
        let _ = std::fs::remove_file(&tmp_file);
    }

    if !exported_any {
        return Ok(None);
    }

    std::fs::write(&final_path, encode_reg_utf16le(&merged))
        .map_err(|e| format!("No se pudo escribir respaldo .reg: {e}"))?;
    Ok(Some(final_path.to_string_lossy().to_string()))
}

pub fn encode_reg_utf16le(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 + text.len() * 2);
    out.push(0xFF);
    out.push(0xFE);
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

fn decode_reg_bytes(bytes: &[u8]) -> String {
    // reg.exe exports UTF-16LE with BOM (FF FE)
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    String::from_utf8_lossy(bytes).to_string()
}

pub fn restore_reg_backup(reg_path: &str) -> Result<String, String> {
    let p = Path::new(reg_path);
    if !p.is_file() {
        return Err("El archivo .reg de respaldo ya no existe.".to_string());
    }
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
    if !ext.eq_ignore_ascii_case("reg") {
        return Err("Archivo inválido: solo se pueden importar respaldos .reg.".to_string());
    }
    let bdir = backups_dir()
        .canonicalize()
        .map_err(|e| format!("Error verificando carpeta de respaldos: {e}"))?;
    let canon = p
        .canonicalize()
        .map_err(|e| format!("Error verificando archivo de respaldo: {e}"))?;
    if !canon.starts_with(&bdir) {
        return Err("Bloqueado: el archivo .reg está fuera de la carpeta de respaldos de ErasePulse.".to_string());
    }

    let path_str = canon.to_string_lossy().to_string();
    let out = win32::run_command_with_timeout("reg.exe", &["import", &path_str], 20, true)?;
    if out.exit_code == Some(0) {
        Ok("Respaldo de Registro restaurado correctamente.".to_string())
    } else {
        Err(format!(
            "No se pudo importar el respaldo .reg (puede requerir permisos de Administrador para claves HKLM): {}",
            out.stderr.trim()
        ))
    }
}

pub fn delete_filesystem_item(
    path: &str,
    permanent: bool,
    defer_if_locked: bool,
) -> Result<bool, String> {
    if let Some(reason) = is_path_forbidden(path) {
        return Err(reason.to_string());
    }
    let p = Path::new(path);
    let sym_meta = match std::fs::symlink_metadata(p) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(format!("No se pudo inspeccionar '{path}': {e}")),
    };

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x0010;
    #[cfg(windows)]
    let (is_reparse, is_dir_attr) = {
        use std::os::windows::fs::MetadataExt;
        let attrs = sym_meta.file_attributes();
        (
            sym_meta.file_type().is_symlink() || (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0,
            (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0,
        )
    };
    #[cfg(not(windows))]
    let (is_reparse, is_dir_attr) = (sym_meta.file_type().is_symlink(), sym_meta.is_dir());

    if is_reparse {
        if let Ok(resolved) = std::fs::canonicalize(p) {
            if let Some(reason) = is_path_forbidden(&resolved.to_string_lossy()) {
                return Err(reason.to_string());
            }
        }
        // Only remove the link/junction itself, never recurse into its target
        let unlink_res = if is_dir_attr {
            std::fs::remove_dir(p)
        } else {
            std::fs::remove_file(p)
        };
        return match unlink_res {
            Ok(()) => Ok(false),
            Err(err) => {
                if defer_if_locked {
                    win32::schedule_delete_on_reboot(path)?;
                    Ok(true)
                } else {
                    Err(format!("No se pudo eliminar enlace '{path}': {err}"))
                }
            }
        };
    }

    let op_res = if permanent {
        if is_dir_attr {
            std::fs::remove_dir_all(p).map_err(|e| e.to_string())
        } else {
            std::fs::remove_file(p).map_err(|e| e.to_string())
        }
    } else {
        trash::delete(p).map_err(|e| e.to_string())
    };

    match op_res {
        Ok(()) => Ok(false), // deleted now, not deferred
        Err(err) => {
            if defer_if_locked {
                win32::schedule_delete_on_reboot(path)?;
                Ok(true) // deferred until reboot
            } else {
                Err(format!("No se pudo eliminar '{path}': {err}"))
            }
        }
    }
}

pub fn delete_registry_item(full_spec: &str) -> Result<(), String> {
    if let Some(reason) = is_registry_key_forbidden(full_spec) {
        return Err(reason.to_string());
    }
    if let Some((key_part, value_name)) = full_spec.split_once("::") {
        let (hive, sub) = parse_reg_hive(key_part)
            .ok_or_else(|| format!("Hive de registro no soportado: {key_part}"))?;
        let key = hive
            .open_subkey_with_flags(&sub, KEY_WRITE)
            .map_err(|e| format!("No se pudo abrir '{key_part}' para escritura: {e}"))?;
        key.delete_value(value_name)
            .map_err(|e| format!("No se pudo eliminar valor '{value_name}': {e}"))?;
        return Ok(());
    }

    let (hive, sub) = parse_reg_hive(full_spec)
        .ok_or_else(|| format!("Hive de registro no soportado: {full_spec}"))?;
    hive.delete_subkey_all(&sub)
        .map_err(|e| format!("No se pudo eliminar clave '{full_spec}': {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AppSource;

    fn mock_app(id: &str, name: &str, publisher: &str) -> InstalledApp {
        InstalledApp {
            id: id.to_string(),
            name: name.to_string(),
            publisher: publisher.to_string(),
            version: "1.0".to_string(),
            install_date: None,
            install_location: None,
            uninstall_string: None,
            quiet_uninstall_string: None,
            display_icon: None,
            registry_key: None,
            package_full_name: None,
            estimated_size_kb: None,
            actual_size_bytes: None,
            source: AppSource::Win32,
            is_system_component: false,
            protection_reason: None,
            is_broken: false,
            icon_data_url: None,
            running_pids: vec![],
        }
    }

    #[test]
    fn safety_vault_blocks_critical_paths() {
        assert!(is_path_forbidden("C:\\").is_some());
        assert!(is_path_forbidden("C:\\Windows").is_some());
        assert!(is_path_forbidden("C:\\Windows\\System32").is_some());
        assert!(is_path_forbidden("C:\\Program Files").is_some());
        assert!(is_path_forbidden("C:\\Program Files (x86)").is_some());
        assert!(is_path_forbidden("C:\\ProgramData").is_some());
        assert!(is_path_forbidden("C:\\Users").is_some());
        assert!(is_path_forbidden("\\\\server\\share\\folder").is_some());
        assert!(is_path_forbidden("C:\\Program Files\\Common").is_some());
        assert!(is_path_forbidden("C:\\ProgramData\\ErasePulse").is_some());
        assert!(is_path_forbidden("C:\\ProgramData\\TunigPulse").is_some());
    }

    #[test]
    fn safety_vault_allows_legitimate_app_paths() {
        assert!(is_path_forbidden("C:\\Program Files\\VideoLAN\\VLC").is_none());
        assert!(is_path_forbidden("D:\\Apps\\OBS Studio").is_none());
        assert!(is_path_forbidden("C:\\Users\\patom\\AppData\\Roaming\\Discord").is_none());
    }

    #[test]
    fn safety_vault_blocks_critical_registry_keys() {
        assert!(is_registry_key_forbidden("HKLM\\SOFTWARE").is_some());
        assert!(is_registry_key_forbidden("HKCU\\Software").is_some());
        assert!(is_registry_key_forbidden("HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall").is_some());
        assert!(is_registry_key_forbidden("HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run").is_some());
        assert!(is_registry_key_forbidden("HKLM\\SOFTWARE\\Shared").is_some());
        assert!(is_registry_key_forbidden("HKLM\\SYSTEM\\CurrentControlSet\\Services").is_some());
    }

    #[test]
    fn safety_vault_allows_specific_app_registry_keys() {
        assert!(is_registry_key_forbidden("HKCU\\Software\\Discord").is_none());
        assert!(is_registry_key_forbidden("HKLM\\SOFTWARE\\VideoLAN\\VLC").is_none());
        assert!(is_registry_key_forbidden("HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run::MyOldApp").is_none());
    }

    #[test]
    fn sibling_publisher_guard_detects_other_products() {
        let apps = vec![
            mock_app("1", "Adobe Photoshop 2026", "Adobe Inc."),
            mock_app("2", "Adobe Premiere Pro", "Adobe Systems Incorporated"),
            mock_app("3", "VLC media player", "VideoLAN"),
        ];
        let siblings = find_sibling_apps("1", "Adobe Inc.", &apps);
        assert_eq!(siblings, vec!["Adobe Premiere Pro".to_string()]);
        let none = find_sibling_apps("3", "VideoLAN", &apps);
        assert!(none.is_empty());
    }

    #[test]
    fn generic_tokens_are_rejected() {
        assert!(is_generic_token("go"));
        assert!(is_generic_token("app"));
        assert!(is_generic_token("Common"));
        assert!(is_generic_token("Microsoft"));
        assert!(is_generic_token("1234"));
        assert!(!is_generic_token("obsidian"));
        assert!(!is_generic_token("qbittorrent"));
    }

    #[test]
    fn runtime_and_driver_protection_triggers() {
        let (prot1, _) = classify_protection("Microsoft Visual C++ 2015-2022 Redistributable (x64)", "Microsoft Corporation", false);
        assert!(prot1);
        let (prot2, _) = classify_protection("NVIDIA Graphics Driver 566.36", "NVIDIA Corporation", false);
        assert!(prot2);
        let (prot3, _) = classify_protection("TunigPulse", "Patoma89", false);
        assert!(prot3);
        let (prot4, _) = classify_protection("7-Zip 24.08 (x64)", "Igor Pavlov", false);
        assert!(!prot4);
    }

    #[test]
    fn delete_filesystem_item_in_tempdir_permanent_works_and_blocks_system() {
        assert!(delete_filesystem_item("C:\\Windows\\System32", false, false).is_err());
        let tmp = std::env::temp_dir().join("erasepulse_unit_test_dir_9981");
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("dummy.txt"), b"ok").unwrap();
        let deferred = delete_filesystem_item(&tmp.to_string_lossy(), true, false).unwrap();
        assert!(!deferred);
        assert!(!tmp.exists());
    }

    #[test]
    fn reg_utf16le_roundtrip_preserves_spanish_accents() {
        let sample = "Windows Registry Editor Version 5.00\r\n\r\n[HKCU\\Software\\Configuración]\r\n\"Menú\"=\"Español ñáéíóú\"\r\n";
        let bytes = encode_reg_utf16le(sample);
        assert_eq!(&bytes[0..2], &[0xFF, 0xFE]);
        let decoded = decode_reg_bytes(&bytes);
        assert_eq!(decoded, sample);
    }

    #[test]
    fn safety_vault_blocks_parent_dir_and_extended_prefixes() {
        assert!(is_path_forbidden("C:\\Program Files\\App\\..\\..\\Windows").is_some());
        assert!(is_path_forbidden("\\\\?\\C:\\Windows").is_some());
        assert!(is_path_forbidden("\\\\?\\C:\\Windows\\System32").is_some());
        assert!(is_path_forbidden("\\\\?\\UNC\\server\\share\\dir").is_some());
    }

    #[test]
    fn safety_vault_blocks_critical_services_and_tasks() {
        assert!(is_service_forbidden("wuauserv").is_some());
        assert!(is_service_forbidden("WinDefend").is_some());
        assert!(is_service_forbidden("-bad").is_some());
        assert!(is_service_forbidden("bad name").is_some());
        assert!(is_service_forbidden("MyOldAppUpdaterSvc").is_none());

        assert!(is_scheduled_task_forbidden("\\Microsoft\\Windows\\UpdateOrchestrator\\Schedule").is_some());
        assert!(is_scheduled_task_forbidden("/F").is_some());
        assert!(is_scheduled_task_forbidden("\\Vendor\\MyOldAppUpdater").is_none());
    }
}
