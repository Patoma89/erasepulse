import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  RefreshCw,
  ShieldAlert,
  Upload,
} from "lucide-react";
import { AppsView } from "./components/AppsView";
import { HistoryView } from "./components/HistoryView";
import { OrphansView } from "./components/OrphansView";
import { SettingsView } from "./components/SettingsView";
import { Sidebar } from "./components/Sidebar";
import { UninstallModal } from "./components/UninstallModal";
import { UpdateModal } from "./components/UpdateModal";
import { applySkinToDocument, getInitialSkin, type SkinId } from "./lib/skins";
import {
  checkAppUpdate,
  getInstalledApps,
  getJournalSummary,
  getSettings,
  hydrateAppDetails,
  relaunchAsAdmin,
  resolveDroppedTarget,
  saveSettings,
} from "./lib/tauri";
import type {
  AppSettings,
  InstalledApp,
  NavTabId,
  UpdateInfo,
} from "./types/erase";

const TAB_HEADERS: Record<NavTabId, { title: string; subtitle: string }> = {
  apps: {
    title: "Desinstalador Limpio & Forense",
    subtitle: "Win32, MSI, Microsoft Store y juegos con limpieza segura de sobras",
  },
  orphans: {
    title: "Cazador de Sobras Huérfanas",
    subtitle: "Detectá restos de programas antiguos, entradas fantasma y accesos muertos",
  },
  history: {
    title: "Historial, Espacio Recuperado & Respaldos",
    subtitle: "Trazabilidad local 100% reversible con backups .reg automáticos",
  },
  settings: {
    title: "Ajustes & Preferencias",
    subtitle: "Modo de borrado, integración contextual, skins y Suite Pulse",
  },
};

export function App() {
  const [activeTab, setActiveTab] = useState<NavTabId>("apps");
  const [apps, setApps] = useState<InstalledApp[]>([]);
  const [loading, setLoading] = useState(true);
  const [hydrating, setHydrating] = useState(false);
  const [isAdmin, setIsAdmin] = useState<boolean | null>(null);
  const [scannedAt, setScannedAt] = useState<string>("");
  const [error, setError] = useState<string | null>(null);
  const [dropMessage, setDropMessage] = useState<string | null>(null);
  const [isDragging, setIsDragging] = useState(false);

  const [selectedApp, setSelectedApp] = useState<InstalledApp | null>(null);
  const [uninstallQueue, setUninstallQueue] = useState<{
    queue: InstalledApp[];
    scanOnly: boolean;
  } | null>(null);

  const [totalFreedBytes, setTotalFreedBytes] = useState(0);
  const [historyRefresh, setHistoryRefresh] = useState(0);
  const [settings, setSettings] = useState<AppSettings>(() => ({
    deleteMode: "trash",
    autoRestorePoint: false,
    showSystemComponents: false,
    contextMenuEnabled: false,
    skin: getInitialSkin(),
  }));
  const [skinId, setSkinId] = useState<SkinId>(() => getInitialSkin());
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [showUpdateModal, setShowUpdateModal] = useState(false);

  const loadIdRef = useRef(0);
  const appsRef = useRef<InstalledApp[]>(apps);
  appsRef.current = apps;

  useEffect(() => {
    applySkinToDocument(skinId);
  }, [skinId]);

  const refreshJournal = useCallback(async () => {
    try {
      const sum = await getJournalSummary();
      setTotalFreedBytes(sum.totalFreedBytes);
      setHistoryRefresh((n) => n + 1);
    } catch {
      // ignore
    }
  }, []);

  const loadInventory = useCallback(async () => {
    const runId = ++loadIdRef.current;
    setLoading(true);
    setError(null);
    try {
      const inv = await getInstalledApps();
      if (loadIdRef.current !== runId) return;
      setApps(inv.apps);
      setIsAdmin(inv.isAdmin);
      setScannedAt(inv.scannedAt);
      setLoading(false);

      // Handle --target from Windows context menu if present
      if (inv.initialTargetPath) {
        const matchedId = await resolveDroppedTarget(
          inv.initialTargetPath,
          inv.apps,
        );
        if (loadIdRef.current !== runId) return;
        if (matchedId) {
          const found = inv.apps.find((a) => a.id === matchedId);
          if (found) {
            setSelectedApp(found);
            setUninstallQueue({ queue: [found], scanOnly: false });
          }
        } else {
          setDropMessage(
            `El archivo "${inv.initialTargetPath}" no coincide con ninguna aplicación registrada (puede ser portable).`,
          );
        }
      }

      // Progressive background hydration (real disk sizes + native icons) in chunks
      setHydrating(true);
      const chunkSize = 25;
      for (let i = 0; i < inv.apps.length; i += chunkSize) {
        const batch = inv.apps.slice(i, i + chunkSize);
        const entries = await hydrateAppDetails(batch);
        if (loadIdRef.current !== runId) return;
        const byId = new Map(entries.map((e) => [e.id, e]));
        setApps((prev) =>
          prev.map((a) => {
            const hit = byId.get(a.id);
            if (!hit) return a;
            return {
              ...a,
              actualSizeBytes: hit.sizeBytes ?? a.actualSizeBytes,
              iconDataUrl: hit.iconDataUrl ?? a.iconDataUrl,
              runningPids: hit.runningPids,
            };
          }),
        );
      }
    } catch (err) {
      if (loadIdRef.current === runId) {
        setError(String(err));
      }
    } finally {
      if (loadIdRef.current === runId) {
        setLoading(false);
        setHydrating(false);
      }
    }
  }, []);

  useEffect(() => {
    void getSettings()
      .then((cfg) => {
        setSettings(cfg);
        if (cfg.skin) {
          const s = cfg.skin as SkinId;
          setSkinId(s);
          applySkinToDocument(s);
        }
      })
      .catch(() => {});
    void refreshJournal();
    void loadInventory();
    void checkAppUpdate()
      .then((res) => setUpdateInfo(res))
      .catch(() => {});
  }, [loadInventory, refreshJournal]);

  // Tauri v2 native Drag & Drop for .exe / .lnk (registered once using appsRef)
  useEffect(() => {
    let cancelled = false;
    const unlisteners: Array<() => void> = [];

    const register = async () => {
      const [uEnter, uLeave, uDrop] = await Promise.all([
        listen("tauri://drag-enter", () => setIsDragging(true)),
        listen("tauri://drag-leave", () => setIsDragging(false)),
        listen<{ paths: string[] }>("tauri://drag-drop", async (event) => {
          setIsDragging(false);
          const first = event.payload?.paths?.[0];
          if (!first) return;
          setDropMessage(null);
          try {
            const currentApps = appsRef.current;
            const matchedId = await resolveDroppedTarget(first, currentApps);
            if (matchedId) {
              const found = currentApps.find((a) => a.id === matchedId);
              if (found) {
                setActiveTab("apps");
                setSelectedApp(found);
                setUninstallQueue({ queue: [found], scanOnly: false });
                return;
              }
            }
            setDropMessage(
              `No se encontró una app instalada asociada a "${first}" (puede ser un ejecutable portable).`,
            );
          } catch (err) {
            setDropMessage(String(err));
          }
        }),
      ]);

      if (cancelled) {
        uEnter();
        uLeave();
        uDrop();
      } else {
        unlisteners.push(uEnter, uLeave, uDrop);
      }
    };

    void register();

    return () => {
      cancelled = true;
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  const handleChangeSkin = useCallback((id: SkinId) => {
    setSkinId(id);
    applySkinToDocument(id);
    setSettings((prev) => {
      const next = { ...prev, skin: id };
      void saveSettings(next).catch(() => {});
      return next;
    });
  }, []);

  const handleToggleSystem = useCallback((val: boolean) => {
    setSettings((prev) => {
      const next = { ...prev, showSystemComponents: val };
      void saveSettings(next).catch(() => {});
      return next;
    });
  }, []);

  const header = TAB_HEADERS[activeTab];

  return (
    <div className="h-screen overflow-hidden flex ep-app-bg bg-tech-grid text-zinc-100">
      <Sidebar
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        totalFreedBytes={totalFreedBytes}
        isAdmin={isAdmin}
        skinId={skinId}
        onChangeSkin={handleChangeSkin}
        onOpenUpdates={() => setShowUpdateModal(true)}
        availableUpdateVersion={
          updateInfo?.hasUpdate ? updateInfo.latestVersion : null
        }
        appCount={apps.length}
        appVersion={updateInfo?.currentVersion ?? "1.0.1"}
      />

      <main className="flex-1 min-w-0 min-h-0 p-6 flex flex-col gap-4 overflow-hidden">
        {/* Top Header */}
        <header className="shrink-0 flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="text-xl font-bold text-white tracking-tight">
              {header.title}
            </h1>
            <p className="text-xs text-zinc-400 mt-0.5">
              {header.subtitle}
              {scannedAt && activeTab === "apps"
                ? ` · Escaneado ${scannedAt}`
                : ""}
            </p>
          </div>

          <div className="flex items-center gap-2.5">
            {isAdmin === false && (
              <button
                onClick={() => void relaunchAsAdmin()}
                className="px-3.5 py-2 rounded-xl bg-amber-500/15 hover:bg-amber-500/25 border border-amber-500/35 text-amber-200 text-xs font-semibold flex items-center gap-1.5 cursor-pointer transition-colors"
              >
                <ShieldAlert className="w-3.5 h-3.5 text-amber-400" />
                Reiniciar como Admin
              </button>
            )}

            <button
              onClick={() => void loadInventory()}
              disabled={loading}
              className="px-3.5 py-2 rounded-xl bg-white/6 hover:bg-white/12 border border-white/10 text-xs font-semibold text-zinc-200 flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`}
              />
              Actualizar lista
            </button>
          </div>
        </header>

        {error && (
          <div className="shrink-0 rounded-xl border border-rose-500/30 bg-rose-500/10 p-4 text-xs text-rose-200">
            Error cargando inventario: {error}
          </div>
        )}

        {dropMessage && (
          <div className="shrink-0 rounded-xl border border-amber-500/30 bg-amber-500/10 px-4 py-3 text-xs text-amber-200 flex items-center justify-between gap-3">
            <span>{dropMessage}</span>
            <button
              onClick={() => setDropMessage(null)}
              className="text-amber-300 hover:text-white underline cursor-pointer shrink-0"
            >
              Ocultar
            </button>
          </div>
        )}

        {activeTab === "apps" && (
          <AppsView
            apps={apps}
            loading={loading}
            hydrating={hydrating}
            showSystemComponents={settings.showSystemComponents}
            onToggleSystemComponents={handleToggleSystem}
            selectedApp={selectedApp}
            onSelectApp={setSelectedApp}
            onStartUninstall={(queue, scanOnly) =>
              setUninstallQueue({ queue, scanOnly })
            }
          />
        )}

        {activeTab === "orphans" && (
          <OrphansView
            apps={apps}
            settings={settings}
            onAfterCleanup={() => {
              void refreshJournal();
              void loadInventory();
            }}
          />
        )}

        {activeTab === "history" && (
          <HistoryView
            isAdmin={isAdmin ?? false}
            refreshTrigger={historyRefresh}
          />
        )}

        {activeTab === "settings" && (
          <div className="flex-1 min-h-0 overflow-y-auto pr-1">
            <SettingsView
              settings={settings}
              skinId={skinId}
              onChangeSkin={handleChangeSkin}
              onSettingsUpdated={setSettings}
            />
          </div>
        )}
      </main>

      {/* Drag & Drop Overlay */}
      {isDragging && (
        <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-6 pointer-events-none">
          <div className="glass-panel rounded-3xl border-2 border-dashed border-rose-400/60 p-10 text-center space-y-3 max-w-md">
            <Upload className="w-10 h-10 ep-accent-text mx-auto" />
            <p className="text-base font-bold text-white">
              Soltá el .exe o acceso directo acá
            </p>
            <p className="text-xs text-zinc-300">
              ErasePulse detectará automáticamente a qué aplicación pertenece para
              desinstalarla sin dejar basura.
            </p>
          </div>
        </div>
      )}

      {uninstallQueue && uninstallQueue.queue.length > 0 && (
        <UninstallModal
          queue={uninstallQueue.queue}
          allApps={apps}
          initialScanOnly={uninstallQueue.scanOnly}
          settings={settings}
          onClose={(needsRefresh) => {
            setUninstallQueue(null);
            if (needsRefresh) {
              setSelectedApp(null);
              void refreshJournal();
              void loadInventory();
            }
          }}
        />
      )}

      {showUpdateModal && (
        <UpdateModal
          initialInfo={updateInfo}
          onClose={() => setShowUpdateModal(false)}
        />
      )}
    </div>
  );
}

export default App;
