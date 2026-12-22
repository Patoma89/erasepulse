use crate::models::{JournalEntry, JournalSummary};
use crate::safety;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static JOURNAL_LOCK: Mutex<()> = Mutex::new(());

fn journal_file_path() -> PathBuf {
    safety::app_data_dir().join("journal.json")
}

pub fn load_journal_from(path: &Path) -> Vec<JournalEntry> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_journal_atomic(path: &Path, entries: &[JournalEntry]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear carpeta de datos: {e}"))?;
    }
    let json = serde_json::to_string_pretty(entries)
        .map_err(|e| format!("Error serializando historial: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json.as_bytes())
        .map_err(|e| format!("Error escribiendo archivo temporal de historial: {e}"))?;
    std::fs::rename(&tmp, path)
        .map_err(|e| format!("Error guardando historial atómicamente: {e}"))?;
    Ok(())
}

pub fn append_entry(entry: JournalEntry) -> Result<(), String> {
    let _guard = JOURNAL_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let path = journal_file_path();
    let mut entries = load_journal_from(&path);
    entries.insert(0, entry);
    if entries.len() > 250 {
        entries.truncate(250);
    }
    save_journal_atomic(&path, &entries)
}

pub fn get_summary() -> JournalSummary {
    let entries = load_journal_from(&journal_file_path());
    let total_freed_bytes = entries.iter().map(|e| e.freed_bytes).sum();
    let total_uninstalls = entries.len();
    JournalSummary {
        entries,
        total_freed_bytes,
        total_uninstalls,
        backups_dir: safety::backups_dir().to_string_lossy().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_atomic_roundtrip_in_tempdir() {
        let dir = std::env::temp_dir().join("erasepulse_journal_test_442");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("journal.json");

        let entry = JournalEntry {
            id: "j_1".to_string(),
            timestamp: "2026-12-06 21:00:00".to_string(),
            app_name: "Demo App".to_string(),
            publisher: "Demo Corp".to_string(),
            action_type: "cleanup".to_string(),
            freed_bytes: 1_048_576,
            removed_items: 4,
            deferred_items: 0,
            delete_mode: "trash".to_string(),
            backup_reg_path: None,
        };

        save_journal_atomic(&file, &[entry.clone()]).unwrap();
        let loaded = load_journal_from(&file);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].app_name, "Demo App");
        assert_eq!(loaded[0].freed_bytes, 1_048_576);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
