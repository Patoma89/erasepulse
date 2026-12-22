use crate::models::{AppSource, InstalledApp, PreflightResult, RunningProcess, UninstallRunResult};
use crate::safety;
use crate::win32;
use std::path::Path;
use std::process::Command;
use std::time::Instant;
use sysinfo::{Pid, System};

const PROTECTED_PROCESS_NAMES: &[&str] = &[
    "system",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "winlogon.exe",
    "dwm.exe",
    "explorer.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "ctfmon.exe",
    "taskmgr.exe",
    "erasepulse.exe",
    "msedgewebview2.exe",
];

pub fn preflight_app(app: &InstalledApp) -> PreflightResult {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let loc_norm = app
        .install_location
        .as_deref()
        .map(safety::normalize_path_key)
        .filter(|s| s.len() > 4);
    let icon_exe = app
        .display_icon
        .as_deref()
        .and_then(win32::clean_exe_path_from_spec)
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| s.ends_with(".exe"));

    let mut running = Vec::new();
    for (pid, proc_info) in sys.processes() {
        let pname = proc_info.name().to_string_lossy().to_string();
        if PROTECTED_PROCESS_NAMES.contains(&pname.to_ascii_lowercase().as_str()) {
            continue;
        }
        let exe_opt = proc_info.exe().map(|p| p.to_string_lossy().to_string());
        let matches = exe_opt.as_ref().map_or(false, |exe| {
            let exe_l = exe.to_ascii_lowercase();
            loc_norm
                .as_ref()
                .map_or(false, |loc| exe_l.starts_with(&format!("{loc}\\")) || exe_l == *loc)
                || icon_exe.as_ref().map_or(false, |ie| exe_l == *ie)
        });
        if matches {
            running.push(RunningProcess {
                pid: pid.as_u32(),
                name: pname,
                exe_path: exe_opt,
            });
        }
    }

    let has_quiet = app.quiet_uninstall_string.is_some()
        || app.source == AppSource::Msi
        || app.source == AppSource::Store
        || detect_silent_support(app.uninstall_string.as_deref()).is_some();

    let is_admin = win32::is_elevated();
    PreflightResult {
        running_processes: running,
        has_quiet_uninstaller: has_quiet,
        supports_restore_point: is_admin,
        is_admin,
    }
}

pub fn close_processes(pids: Vec<u32>) -> Result<Vec<u32>, String> {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let mut closed = Vec::new();
    for pid_u32 in pids {
        if let Some(proc_info) = sys.process(Pid::from_u32(pid_u32)) {
            let pname = proc_info.name().to_string_lossy().to_ascii_lowercase();
            if PROTECTED_PROCESS_NAMES.contains(&pname.as_str()) {
                continue;
            }
            if proc_info.kill() {
                closed.push(pid_u32);
            }
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(350));
    Ok(closed)
}

pub fn run_official_uninstaller(
    app: &InstalledApp,
    silent: bool,
) -> Result<UninstallRunResult, String> {
    let start = Instant::now();

    if app.source == AppSource::Store {
        let pkg = app
            .package_full_name
            .as_deref()
            .ok_or_else(|| "Falta el PackageFullName de la app Store.".to_string())?;
        let cmd = "Remove-AppxPackage -Package $env:EP_APPX_PKG -ErrorAction Stop";
        let out = win32::run_powershell_with_env_and_timeout(cmd, &[("EP_APPX_PKG", pkg)], 180)?;
        let ok = out.exit_code == Some(0);
        return Ok(UninstallRunResult {
            success: ok,
            exit_code: out.exit_code,
            still_registered: !ok,
            message: if ok {
                "Paquete de Microsoft Store desinstalado correctamente.".to_string()
            } else {
                format!("Remove-AppxPackage falló: {}", out.stderr.trim())
            },
            elapsed_ms: start.elapsed().as_millis() as u64,
        });
    }

    if app.source == AppSource::Msi {
        if let Some(guid) = extract_msi_guid(app.uninstall_string.as_deref(), app.registry_key.as_deref()) {
            let mut args = vec!["/x".to_string(), guid];
            if silent {
                args.push("/qn".to_string());
                args.push("/norestart".to_string());
            }
            let status = Command::new("msiexec.exe")
                .args(&args)
                .status()
                .map_err(|e| format!("No se pudo lanzar msiexec.exe: {e}"))?;
            let code = status.code();
            let ok = matches!(code, Some(0) | Some(3010));
            let still_reg = app
                .registry_key
                .as_deref()
                .map(safety::reg_key_exists)
                .unwrap_or(false);
            return Ok(UninstallRunResult {
                success: ok || !still_reg,
                exit_code: code,
                still_registered: still_reg,
                message: if code == Some(3010) {
                    "Desinstalador MSI completado (requiere reinicio para finalizar archivos pendientes).".to_string()
                } else if ok || !still_reg {
                    "Desinstalador MSI completado.".to_string()
                } else {
                    format!("El desinstalador MSI finalizó con código {:?}.", code)
                },
                elapsed_ms: start.elapsed().as_millis() as u64,
            });
        }
    }

    let raw_cmd = if silent {
        app.quiet_uninstall_string
            .clone()
            .or_else(|| app.uninstall_string.clone())
    } else {
        app.uninstall_string.clone()
    }
    .ok_or_else(|| "Esta aplicación no tiene un comando de desinstalación válido.".to_string())?;

    let (exe, mut args) = parse_windows_command_line(&raw_cmd)
        .ok_or_else(|| format!("No se pudo interpretar el comando: {raw_cmd}"))?;

    if silent && app.quiet_uninstall_string.is_none() {
        if let Some(extra_flags) = detect_silent_support(Some(&raw_cmd)) {
            for flag in extra_flags {
                if !args.iter().any(|a| a.eq_ignore_ascii_case(flag)) {
                    args.push(flag.to_string());
                }
            }
        }
    }

    let status = Command::new(&exe)
        .args(&args)
        .status()
        .map_err(|e| format!("No se pudo ejecutar '{exe}': {e}"))?;

    let code = status.code();
    let still_reg = app
        .registry_key
        .as_deref()
        .map(safety::reg_key_exists)
        .unwrap_or(false);
    let ok = code == Some(0) || !still_reg;

    Ok(UninstallRunResult {
        success: ok,
        exit_code: code,
        still_registered: still_reg,
        message: if !still_reg {
            "Desinstalador oficial finalizado y entrada principal removida.".to_string()
        } else if code == Some(0) {
            "El desinstalador finalizó con éxito.".to_string()
        } else {
            format!("El desinstalador finalizó con código {:?} (podés continuar al escaneo de sobras).", code)
        },
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

fn detect_silent_support(cmd: Option<&str>) -> Option<Vec<&'static str>> {
    let lower = cmd?.to_ascii_lowercase();
    if lower.contains("unins000.exe") || lower.contains("unins001.exe") || lower.contains("unins00") {
        return Some(vec!["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]);
    }
    if lower.contains("uninstall.exe") && (lower.contains("nsis") || lower.contains("\\")) {
        // Many NSIS uninstallers use /S, but only hint if it's not clearly custom
        return None;
    }
    None
}

fn extract_msi_guid(uninstall: Option<&str>, reg_key: Option<&str>) -> Option<String> {
    for src in [uninstall, reg_key].into_iter().flatten() {
        if let (Some(start), Some(end)) = (src.find('{'), src.find('}')) {
            if end > start + 10 {
                return Some(src[start..=end].to_string());
            }
        }
    }
    None
}

pub fn parse_windows_command_line(cmd: &str) -> Option<(String, Vec<String>)> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(rest) = trimmed.strip_prefix('"') {
        let end_quote = rest.find('"')?;
        let exe = rest[..end_quote].trim().to_string();
        let tail = rest[end_quote + 1..].trim();
        let args = split_args(tail);
        return Some((exe, args));
    }

    // Unquoted path that may contain spaces, e.g. C:\Program Files\App\unins000.exe /SILENT
    let lower = trimmed.to_ascii_lowercase();
    if let Some(idx) = lower.find(".exe") {
        let split_at = idx + 4;
        let candidate_exe = trimmed[..split_at].trim().to_string();
        if Path::new(&candidate_exe).exists() || !candidate_exe.contains(' ') {
            let tail = trimmed[split_at..].trim();
            return Some((candidate_exe, split_args(tail)));
        }
    }

    let mut parts = split_args(trimmed);
    if parts.is_empty() {
        return None;
    }
    let exe = parts.remove(0);
    Some((exe, parts))
}

fn split_args(tail: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in tail.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ' ' | '\t' if !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_windows_command_line_handles_quoted_and_unquoted() {
        let (exe, args) =
            parse_windows_command_line("\"C:\\Program Files\\My App\\uninstall.exe\" /S --force")
                .unwrap();
        assert_eq!(exe, "C:\\Program Files\\My App\\uninstall.exe");
        assert_eq!(args, vec!["/S".to_string(), "--force".to_string()]);

        let (exe2, args2) =
            parse_windows_command_line("C:\\Tools\\unins000.exe /VERYSILENT /NORESTART").unwrap();
        assert_eq!(exe2, "C:\\Tools\\unins000.exe");
        assert_eq!(args2, vec!["/VERYSILENT".to_string(), "/NORESTART".to_string()]);

        let (exe3, args3) =
            parse_windows_command_line("msiexec.exe /x {12345678-1234-1234-1234-1234567890AB}")
                .unwrap();
        assert_eq!(exe3, "msiexec.exe");
        assert_eq!(
            args3,
            vec!["/x".to_string(), "{12345678-1234-1234-1234-1234567890AB}".to_string()]
        );

        assert!(parse_windows_command_line("   ").is_none());
    }

    #[test]
    fn extract_msi_guid_finds_guid_from_uninstall_or_regkey() {
        assert_eq!(
            extract_msi_guid(
                Some("MsiExec.exe /I{ABCDEF12-3456-7890-ABCD-EF1234567890}"),
                None
            ),
            Some("{ABCDEF12-3456-7890-ABCD-EF1234567890}".to_string())
        );
        assert_eq!(
            extract_msi_guid(
                None,
                Some("HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{11111111-2222-3333-4444-555555555555}")
            ),
            Some("{11111111-2222-3333-4444-555555555555}".to_string())
        );
        assert_eq!(extract_msi_guid(Some("uninstall.exe"), None), None);
    }
}
