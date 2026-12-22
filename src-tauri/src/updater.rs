use crate::models::UpdateInfo;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
}

pub async fn check_github_update() -> UpdateInfo {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let fallback_url = "https://github.com/Patoma89/erasepulse/releases/latest".to_string();

    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .user_agent(format!("ErasePulse/{current}"))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return UpdateInfo {
                current_version: current,
                latest_version: None,
                has_update: false,
                release_url: fallback_url,
                release_notes: None,
                checked_ok: false,
                error: Some(format!("Error creando cliente HTTP: {e}")),
            };
        }
    };

    let resp = match client
        .get("https://api.github.com/repos/Patoma89/erasepulse/releases/latest")
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            return UpdateInfo {
                current_version: current,
                latest_version: None,
                has_update: false,
                release_url: fallback_url,
                release_notes: None,
                checked_ok: false,
                error: Some(format!("No se pudo conectar con GitHub: {e}")),
            };
        }
    };

    if resp.status().as_u16() == 404 {
        return UpdateInfo {
            current_version: current.clone(),
            latest_version: Some(current),
            has_update: false,
            release_url: "https://github.com/Patoma89/erasepulse".to_string(),
            release_notes: Some("Todavía no hay releases publicados en GitHub para ErasePulse.".to_string()),
            checked_ok: true,
            error: None,
        };
    }

    if !resp.status().is_success() {
        return UpdateInfo {
            current_version: current,
            latest_version: None,
            has_update: false,
            release_url: fallback_url,
            release_notes: None,
            checked_ok: false,
            error: Some(format!("GitHub respondió con HTTP {}", resp.status())),
        };
    }

    match resp.json::<GithubRelease>().await {
        Ok(rel) => {
            let clean_latest = rel.tag_name.trim().trim_start_matches('v').to_string();
            let has_update = is_newer_version(&clean_latest, &current);
            UpdateInfo {
                current_version: current,
                latest_version: Some(clean_latest),
                has_update,
                release_url: rel.html_url,
                release_notes: rel.body,
                checked_ok: true,
                error: None,
            }
        }
        Err(e) => UpdateInfo {
            current_version: current,
            latest_version: None,
            has_update: false,
            release_url: fallback_url,
            release_notes: None,
            checked_ok: false,
            error: Some(format!("Error leyendo respuesta de GitHub: {e}")),
        },
    }
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> (u64, u64, u64) {
        let parts: Vec<u64> = s
            .split('.')
            .filter_map(|p| p.split('-').next()?.parse::<u64>().ok())
            .collect();
        (
            *parts.first().unwrap_or(&0),
            *parts.get(1).unwrap_or(&0),
            *parts.get(2).unwrap_or(&0),
        )
    };
    parse(latest) > parse(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_newer_version_compares_semver_properly() {
        assert!(is_newer_version("1.0.1", "1.0.0"));
        assert!(is_newer_version("1.1.0", "1.0.9"));
        assert!(is_newer_version("2.0.0", "1.9.9"));
        assert!(!is_newer_version("1.0.0", "1.0.0"));
        assert!(!is_newer_version("0.9.9", "1.0.0"));
        assert!(is_newer_version("1.0.1-beta.1", "1.0.0"));
        assert!(!is_newer_version("1.0.0-rc.1", "1.0.0"));
    }
}
