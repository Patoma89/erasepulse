use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppSource {
    Win32,
    Msi,
    Store,
    Game,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub install_date: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_string: Option<String>,
    pub quiet_uninstall_string: Option<String>,
    pub display_icon: Option<String>,
    pub registry_key: Option<String>,
    pub package_full_name: Option<String>,
    pub estimated_size_kb: Option<u64>,
    pub actual_size_bytes: Option<u64>,
    pub source: AppSource,
    pub is_system_component: bool,
    pub protection_reason: Option<String>,
    pub is_broken: bool,
    pub icon_data_url: Option<String>,
    pub running_pids: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInventoryResponse {
    pub apps: Vec<InstalledApp>,
    pub is_admin: bool,
    pub total_count: usize,
    pub scanned_at: String,
    pub initial_target_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSizeEntry {
    pub id: String,
    pub size_bytes: Option<u64>,
    pub icon_data_url: Option<String>,
    pub running_pids: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningProcess {
    pub pid: u32,
    pub name: String,
    pub exe_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreflightResult {
    pub running_processes: Vec<RunningProcess>,
    pub has_quiet_uninstaller: bool,
    pub supports_restore_point: bool,
    pub is_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallRunResult {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub still_registered: bool,
    pub message: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResidualKind {
    Folder,
    File,
    RegistryKey,
    Shortcut,
    Startup,
    ScheduledTask,
    Service,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConfidenceLevel {
    Safe,
    Review,
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResidualItem {
    pub id: String,
    pub kind: ResidualKind,
    pub path: String,
    pub display_name: String,
    pub size_bytes: u64,
    pub confidence: ConfidenceLevel,
    pub confidence_score: u8,
    pub reason: String,
    pub locked_by: Vec<String>,
    pub selected_by_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResidualScanResult {
    pub app_id: String,
    pub app_name: String,
    pub sibling_apps: Vec<String>,
    pub items: Vec<ResidualItem>,
    pub safe_count: usize,
    pub review_count: usize,
    pub blocked_count: usize,
    pub safe_bytes: u64,
    pub review_bytes: u64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupItemRequest {
    pub id: String,
    pub kind: ResidualKind,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupRequest {
    pub app_name: String,
    pub app_publisher: String,
    pub permanent: bool,
    pub defer_if_locked: bool,
    pub items: Vec<CleanupItemRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupItemOutcome {
    pub id: String,
    pub path: String,
    pub kind: ResidualKind,
    pub deleted: bool,
    pub deferred_reboot: bool,
    pub freed_bytes: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupResult {
    pub removed_count: usize,
    pub deferred_count: usize,
    pub failed_count: usize,
    pub freed_bytes: u64,
    pub backup_reg_path: Option<String>,
    pub outcomes: Vec<CleanupItemOutcome>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanScanResult {
    pub ghost_entries: Vec<ResidualItem>,
    pub broken_shortcuts: Vec<ResidualItem>,
    pub orphaned_folders: Vec<ResidualItem>,
    pub orphaned_services: Vec<ResidualItem>,
    pub orphaned_tasks: Vec<ResidualItem>,
    pub total_safe_bytes: u64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalEntry {
    pub id: String,
    pub timestamp: String,
    pub app_name: String,
    pub publisher: String,
    pub action_type: String,
    pub freed_bytes: u64,
    pub removed_items: usize,
    pub deferred_items: usize,
    pub delete_mode: String,
    pub backup_reg_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalSummary {
    pub entries: Vec<JournalEntry>,
    pub total_freed_bytes: u64,
    pub total_uninstalls: usize,
    pub backups_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub delete_mode: String, // "trash" | "permanent"
    pub auto_restore_point: bool,
    pub show_system_components: bool,
    pub context_menu_enabled: bool,
    pub skin: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            delete_mode: "trash".to_string(),
            auto_restore_point: false,
            show_system_components: false,
            context_menu_enabled: false,
            skin: "ember".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub has_update: bool,
    pub release_url: String,
    pub release_notes: Option<String>,
    pub checked_ok: bool,
    pub error: Option<String>,
}
