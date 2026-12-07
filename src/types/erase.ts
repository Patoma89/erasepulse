export type NavTabId = "apps" | "orphans" | "history" | "settings";

export type AppSource = "win32" | "msi" | "store" | "game";

export interface InstalledApp {
  id: string;
  name: string;
  publisher: string;
  version: string;
  installDate: string | null;
  installLocation: string | null;
  uninstallString: string | null;
  quietUninstallString: string | null;
  displayIcon: string | null;
  registryKey: string | null;
  packageFullName: string | null;
  estimatedSizeKb: number | null;
  actualSizeBytes: number | null;
  source: AppSource;
  isSystemComponent: boolean;
  protectionReason: string | null;
  isBroken: boolean;
  iconDataUrl: string | null;
  runningPids: number[];
}

export interface AppInventoryResponse {
  apps: InstalledApp[];
  isAdmin: boolean;
  totalCount: number;
  scannedAt: string;
  initialTargetPath: string | null;
}

export interface AppSizeEntry {
  id: string;
  sizeBytes: number | null;
  iconDataUrl: string | null;
  runningPids: number[];
}

export interface RunningProcess {
  pid: number;
  name: string;
  exePath: string | null;
}

export interface PreflightResult {
  runningProcesses: RunningProcess[];
  hasQuietUninstaller: boolean;
  supportsRestorePoint: boolean;
  isAdmin: boolean;
}

export interface UninstallRunResult {
  success: boolean;
  exitCode: number | null;
  stillRegistered: boolean;
  message: string;
  elapsedMs: number;
}

export type ResidualKind =
  | "folder"
  | "file"
  | "registryKey"
  | "shortcut"
  | "startup"
  | "scheduledTask"
  | "service";

export type ConfidenceLevel = "safe" | "review" | "blocked";

export interface ResidualItem {
  id: string;
  kind: ResidualKind;
  path: string;
  displayName: string;
  sizeBytes: number;
  confidence: ConfidenceLevel;
  confidenceScore: number;
  reason: string;
  lockedBy: string[];
  selectedByDefault: boolean;
}

export interface ResidualScanResult {
  appId: string;
  appName: string;
  siblingApps: string[];
  items: ResidualItem[];
  safeCount: number;
  reviewCount: number;
  blockedCount: number;
  safeBytes: number;
  reviewBytes: number;
  elapsedMs: number;
}

export interface CleanupItemRequest {
  id: string;
  kind: ResidualKind;
  path: string;
  sizeBytes: number;
}

export interface CleanupRequest {
  appName: string;
  appPublisher: string;
  permanent: boolean;
  deferIfLocked: boolean;
  items: CleanupItemRequest[];
}

export interface CleanupItemOutcome {
  id: string;
  path: string;
  kind: ResidualKind;
  deleted: boolean;
  deferredReboot: boolean;
  freedBytes: number;
  error: string | null;
}

export interface CleanupResult {
  removedCount: number;
  deferredCount: number;
  failedCount: number;
  freedBytes: number;
  backupRegPath: string | null;
  outcomes: CleanupItemOutcome[];
}

export interface OrphanScanResult {
  ghostEntries: ResidualItem[];
  brokenShortcuts: ResidualItem[];
  orphanedFolders: ResidualItem[];
  orphanedServices: ResidualItem[];
  orphanedTasks: ResidualItem[];
  totalSafeBytes: number;
  elapsedMs: number;
}

export interface JournalEntry {
  id: string;
  timestamp: string;
  appName: string;
  publisher: string;
  actionType: string;
  freedBytes: number;
  removedItems: number;
  deferredItems: number;
  deleteMode: string;
  backupRegPath: string | null;
}

export interface JournalSummary {
  entries: JournalEntry[];
  totalFreedBytes: number;
  totalUninstalls: number;
  backupsDir: string;
}

export interface AppSettings {
  deleteMode: "trash" | "permanent";
  autoRestorePoint: boolean;
  showSystemComponents: boolean;
  contextMenuEnabled: boolean;
  skin: string;
}

export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string | null;
  hasUpdate: boolean;
  releaseUrl: string;
  releaseNotes: string | null;
  checkedOk: boolean;
  error: string | null;
}
