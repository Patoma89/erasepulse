use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use std::ffi::OsStr;
use std::io::Read;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::ptr::{null, null_mut};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_MORE_DATA, HANDLE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, SelectObject, BITMAP,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};
use windows_sys::Win32::System::RestartManager::{
    RmEndSession, RmGetList, RmRegisterResources, RmStartSession, CCH_RM_SESSION_KEY,
    RM_PROCESS_INFO,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::{ExtractIconExW, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO, SW_SHOWNORMAL};

pub const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub fn from_wide_slice(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end])
}

pub fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            size,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

pub fn relaunch_as_admin() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("No se pudo obtener el ejecutable actual: {e}"))?;
    let exe_str = exe.to_string_lossy().to_string();
    let verb = to_wide("runas");
    let file = to_wide(&exe_str);
    let rc = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if (rc as isize) <= 32 {
        return Err("No se pudo iniciar la elevación a Administrador (UAC cancelado o bloqueado).".to_string());
    }
    Ok(())
}

pub fn shell_open(target: &str, params: Option<&str>) -> Result<(), String> {
    let verb = to_wide("open");
    let file = to_wide(target);
    let parms = params.map(to_wide);
    let parms_ptr = parms.as_ref().map_or(null(), |p| p.as_ptr());
    let rc = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            parms_ptr,
            null(),
            SW_SHOWNORMAL,
        )
    };
    if (rc as isize) <= 32 {
        return Err(format!("No se pudo abrir '{target}' (código Win32: {}).", rc as isize));
    }
    Ok(())
}

pub fn open_url_safe(url: &str) -> Result<(), String> {
    let allowed = [
        "https://github.com/Patoma89/",
        "https://patoma89.github.io/",
    ];
    if !allowed.iter().any(|prefix| url.starts_with(prefix)) {
        return Err("URL externa fuera de la lista blanca oficial de Patoma89.".to_string());
    }
    shell_open(url, None)
}

pub fn open_path_in_explorer(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if !p.exists() {
        return Err("La ruta ya no existe en disco.".to_string());
    }
    if p.is_file() {
        let arg = format!("/select,\"{}\"", path);
        shell_open("explorer.exe", Some(&arg))
    } else {
        shell_open(path, None)
    }
}

pub fn open_regedit_at(key_path: &str) -> Result<(), String> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (regedit_key, _) = hkcu
        .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Applets\\Regedit")
        .map_err(|e| format!("No se pudo preparar Regedit: {e}"))?;
    let existing_last: Option<String> = regedit_key.get_value("LastKey").ok();
    let root_prefix = existing_last
        .as_deref()
        .and_then(|s| s.split('\\').next())
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("HKEY_LOCAL_MACHINE") && !s.eq_ignore_ascii_case("HKEY_CURRENT_USER") && !s.eq_ignore_ascii_case("HKEY_CLASSES_ROOT"))
        .unwrap_or("Computer");
    let normalized = normalize_reg_key_for_regedit(key_path, root_prefix);
    regedit_key
        .set_value("LastKey", &normalized)
        .map_err(|e| format!("No se pudo establecer LastKey: {e}"))?;
    shell_open("regedit.exe", None)
}

fn normalize_reg_key_for_regedit(key: &str, root_prefix: &str) -> String {
    let trimmed = key.trim();
    let expanded = if let Some(rest) = trimmed.strip_prefix("HKLM\\") {
        format!("HKEY_LOCAL_MACHINE\\{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("HKCU\\") {
        format!("HKEY_CURRENT_USER\\{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("HKCR\\") {
        format!("HKEY_CLASSES_ROOT\\{rest}")
    } else {
        trimmed.to_string()
    };
    if expanded.starts_with("Equipo\\") || expanded.starts_with("Computer\\") {
        expanded
    } else {
        let prefix = root_prefix.trim().trim_end_matches('\\');
        let effective = if prefix.is_empty() { "Computer" } else { prefix };
        format!("{effective}\\{expanded}")
    }
}

#[derive(Debug, Clone)]
pub struct CmdOutput {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

pub fn run_command_with_timeout(
    program: &str,
    args: &[&str],
    timeout_secs: u64,
    no_window: bool,
) -> Result<CmdOutput, String> {
    run_command_with_env_and_timeout(program, args, &[], timeout_secs, no_window)
}

pub fn run_command_with_env_and_timeout(
    program: &str,
    args: &[&str],
    envs: &[(&str, &str)],
    timeout_secs: u64,
    no_window: bool,
) -> Result<CmdOutput, String> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in envs {
        cmd.env(k, v);
    }
    if no_window {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("No se pudo ejecutar '{program}': {e}"))?;

    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();

    let (tx_out, rx_out) = mpsc::channel();
    let (tx_err, rx_err) = mpsc::channel();

    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut p) = out_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        let _ = tx_out.send(String::from_utf8_lossy(&buf).to_string());
    });

    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut p) = err_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        let _ = tx_err.send(String::from_utf8_lossy(&buf).to_string());
    });

    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "Tiempo de espera agotado ({timeout_secs}s) ejecutando '{program}'."
                    ));
                }
                thread::sleep(Duration::from_millis(60));
            }
            Err(e) => return Err(format!("Error esperando proceso '{program}': {e}")),
        }
    };

    let stdout = rx_out.recv_timeout(Duration::from_secs(2)).unwrap_or_default();
    let stderr = rx_err.recv_timeout(Duration::from_secs(2)).unwrap_or_default();

    Ok(CmdOutput {
        exit_code: status.and_then(|s| s.code()),
        stdout,
        stderr,
    })
}

pub fn run_powershell_with_timeout(script: &str, timeout_secs: u64) -> Result<CmdOutput, String> {
    run_powershell_with_env_and_timeout(script, &[], timeout_secs)
}

pub fn run_powershell_with_env_and_timeout(
    script: &str,
    envs: &[(&str, &str)],
    timeout_secs: u64,
) -> Result<CmdOutput, String> {
    let wrapped = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8; {script}"
    );
    run_command_with_env_and_timeout(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &wrapped],
        envs,
        timeout_secs,
        true,
    )
}

pub fn get_file_locks(path: &str) -> Vec<String> {
    let target = Path::new(path);
    if !target.exists() {
        return Vec::new();
    }

    let mut candidates: Vec<Vec<u16>> = Vec::new();
    if target.is_file() {
        candidates.push(to_wide(path));
    } else if target.is_dir() {
        for entry in walkdir::WalkDir::new(target)
            .max_depth(3)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if entry.file_type().is_file() {
                if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
                    let lower = ext.to_ascii_lowercase();
                    if matches!(lower.as_str(), "exe" | "dll" | "sys" | "ocx" | "db" | "sqlite") {
                        candidates.push(to_wide(&entry.path().to_string_lossy()));
                        if candidates.len() >= 25 {
                            break;
                        }
                    }
                }
            }
        }
    }

    if candidates.is_empty() {
        return Vec::new();
    }

    unsafe {
        let mut session: u32 = 0;
        let mut session_key = [0u16; (CCH_RM_SESSION_KEY as usize) + 1];
        if RmStartSession(&mut session, 0, session_key.as_mut_ptr()) != 0 {
            return Vec::new();
        }

        let ptrs: Vec<*const u16> = candidates.iter().map(|w| w.as_ptr()).collect();
        let reg_res = RmRegisterResources(
            session,
            ptrs.len() as u32,
            ptrs.as_ptr(),
            0,
            null(),
            0,
            null(),
        );
        if reg_res != 0 {
            RmEndSession(session);
            return Vec::new();
        }

        let mut needed: u32 = 0;
        let mut count: u32 = 0;
        let mut reboot_reasons: u32 = 0;
        let first = RmGetList(
            session,
            &mut needed,
            &mut count,
            null_mut(),
            &mut reboot_reasons,
        );
        let mut names = Vec::new();
        if first == ERROR_MORE_DATA && needed > 0 {
            let mut infos: Vec<RM_PROCESS_INFO> = vec![std::mem::zeroed(); needed as usize];
            count = needed;
            if RmGetList(
                session,
                &mut needed,
                &mut count,
                infos.as_mut_ptr(),
                &mut reboot_reasons,
            ) == 0
            {
                for info in infos.iter().take(count as usize) {
                    let name = from_wide_slice(&info.strAppName);
                    if !name.trim().is_empty() && !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
        }
        RmEndSession(session);
        names
    }
}

pub fn schedule_delete_on_reboot(path: &str) -> Result<(), String> {
    let wide = to_wide(path);
    let ok = unsafe { MoveFileExW(wide.as_ptr(), null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
    if ok == 0 {
        return Err(format!(
            "No se pudo programar eliminación al reiniciar para '{path}'."
        ));
    }
    Ok(())
}

pub fn create_restore_point(description: &str) -> Result<String, String> {
    if !is_elevated() {
        return Err("Se requieren permisos de Administrador para crear un Punto de Restauración.".to_string());
    }
    let clean_desc: String = description
        .chars()
        .filter(|c| !matches!(c, '\r' | '\n' | '\0' | '\'' | '"'))
        .collect();
    let cmd = "Enable-ComputerRestore -Drive \"$env:SystemDrive\" -ErrorAction SilentlyContinue; Checkpoint-Computer -Description $env:EP_RESTORE_DESC -RestorePointType 'APPLICATION_UNINSTALL' -ErrorAction Stop";
    let out = run_powershell_with_env_and_timeout(cmd, &[("EP_RESTORE_DESC", &clean_desc)], 60)?;
    if out.exit_code == Some(0) {
        return Ok(format!("Punto de Restauración '{clean_desc}' creado correctamente."));
    }
    let err = format!("{} {}", out.stderr, out.stdout);
    if err.contains("frequency") || err.contains("1440") || err.contains("minutes") {
        return Ok("Windows omitió crear otro punto porque ya existe uno reciente (límite de 24h de Windows).".to_string());
    }
    Err(format!(
        "No se pudo crear el Punto de Restauración: {}",
        err.trim()
    ))
}

pub fn clean_exe_path_from_spec(spec: &str) -> Option<String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_quotes = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or("").trim()
    } else {
        // Handle "C:\path\app.exe,0" or "C:\path\app.exe /arg"
        let before_comma = trimmed.split(',').next().unwrap_or(trimmed).trim();
        if let Some(idx) = before_comma.to_ascii_lowercase().find(".exe") {
            &before_comma[..idx + 4]
        } else if let Some(idx) = before_comma.to_ascii_lowercase().find(".ico") {
            &before_comma[..idx + 4]
        } else {
            before_comma
        }
    };
    let candidate = without_quotes.trim_matches('"').trim();
    if candidate.is_empty() {
        None
    } else {
        Some(candidate.to_string())
    }
}

pub fn extract_icon_data_url(icon_spec: Option<&str>, install_location: Option<&str>) -> Option<String> {
    let mut target_path = icon_spec.and_then(clean_exe_path_from_spec);
    let mut used_fallback = false;
    if target_path.as_ref().map_or(true, |p| !Path::new(p).exists()) {
        if let Some(loc) = install_location {
            let loc_path = Path::new(loc);
            if loc_path.is_dir() {
                if let Ok(entries) = std::fs::read_dir(loc_path) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.is_file() {
                            if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                                if ext.eq_ignore_ascii_case("exe") {
                                    let name = p
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("")
                                        .to_ascii_lowercase();
                                    if !name.contains("unins") && !name.contains("crash") && !name.contains("update") {
                                        target_path = Some(p.to_string_lossy().to_string());
                                        used_fallback = true;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let path_str = target_path?;
    if !Path::new(&path_str).exists() {
        return None;
    }

    let icon_index: i32 = if used_fallback {
        0
    } else {
        icon_spec
            .and_then(|s| s.rsplit(',').next())
            .and_then(|n| n.trim().parse::<i32>().ok())
            .unwrap_or(0)
    };

    unsafe {
        let wide = to_wide(&path_str);
        let mut large_icon: HICON = null_mut();
        let extracted = ExtractIconExW(wide.as_ptr(), icon_index, &mut large_icon, null_mut(), 1);
        if extracted == 0 || large_icon.is_null() {
            return None;
        }

        let png_bytes = hicon_to_png_bytes(large_icon);
        DestroyIcon(large_icon);
        let bytes = png_bytes?;
        Some(format!("data:image/png;base64,{}", BASE64.encode(bytes)))
    }
}

unsafe fn hicon_to_png_bytes(hicon: HICON) -> Option<Vec<u8>> {
    let mut icon_info: ICONINFO = std::mem::zeroed();
    if GetIconInfo(hicon, &mut icon_info) == 0 {
        return None;
    }

    let hbm = if !icon_info.hbmColor.is_null() {
        icon_info.hbmColor
    } else {
        icon_info.hbmMask
    };
    if hbm.is_null() {
        if !icon_info.hbmColor.is_null() {
            DeleteObject(icon_info.hbmColor as _);
        }
        if !icon_info.hbmMask.is_null() {
            DeleteObject(icon_info.hbmMask as _);
        }
        return None;
    }

    let mut bmp: BITMAP = std::mem::zeroed();
    if GetObjectW(hbm as _, std::mem::size_of::<BITMAP>() as i32, &mut bmp as *mut _ as *mut _) == 0
    {
        if !icon_info.hbmColor.is_null() {
            DeleteObject(icon_info.hbmColor as _);
        }
        if !icon_info.hbmMask.is_null() {
            DeleteObject(icon_info.hbmMask as _);
        }
        return None;
    }

    let width = bmp.bmWidth.max(1).min(128) as u32;
    let height = bmp.bmHeight.max(1).min(128) as u32;

    let hdc = CreateCompatibleDC(null_mut());
    if hdc.is_null() {
        if !icon_info.hbmColor.is_null() {
            DeleteObject(icon_info.hbmColor as _);
        }
        if !icon_info.hbmMask.is_null() {
            DeleteObject(icon_info.hbmMask as _);
        }
        return None;
    }

    let old = SelectObject(hdc, hbm as _);
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = width as i32;
    bmi.bmiHeader.biHeight = -(height as i32); // top-down
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let lines = GetDIBits(
        hdc,
        hbm,
        0,
        height,
        pixels.as_mut_ptr() as *mut _,
        &mut bmi,
        DIB_RGB_COLORS,
    );

    SelectObject(hdc, old);
    DeleteDC(hdc);
    if !icon_info.hbmColor.is_null() {
        DeleteObject(icon_info.hbmColor as _);
    }
    if !icon_info.hbmMask.is_null() {
        DeleteObject(icon_info.hbmMask as _);
    }

    if lines == 0 {
        return None;
    }

    // BGRA -> RGBA and ensure alpha is visible if icon had zero alpha channel
    let any_alpha = pixels.chunks_exact(4).any(|px| px[3] != 0);
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
        if !any_alpha && (px[0] != 0 || px[1] != 0 || px[2] != 0) {
            px[3] = 255;
        }
    }

    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&pixels).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_exe_path_from_spec_parses_common_formats() {
        assert_eq!(
            clean_exe_path_from_spec("\"C:\\Program Files\\App\\app.exe\",0"),
            Some("C:\\Program Files\\App\\app.exe".to_string())
        );
        assert_eq!(
            clean_exe_path_from_spec("C:\\Tools\\demo.exe,2"),
            Some("C:\\Tools\\demo.exe".to_string())
        );
        assert_eq!(
            clean_exe_path_from_spec("C:\\Tools\\demo.exe /silent"),
            Some("C:\\Tools\\demo.exe".to_string())
        );
        assert_eq!(
            clean_exe_path_from_spec("C:\\Tools\\icon.ico,0"),
            Some("C:\\Tools\\icon.ico".to_string())
        );
        assert_eq!(clean_exe_path_from_spec("   "), None);
    }

    #[test]
    fn normalize_reg_key_for_regedit_uses_provided_root_prefix() {
        assert_eq!(
            normalize_reg_key_for_regedit("HKLM\\SOFTWARE\\Demo", "Computer"),
            "Computer\\HKEY_LOCAL_MACHINE\\SOFTWARE\\Demo"
        );
        assert_eq!(
            normalize_reg_key_for_regedit("HKCU\\Software\\Demo", "Equipo"),
            "Equipo\\HKEY_CURRENT_USER\\Software\\Demo"
        );
        assert_eq!(
            normalize_reg_key_for_regedit("Equipo\\HKEY_LOCAL_MACHINE\\SOFTWARE\\Demo", "Computer"),
            "Equipo\\HKEY_LOCAL_MACHINE\\SOFTWARE\\Demo"
        );
    }
}
