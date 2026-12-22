import { useMemo, useState } from "react";
import {
  CheckCircle2,
  CheckSquare,
  FolderX,
  Ghost,
  Link2Off,
  Loader2,
  Radar,
  ServerCrash,
  Square,
  Trash2,
} from "lucide-react";
import { formatBytes, kindLabel } from "../lib/format";
import { executeCleanup, scanOrphanedLeftovers } from "../lib/tauri";
import type {
  AppSettings,
  CleanupResult,
  InstalledApp,
  OrphanScanResult,
  ResidualItem,
} from "../types/erase";

interface OrphansViewProps {
  apps: InstalledApp[];
  settings: AppSettings;
  onAfterCleanup: () => void;
}

type OrphanCategory =
  | "ghosts"
  | "shortcuts"
  | "folders"
  | "services"
  | "tasks";

export function OrphansView({
  apps,
  settings,
  onAfterCleanup,
}: OrphansViewProps) {
  const [scanning, setScanning] = useState(false);
  const [cleaning, setCleaning] = useState(false);
  const [result, setResult] = useState<OrphanScanResult | null>(null);
  const [cleanupOutcome, setCleanupOutcome] = useState<CleanupResult | null>(
    null,
  );
  const [category, setCategory] = useState<OrphanCategory>("ghosts");
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [error, setError] = useState<string | null>(null);

  const runScan = async (preserveOutcome = false) => {
    setScanning(true);
    setError(null);
    if (!preserveOutcome) {
      setCleanupOutcome(null);
    }
    try {
      const res = await scanOrphanedLeftovers(apps);
      setResult(res);
      const defaults = new Set<string>();
      for (const item of [
        ...res.ghostEntries,
        ...res.brokenShortcuts,
        ...res.orphanedFolders,
        ...res.orphanedServices,
        ...res.orphanedTasks,
      ]) {
        if (item.selectedByDefault) defaults.add(item.id);
      }
      setSelectedIds(defaults);
    } catch (err) {
      setError(String(err));
    } finally {
      setScanning(false);
    }
  };

  const allItems = useMemo(() => {
    if (!result) return [];
    return [
      ...result.ghostEntries,
      ...result.brokenShortcuts,
      ...result.orphanedFolders,
      ...result.orphanedServices,
      ...result.orphanedTasks,
    ];
  }, [result]);

  const currentItems: ResidualItem[] = useMemo(() => {
    if (!result) return [];
    switch (category) {
      case "ghosts":
        return result.ghostEntries;
      case "shortcuts":
        return result.brokenShortcuts;
      case "folders":
        return result.orphanedFolders;
      case "services":
        return result.orphanedServices;
      case "tasks":
        return result.orphanedTasks;
    }
  }, [result, category]);

  const selectedList = useMemo(
    () => allItems.filter((i) => selectedIds.has(i.id)),
    [allItems, selectedIds],
  );
  const selectedBytes = useMemo(
    () => selectedList.reduce((acc, i) => acc + i.sizeBytes, 0),
    [selectedList],
  );

  const toggle = (id: string) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const handleCleanup = async () => {
    if (selectedList.length === 0) return;
    setCleaning(true);
    setError(null);
    try {
      const res = await executeCleanup({
        appName: "Cazador de Sobras Huérfanas",
        appPublisher: "ErasePulse",
        permanent: settings.deleteMode === "permanent",
        deferIfLocked: true,
        items: selectedList.map((i) => ({
          id: i.id,
          kind: i.kind,
          path: i.path,
          sizeBytes: i.sizeBytes,
        })),
      });
      setCleanupOutcome(res);
      onAfterCleanup();
      await runScan(true);
    } catch (err) {
      setError(String(err));
    } finally {
      setCleaning(false);
    }
  };

  return (
    <div className="flex-1 min-h-0 flex flex-col gap-4">
      <div className="shrink-0 glass-panel rounded-2xl p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="space-y-1 max-w-2xl">
          <h2 className="text-base font-bold text-white flex items-center gap-2">
            <Radar className="w-5 h-5 ep-accent-text" />
            Cazador de Sobras Huérfanas
          </h2>
          <p className="text-xs text-zinc-400">
            Detecta basura que dejaron programas que desinstalaste hace meses:
            entradas fantasma en Windows, accesos directos muertos, carpetas
            huérfanas en AppData/ProgramData y servicios/tareas cuyo ejecutable
            ya no existe.
          </p>
        </div>
        <button
          onClick={() => void runScan()}
          disabled={scanning || cleaning}
          className="px-4 py-2.5 rounded-xl ep-accent-btn text-xs font-bold flex items-center gap-2 cursor-pointer shadow-lg disabled:opacity-50"
        >
          {scanning ? (
            <Loader2 className="w-4 h-4 animate-spin" />
          ) : (
            <Radar className="w-4 h-4" />
          )}
          {scanning ? "Escaneando PC..." : "Escanear sobras ahora"}
        </button>
      </div>

      {error && (
        <div className="shrink-0 rounded-xl border border-rose-500/35 bg-rose-500/10 p-3.5 text-xs text-rose-200">
          {error}
        </div>
      )}

      {cleanupOutcome && (
        <div className="shrink-0 rounded-xl border border-emerald-500/30 bg-emerald-500/10 p-4 text-xs text-emerald-200 flex items-center gap-2.5">
          <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
          <span>
            Limpieza completada: <b>{cleanupOutcome.removedCount}</b> ítems
            eliminados (
            {cleanupOutcome.freedBytes > 0
              ? formatBytes(cleanupOutcome.freedBytes)
              : "0 MB"}
            ).
          </span>
        </div>
      )}

      {!result && !scanning && (
        <div className="flex-1 min-h-0 glass-panel rounded-2xl p-12 text-center flex flex-col items-center justify-center space-y-2">
          <Radar className="w-10 h-10 text-zinc-500 mx-auto" />
          <p className="text-sm font-semibold text-zinc-200">
            Listo para auditar restos antiguos de Windows
          </p>
          <p className="text-xs text-zinc-500 max-w-md mx-auto">
            Solo se pre-marcan en verde los ítems 100% seguros (accesos muertos,
            entradas fantasma y carpetas vacías). Lo demás queda en amarillo para
            que revises sin riesgo.
          </p>
        </div>
      )}

      {result && (
        <>
          <div className="shrink-0 flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap gap-2">
              {(
                [
                  ["ghosts", `Entradas fantasma (${result.ghostEntries.length})`, Ghost],
                  ["shortcuts", `Accesos rotos (${result.brokenShortcuts.length})`, Link2Off],
                  ["folders", `Carpetas huérfanas (${result.orphanedFolders.length})`, FolderX],
                  ["services", `Servicios (${result.orphanedServices.length})`, ServerCrash],
                  ["tasks", `Tareas prog. (${result.orphanedTasks.length})`, Radar],
                ] as [OrphanCategory, string, React.ComponentType<{ className?: string }>][]
              ).map(([id, label, Icon]) => (
                <button
                  key={id}
                  onClick={() => setCategory(id)}
                  className={`px-3 py-2 rounded-xl border text-xs font-medium flex items-center gap-1.5 cursor-pointer transition-colors ${
                    category === id
                      ? "ep-accent-soft"
                      : "bg-white/[0.03] border-white/8 text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  {label}
                </button>
              ))}
            </div>

            {selectedList.length > 0 && (
              <button
                onClick={() => void handleCleanup()}
                disabled={cleaning}
                className="px-4 py-2 rounded-xl ep-accent-btn text-xs font-bold flex items-center gap-1.5 cursor-pointer shadow-lg"
              >
                <Trash2 className="w-3.5 h-3.5" />
                {cleaning
                  ? "Limpiando..."
                  : `Limpiar ${selectedList.length} seleccionados${
                      selectedBytes > 0 ? ` (${formatBytes(selectedBytes)})` : ""
                    }`}
              </button>
            )}
          </div>

          <div className="flex-1 min-h-0 glass-panel rounded-2xl divide-y divide-white/6 overflow-y-auto">
            {currentItems.length === 0 ? (
              <div className="p-10 text-center text-xs text-zinc-400">
                No se encontraron elementos en esta categoría.
              </div>
            ) : (
              currentItems.map((item) => {
                const checked = selectedIds.has(item.id);
                const badge =
                  item.confidence === "safe"
                    ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/25"
                    : "bg-amber-500/15 text-amber-300 border-amber-500/25";
                return (
                  <div
                    key={item.id}
                    onClick={() => toggle(item.id)}
                    className="ep-virtual-row p-4 flex items-start gap-3 hover:bg-white/[0.035] cursor-pointer transition-colors"
                  >
                    <div className="pt-0.5 shrink-0">
                      {checked ? (
                        <CheckSquare className="w-4 h-4 ep-accent-text" />
                      ) : (
                        <Square className="w-4 h-4 text-zinc-500" />
                      )}
                    </div>
                    <div className="min-w-0 flex-1 space-y-1">
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-2 min-w-0">
                          <span
                            className={`px-1.5 py-0.5 rounded text-[10px] font-semibold border ${badge}`}
                          >
                            {item.confidence === "safe" ? "Seguro" : "Revisar"} ·{" "}
                            {kindLabel(item.kind)}
                          </span>
                          <span className="text-xs font-semibold text-white truncate">
                            {item.displayName}
                          </span>
                        </div>
                        <span className="text-xs font-semibold text-zinc-300 tabular-nums shrink-0">
                          {item.sizeBytes > 0 ? formatBytes(item.sizeBytes) : "—"}
                        </span>
                      </div>
                      <p className="text-[11px] text-zinc-400 font-mono break-all">
                        {item.path}
                      </p>
                      <p className="text-[11px] text-zinc-300">{item.reason}</p>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </>
      )}
    </div>
  );
}
