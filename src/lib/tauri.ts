import { invoke } from "@tauri-apps/api/core";
import type {
  AppInventoryResponse,
  AppSettings,
  AppSizeEntry,
  CleanupRequest,
  CleanupResult,
  InstalledApp,
  JournalSummary,
  OrphanScanResult,
  PreflightResult,
  ResidualScanResult,
  UninstallRunResult,
  UpdateInfo,
} from "../types/erase";

export const getInstalledApps = () =>
  invoke<AppInventoryResponse>("get_installed_apps");

export const hydrateAppDetails = (apps: InstalledApp[]) =>
  invoke<AppSizeEntry[]>("hydrate_app_details", { apps });

export const resolveDroppedTarget = (path: string, apps: InstalledApp[]) =>
  invoke<string | null>("resolve_dropped_target", { path, apps });

export const preflightApp = (app: InstalledApp) =>
  invoke<PreflightResult>("preflight_app", { app });

export const closeAppProcesses = (pids: number[]) =>
  invoke<number[]>("close_app_processes", { pids });

export const runOfficialUninstaller = (app: InstalledApp, silent: boolean) =>
  invoke<UninstallRunResult>("run_official_uninstaller", { app, silent });

export const scanAppResiduals = (
  app: InstalledApp,
  remainingApps: InstalledApp[],
) =>
  invoke<ResidualScanResult>("scan_app_residuals", {
    app,
    remainingApps,
  });

export const executeCleanup = (request: CleanupRequest) =>
  invoke<CleanupResult>("execute_cleanup", { request });

export const scanOrphanedLeftovers = (apps: InstalledApp[]) =>
  invoke<OrphanScanResult>("scan_orphaned_leftovers", { apps });

export const getJournalSummary = () =>
  invoke<JournalSummary>("get_journal_summary");

export const restoreRegistryBackup = (regPath: string) =>
  invoke<string>("restore_registry_backup", { regPath });

export const createRestorePoint = (description: string) =>
  invoke<string>("create_restore_point", { description });

export const getSettings = () => invoke<AppSettings>("get_settings");

export const saveSettings = (newSettings: AppSettings) =>
  invoke<AppSettings>("save_settings", { newSettings });

export const openInExplorer = (path: string) =>
  invoke<void>("open_in_explorer", { path });

export const openInRegedit = (keyPath: string) =>
  invoke<void>("open_in_regedit", { keyPath });

export const openExternalUrl = (url: string) =>
  invoke<void>("open_external_url", { url });

export const relaunchAsAdmin = () => invoke<void>("relaunch_as_admin");

export const checkAppUpdate = () => invoke<UpdateInfo>("check_app_update");
