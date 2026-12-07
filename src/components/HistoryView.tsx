import { useEffect, useState } from "react";
import {
  FolderOpen,
  History,
  RotateCcw,
  ShieldCheck,
  ShieldPlus,
} from "lucide-react";
import { formatBytes } from "../lib/format";
import {
  createRestorePoint,
  getJournalSummary,
  openInExplorer,
  restoreRegistryBackup,
} from "../lib/tauri";
import type { JournalSummary } from "../types/erase";

interface HistoryViewProps {
  isAdmin: boolean;
  refreshTrigger: number;
}

export function HistoryView({ isAdmin, refreshTrigger }: HistoryViewProps) {
  const [summary, setSummary] = useState<JournalSummary | null>(null);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [busyRestorePoint, setBusyRestorePoint] = useState(false);

  const load = async () => {
    try {
      const data = await getJournalSummary();
      setSummary(data);
    } catch (err) {
      setFeedback(String(err));
    }
  };

  useEffect(() => {
    void load();
  }, [refreshTrigger]);

  const handleRestoreReg = async (regPath: string) => {
    setFeedback(null);
    try {
      const msg = await restoreRegistryBackup(regPath);
      setFeedback(msg);
    } catch (err) {
      setFeedback(String(err));
    }
  };

  const handleCreateRestorePoint = async () => {
    setBusyRestorePoint(true);
    setFeedback(null);
    try {
      const msg = await createRestorePoint("ErasePulse - Respaldo Manual");
      setFeedback(msg);
    } catch (err) {
      setFeedback(String(err));
    } finally {
      setBusyRestorePoint(false);
    }
  };

  return (
    <div className="flex-1 min-h-0 flex flex-col gap-4">
      {/* KPIs */}
      <div className="shrink-0 grid grid-cols-1 md:grid-cols-3 gap-4">
        <div className="glass-panel rounded-2xl p-4">
          <span className="text-xs text-zinc-400 block">
            Espacio total recuperado
          </span>
          <strong className="text-2xl font-bold text-emerald-400 mt-1 block">
            {summary && summary.totalFreedBytes > 0
              ? formatBytes(summary.totalFreedBytes)
              : "0 MB"}
          </strong>
        </div>
        <div className="glass-panel rounded-2xl p-4">
          <span className="text-xs text-zinc-400 block">
            Operaciones registradas
          </span>
          <strong className="text-2xl font-bold text-white mt-1 block">
            {summary?.totalUninstalls ?? 0}
          </strong>
        </div>
        <div className="glass-panel rounded-2xl p-4 flex flex-col justify-between gap-2">
          <span className="text-xs text-zinc-400 block">
            Protección del sistema
          </span>
          <div className="flex flex-wrap gap-2">
            <button
              onClick={() => void handleCreateRestorePoint()}
              disabled={!isAdmin || busyRestorePoint}
              className="px-3 py-1.5 rounded-xl bg-white/8 hover:bg-white/14 text-xs font-semibold text-white border border-white/10 flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
              title={
                isAdmin
                  ? "Crear punto de restauración ahora"
                  : "Requiere ejecutar como Administrador"
              }
            >
              <ShieldPlus className="w-3.5 h-3.5 ep-accent-text" />
              {busyRestorePoint ? "Creando..." : "Punto de restauración"}
            </button>
            {summary?.backupsDir && (
              <button
                onClick={() => void openInExplorer(summary.backupsDir)}
                className="px-3 py-1.5 rounded-xl bg-white/6 hover:bg-white/12 text-xs text-zinc-200 border border-white/10 flex items-center gap-1.5 cursor-pointer"
              >
                <FolderOpen className="w-3.5 h-3.5" />
                Carpeta .reg
              </button>
            )}
          </div>
        </div>
      </div>

      {feedback && (
        <div className="shrink-0 rounded-xl border border-white/12 bg-white/[0.04] p-3.5 text-xs text-zinc-200 flex items-center gap-2">
          <ShieldCheck className="w-4 h-4 text-emerald-400 shrink-0" />
          <span>{feedback}</span>
        </div>
      )}

      {/* Journal list */}
      <div className="flex-1 min-h-0 glass-panel rounded-2xl overflow-hidden flex flex-col">
        <div className="shrink-0 px-5 py-3.5 border-b border-white/8 flex items-center gap-2">
          <History className="w-4 h-4 ep-accent-text" />
          <h3 className="text-sm font-bold text-white">
            Historial local (%APPDATA%\ErasePulse\journal.json)
          </h3>
        </div>

        {!summary || summary.entries.length === 0 ? (
          <div className="p-12 text-center text-xs text-zinc-400 flex-1 flex items-center justify-center">
            Todavía no hay desinstalaciones registradas en el historial.
          </div>
        ) : (
          <div className="flex-1 min-h-0 divide-y divide-white/6 overflow-y-auto">
            {summary.entries.map((entry) => (
              <div
                key={entry.id}
                className="px-5 py-3.5 flex flex-wrap items-center justify-between gap-3"
              >
                <div className="space-y-0.5 min-w-0">
                  <div className="flex items-center gap-2">
                    <strong className="text-sm text-white">
                      {entry.appName}
                    </strong>
                    <span className="px-1.5 py-0.5 rounded text-[10px] bg-white/6 text-zinc-300 border border-white/8">
                      {entry.deleteMode === "permanent"
                        ? "Permanente"
                        : "Papelera"}
                    </span>
                  </div>
                  <p className="text-xs text-zinc-400">
                    {entry.timestamp} · {entry.removedItems} ítems limpiados
                    {entry.deferredItems > 0
                      ? ` · ${entry.deferredItems} al reinicio`
                      : ""}
                    {entry.freedBytes > 0
                      ? ` · ${formatBytes(entry.freedBytes)} liberados`
                      : ""}
                  </p>
                </div>

                {entry.backupRegPath && (
                  <button
                    onClick={() => void handleRestoreReg(entry.backupRegPath!)}
                    className="px-3 py-1.5 rounded-xl bg-white/6 hover:bg-emerald-500/20 hover:text-emerald-200 hover:border-emerald-500/30 text-zinc-200 border border-white/10 text-xs font-semibold flex items-center gap-1.5 cursor-pointer transition-colors"
                  >
                    <RotateCcw className="w-3.5 h-3.5" />
                    Restaurar .reg
                  </button>
                )}
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
