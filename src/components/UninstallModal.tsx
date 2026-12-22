import { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  CheckSquare,
  FileWarning,
  Loader2,
  Lock,
  ShieldAlert,
  ShieldCheck,
  Square,
  Trash2,
  X,
} from "lucide-react";
import { formatBytes, kindLabel } from "../lib/format";
import {
  closeAppProcesses,
  createRestorePoint,
  executeCleanup,
  preflightApp,
  runOfficialUninstaller,
  scanAppResiduals,
} from "../lib/tauri";
import type {
  AppSettings,
  CleanupResult,
  ConfidenceLevel,
  InstalledApp,
  PreflightResult,
  ResidualScanResult,
  UninstallRunResult,
} from "../types/erase";

interface UninstallModalProps {
  queue: InstalledApp[];
  allApps: InstalledApp[];
  initialScanOnly: boolean;
  settings: AppSettings;
  onClose: (needsRefresh: boolean) => void;
}

type Step = "preflight" | "running_uninstaller" | "scanning" | "residuals" | "cleaning" | "done";

export function UninstallModal({
  queue,
  allApps,
  initialScanOnly,
  settings,
  onClose,
}: UninstallModalProps) {
  const [queueIndex, setQueueIndex] = useState(0);
  const currentApp = queue[queueIndex];

  const [step, setStep] = useState<Step>("preflight");
  const [preflight, setPreflight] = useState<PreflightResult | null>(null);
  const [loadingPreflight, setLoadingPreflight] = useState(true);
  const [closingProcs, setClosingProcs] = useState(false);

  const [silent, setSilent] = useState(true);
  const [makeRestorePoint, setMakeRestorePoint] = useState(
    settings.autoRestorePoint,
  );
  const [deferLocked, setDeferLocked] = useState(true);

  const [uninstallOutcome, setUninstallOutcome] =
    useState<UninstallRunResult | null>(null);
  const [scanResult, setScanResult] = useState<ResidualScanResult | null>(null);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [cleanupResult, setCleanupResult] = useState<CleanupResult | null>(
    null,
  );
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [didAnyChange, setDidAnyChange] = useState(false);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (
        e.key === "Escape" &&
        step !== "running_uninstaller" &&
        step !== "cleaning"
      ) {
        onClose(didAnyChange);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [step, didAnyChange, onClose]);

  useEffect(() => {
    let active = true;
    setErrorMsg(null);
    setUninstallOutcome(null);
    setScanResult(null);
    setCleanupResult(null);

    if (initialScanOnly) {
      void startResidualScan();
      return () => {
        active = false;
      };
    }

    setStep("preflight");
    setLoadingPreflight(true);
    preflightApp(currentApp)
      .then((res) => {
        if (!active) return;
        setPreflight(res);
        setMakeRestorePoint(settings.autoRestorePoint && res.supportsRestorePoint);
      })
      .catch((err) => {
        if (active) setErrorMsg(String(err));
      })
      .finally(() => {
        if (active) setLoadingPreflight(false);
      });

    return () => {
      active = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [queueIndex, currentApp.id]);

  const handleCloseProcesses = async () => {
    if (!preflight || preflight.runningProcesses.length === 0) return;
    setClosingProcs(true);
    setErrorMsg(null);
    try {
      await closeAppProcesses(preflight.runningProcesses.map((p) => p.pid));
      const updated = await preflightApp(currentApp);
      setPreflight(updated);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setClosingProcs(false);
    }
  };

  const startResidualScan = async () => {
    setStep("scanning");
    setErrorMsg(null);
    try {
      const remaining = allApps.filter((a) => a.id !== currentApp.id);
      const res = await scanAppResiduals(currentApp, remaining);
      setScanResult(res);
      const defaults = new Set(
        res.items
          .filter((i) => i.selectedByDefault && i.confidence !== "blocked")
          .map((i) => i.id),
      );
      setSelectedIds(defaults);
      setStep("residuals");
    } catch (err) {
      setErrorMsg(String(err));
      setStep("preflight");
    }
  };

  const handleRunUninstall = async () => {
    setErrorMsg(null);
    setStep("running_uninstaller");
    try {
      if (makeRestorePoint && preflight?.supportsRestorePoint) {
        try {
          await createRestorePoint(`ErasePulse - ${currentApp.name}`);
        } catch {
          // Do not block uninstall if Windows 24h restore frequency limit applies
        }
      }
      const res = await runOfficialUninstaller(currentApp, silent);
      setUninstallOutcome(res);
      setDidAnyChange(true);
      await startResidualScan();
    } catch (err) {
      setErrorMsg(String(err));
      setStep("preflight");
    }
  };

  const selectedItems = useMemo(() => {
    if (!scanResult) return [];
    return scanResult.items.filter(
      (i) => selectedIds.has(i.id) && i.confidence !== "blocked",
    );
  }, [scanResult, selectedIds]);

  const selectedBytes = useMemo(
    () => selectedItems.reduce((acc, i) => acc + i.sizeBytes, 0),
    [selectedItems],
  );

  const toggleItem = (id: string, confidence: ConfidenceLevel) => {
    if (confidence === "blocked") return;
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const selectAllSafe = () => {
    if (!scanResult) return;
    setSelectedIds(
      new Set(
        scanResult.items
          .filter((i) => i.confidence === "safe")
          .map((i) => i.id),
      ),
    );
  };

  const handleCleanup = async () => {
    if (selectedItems.length === 0) {
      setStep("done");
      setCleanupResult({
        removedCount: 0,
        deferredCount: 0,
        failedCount: 0,
        freedBytes: 0,
        backupRegPath: null,
        outcomes: [],
      });
      return;
    }

    setStep("cleaning");
    setErrorMsg(null);
    try {
      const res = await executeCleanup({
        appName: currentApp.name,
        appPublisher: currentApp.publisher,
        permanent: settings.deleteMode === "permanent",
        deferIfLocked: deferLocked,
        items: selectedItems.map((i) => ({
          id: i.id,
          kind: i.kind,
          path: i.path,
          sizeBytes: i.sizeBytes,
        })),
      });
      setCleanupResult(res);
      setDidAnyChange(true);
      setStep("done");
    } catch (err) {
      setErrorMsg(String(err));
      setStep("residuals");
    }
  };

  const hasNextInQueue = queueIndex + 1 < queue.length;

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="w-full max-w-3xl glass-panel rounded-2xl border border-white/15 shadow-2xl overflow-hidden flex flex-col max-h-[90vh]">
        {/* Header */}
        <div className="px-6 py-4 border-b border-white/8 flex items-center justify-between gap-3">
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h2 className="text-base font-bold text-white truncate">
                {currentApp.name}
              </h2>
              {queue.length > 1 && (
                <span className="px-2 py-0.5 rounded-md text-[11px] font-semibold ep-accent-soft border">
                  Lote {queueIndex + 1} de {queue.length}
                </span>
              )}
            </div>
            <p className="text-xs text-zinc-400 truncate mt-0.5">
              {currentApp.publisher} · v{currentApp.version}
            </p>
          </div>
          <button
            onClick={() => onClose(didAnyChange)}
            disabled={step === "running_uninstaller" || step === "cleaning"}
            className="p-1.5 rounded-lg hover:bg-white/8 text-zinc-400 hover:text-white disabled:opacity-40 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="p-6 overflow-y-auto space-y-4">
          {errorMsg && (
            <div className="rounded-xl border border-rose-500/35 bg-rose-500/10 p-3.5 text-xs text-rose-200 flex items-start gap-2.5">
              <AlertTriangle className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
              <span>{errorMsg}</span>
            </div>
          )}

          {/* STEP 1: PREFLIGHT */}
          {step === "preflight" && (
            <div className="space-y-4">
              {currentApp.isSystemComponent && (
                <div className="rounded-xl border border-amber-500/35 bg-amber-500/10 p-3.5 text-xs text-amber-200 flex items-start gap-2.5">
                  <ShieldAlert className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
                  <div>
                    <strong className="block text-amber-100">
                      Cuidado: componente protegido
                    </strong>
                    <span>
                      {currentApp.protectionReason ??
                        "Otras aplicaciones pueden depender de este paquete."}
                    </span>
                  </div>
                </div>
              )}

              {loadingPreflight ? (
                <div className="flex items-center gap-2.5 text-xs text-zinc-400 py-4">
                  <Loader2 className="w-4 h-4 animate-spin ep-accent-text" />
                  Comprobando procesos activos y opciones de desinstalación...
                </div>
              ) : (
                preflight && (
                  <>
                    {preflight.runningProcesses.length > 0 && (
                      <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 p-4 space-y-3">
                        <div className="flex items-center justify-between gap-3">
                          <div className="text-xs">
                            <strong className="text-amber-100 block">
                              La app está abierta ({preflight.runningProcesses.length}{" "}
                              {preflight.runningProcesses.length === 1
                                ? "proceso"
                                : "procesos"}
                              )
                            </strong>
                            <span className="text-amber-200/80">
                              Conviene cerrarla antes para evitar archivos bloqueados.
                            </span>
                          </div>
                          <button
                            onClick={() => void handleCloseProcesses()}
                            disabled={closingProcs}
                            className="px-3 py-1.5 rounded-lg bg-amber-500/20 hover:bg-amber-500/30 border border-amber-400/40 text-amber-100 text-xs font-semibold cursor-pointer shrink-0"
                          >
                            {closingProcs ? "Cerrando..." : "Cerrar procesos"}
                          </button>
                        </div>
                        <div className="flex flex-wrap gap-1.5">
                          {preflight.runningProcesses.map((p) => (
                            <span
                              key={p.pid}
                              className="px-2 py-0.5 rounded bg-black/30 text-[11px] text-amber-200 font-mono"
                            >
                              {p.name} (PID {p.pid})
                            </span>
                          ))}
                        </div>
                      </div>
                    )}

                    <div className="rounded-xl border border-white/8 bg-white/[0.02] p-4 space-y-3">
                      <label className="flex items-center justify-between gap-3 cursor-pointer">
                        <div>
                          <span className="text-xs font-semibold text-white block">
                            Modo silencioso / sin asistente (cuando esté soportado)
                          </span>
                          <span className="text-[11px] text-zinc-400">
                            {preflight.hasQuietUninstaller
                              ? "Esta app soporta desinstalación desatendida automática."
                              : "Si el instalador no soporta modo silencioso, se abrirá su asistente normal."}
                          </span>
                        </div>
                        <input
                          type="checkbox"
                          checked={silent}
                          onChange={(e) => setSilent(e.target.checked)}
                          className="w-4 h-4 accent-rose-500 cursor-pointer"
                        />
                      </label>

                      <div className="border-t border-white/6 pt-3">
                        <label className="flex items-center justify-between gap-3 cursor-pointer">
                          <div>
                            <span className="text-xs font-semibold text-white block">
                              Crear Punto de Restauración de Windows antes
                            </span>
                            <span className="text-[11px] text-zinc-400">
                              {preflight.supportsRestorePoint
                                ? "Seguridad extra de Windows (toma ~10-20s)."
                                : "Requiere ejecutar ErasePulse como Administrador."}
                            </span>
                          </div>
                          <input
                            type="checkbox"
                            disabled={!preflight.supportsRestorePoint}
                            checked={makeRestorePoint}
                            onChange={(e) => setMakeRestorePoint(e.target.checked)}
                            className="w-4 h-4 accent-rose-500 cursor-pointer disabled:opacity-40"
                          />
                        </label>
                      </div>

                      <div className="border-t border-white/6 pt-3 text-[11px] text-zinc-400 flex items-center gap-2">
                        <ShieldCheck className="w-4 h-4 text-emerald-400 shrink-0" />
                        <span>
                          Luego del desinstalador oficial, ErasePulse buscará sobras
                          con respaldo automático <code>.reg</code> y borrado a{" "}
                          <b>
                            {settings.deleteMode === "permanent"
                              ? "Borrado permanente"
                              : "Papelera de Reciclaje"}
                          </b>
                          .
                        </span>
                      </div>
                    </div>
                  </>
                )
              )}
            </div>
          )}

          {/* STEP 1B: RUNNING UNINSTALLER */}
          {step === "running_uninstaller" && (
            <div className="py-10 text-center space-y-3">
              <Loader2 className="w-8 h-8 animate-spin ep-accent-text mx-auto" />
              <p className="text-sm font-semibold text-white">
                Ejecutando el desinstalador oficial de {currentApp.name}...
              </p>
              <p className="text-xs text-zinc-400 max-w-md mx-auto">
                Si apareció una ventana del instalador, completala normalmente. En
                cuanto termine, escaneamos todas las sobras automáticamente.
              </p>
            </div>
          )}

          {/* STEP 2A: SCANNING */}
          {step === "scanning" && (
            <div className="py-10 text-center space-y-3">
              <Loader2 className="w-8 h-8 animate-spin ep-accent-text mx-auto" />
              <p className="text-sm font-semibold text-white">
                Escaneando carpetas, Registro, accesos directos y servicios...
              </p>
              <p className="text-xs text-zinc-400">
                Aplicando Sibling Publisher Guard y Safety Vault para no tocar nada compartido.
              </p>
            </div>
          )}

          {/* STEP 2B: RESIDUALS TRAFFIC LIGHT */}
          {step === "residuals" && scanResult && (
            <div className="space-y-4">
              {uninstallOutcome && (
                <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3.5 py-2.5 text-xs text-zinc-300 flex items-center justify-between">
                  <span>{uninstallOutcome.message}</span>
                  <span className="text-zinc-500">
                    {(uninstallOutcome.elapsedMs / 1000).toFixed(1)}s
                  </span>
                </div>
              )}

              {scanResult.siblingApps.length > 0 && (
                <div className="rounded-xl border border-emerald-500/25 bg-emerald-500/10 p-3 text-xs text-emerald-200 flex items-start gap-2.5">
                  <ShieldCheck className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
                  <div>
                    <strong className="text-emerald-100 block">
                      Sibling Publisher Guard activo
                    </strong>
                    <span>
                      Tenés otras apps de {currentApp.publisher} instaladas (
                      {scanResult.siblingApps.slice(0, 3).join(", ")}). Sus carpetas
                      compartidas quedaron protegidas automáticamente.
                    </span>
                  </div>
                </div>
              )}

              {/* Summary Counters */}
              <div className="grid grid-cols-3 gap-2.5 text-xs">
                <div className="rounded-xl border border-emerald-500/25 bg-emerald-500/10 p-3">
                  <span className="text-emerald-300 font-bold block">
                    🟢 Seguro ({scanResult.safeCount})
                  </span>
                  <span className="text-emerald-100/80 text-[11px]">
                    {formatBytes(scanResult.safeBytes)} pre-marcados
                  </span>
                </div>
                <div className="rounded-xl border border-amber-500/25 bg-amber-500/10 p-3">
                  <span className="text-amber-300 font-bold block">
                    🟡 Revisar ({scanResult.reviewCount})
                  </span>
                  <span className="text-amber-100/80 text-[11px]">
                    {formatBytes(scanResult.reviewBytes)} opcionales
                  </span>
                </div>
                <div className="rounded-xl border border-zinc-500/25 bg-white/[0.03] p-3">
                  <span className="text-zinc-300 font-bold block">
                    🔴 Protegido ({scanResult.blockedCount})
                  </span>
                  <span className="text-zinc-400 text-[11px]">
                    Bloqueado por seguridad
                  </span>
                </div>
              </div>

              {scanResult.items.length === 0 ? (
                <div className="rounded-xl border border-emerald-500/25 bg-emerald-500/10 p-6 text-center space-y-1.5">
                  <CheckCircle2 className="w-7 h-7 text-emerald-400 mx-auto" />
                  <p className="text-sm font-semibold text-white">
                    ¡Limpieza impecable!
                  </p>
                  <p className="text-xs text-zinc-300">
                    El desinstalador no dejó archivos ni claves de Registro huérfanas.
                  </p>
                </div>
              ) : (
                <>
                  <div className="flex items-center justify-between text-xs">
                    <button
                      onClick={selectAllSafe}
                      className="ep-accent-text hover:underline cursor-pointer font-medium"
                    >
                      Marcar solo lo seguro (🟢)
                    </button>
                    <label className="flex items-center gap-2 text-zinc-300 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={deferLocked}
                        onChange={(e) => setDeferLocked(e.target.checked)}
                        className="accent-rose-500"
                      />
                      Si un archivo está bloqueado, borrarlo al reiniciar
                    </label>
                  </div>

                  <div className="rounded-xl border border-white/8 bg-black/25 divide-y divide-white/6 max-h-72 overflow-y-auto">
                    {scanResult.items.map((item) => {
                      const isBlocked = item.confidence === "blocked";
                      const isChecked = selectedIds.has(item.id) && !isBlocked;
                      const badge =
                        item.confidence === "safe"
                          ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/25"
                          : item.confidence === "review"
                          ? "bg-amber-500/15 text-amber-300 border-amber-500/25"
                          : "bg-rose-500/15 text-rose-300 border-rose-500/25";

                      return (
                        <div
                          key={item.id}
                          onClick={() => toggleItem(item.id, item.confidence)}
                          className={`p-3 flex items-start gap-3 transition-colors ${
                            isBlocked
                              ? "opacity-55 cursor-not-allowed"
                              : "hover:bg-white/[0.04] cursor-pointer"
                          }`}
                        >
                          <div className="pt-0.5 shrink-0">
                            {isBlocked ? (
                              <Lock className="w-4 h-4 text-rose-400" />
                            ) : isChecked ? (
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
                                  {kindLabel(item.kind)}
                                </span>
                                <span className="text-xs font-semibold text-white truncate">
                                  {item.displayName}
                                </span>
                              </div>
                              <span className="text-[11px] font-semibold text-zinc-300 tabular-nums shrink-0">
                                {item.sizeBytes > 0
                                  ? formatBytes(item.sizeBytes)
                                  : "Reg / Config"}
                              </span>
                            </div>
                            <p className="text-[11px] text-zinc-400 font-mono break-all">
                              {item.path}
                            </p>
                            <p className="text-[11px] text-zinc-300">
                              {item.reason}
                            </p>
                            {item.lockedBy.length > 0 && (
                              <p className="text-[11px] text-amber-300 flex items-center gap-1">
                                <FileWarning className="w-3.5 h-3.5 shrink-0" />
                                En uso por: {item.lockedBy.join(", ")}
                              </p>
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </>
              )}
            </div>
          )}

          {/* STEP 3A: CLEANING */}
          {step === "cleaning" && (
            <div className="py-10 text-center space-y-3">
              <Loader2 className="w-8 h-8 animate-spin ep-accent-text mx-auto" />
              <p className="text-sm font-semibold text-white">
                Respaldando Registro y limpiando restos seleccionados...
              </p>
            </div>
          )}

          {/* STEP 3B: DONE */}
          {step === "done" && cleanupResult && (
            <div className="space-y-4">
              <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 p-5 text-center space-y-2">
                <CheckCircle2 className="w-9 h-9 text-emerald-400 mx-auto" />
                <h3 className="text-base font-bold text-white">
                  ¡Proceso completado!
                </h3>
                <p className="text-xs text-zinc-200">
                  Se limpiaron <b>{cleanupResult.removedCount}</b> elementos y se
                  recuperaron{" "}
                  <b className="text-emerald-300">
                    {cleanupResult.freedBytes > 0
                      ? formatBytes(cleanupResult.freedBytes)
                      : "0 MB"}
                  </b>
                  .
                </p>
                {cleanupResult.deferredCount > 0 && (
                  <p className="text-xs text-amber-200">
                    {cleanupResult.deferredCount} elementos bloqueados quedaron
                    programados para borrarse al reiniciar Windows.
                  </p>
                )}
              </div>

              {cleanupResult.backupRegPath && (
                <div className="rounded-xl border border-white/10 bg-white/[0.03] p-3 text-xs text-zinc-300">
                  <strong className="text-white block">
                    Respaldo automático del Registro guardado:
                  </strong>
                  <span className="font-mono text-[11px] text-zinc-400 break-all">
                    {cleanupResult.backupRegPath}
                  </span>
                </div>
              )}

              {cleanupResult.failedCount > 0 && (
                <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 p-3 text-xs text-amber-200 space-y-1">
                  <strong>
                    {cleanupResult.failedCount} elementos no se pudieron eliminar:
                  </strong>
                  {cleanupResult.outcomes
                    .filter((o) => o.error)
                    .slice(0, 4)
                    .map((o) => (
                      <div key={o.id} className="text-[11px] font-mono">
                        • {o.path}: {o.error}
                      </div>
                    ))}
                </div>
              )}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="px-6 py-4 border-t border-white/8 flex items-center justify-between gap-3 bg-black/20">
          {step === "preflight" && (
            <>
              <button
                onClick={() => void startResidualScan()}
                className="text-xs text-zinc-400 hover:text-zinc-200 underline cursor-pointer"
              >
                Omitir desinstalador y solo buscar sobras
              </button>
              <div className="flex items-center gap-2">
                <button
                  onClick={() => onClose(didAnyChange)}
                  className="px-4 py-2 rounded-xl bg-white/6 hover:bg-white/12 text-xs text-zinc-200 cursor-pointer"
                >
                  Cancelar
                </button>
                <button
                  onClick={() => void handleRunUninstall()}
                  disabled={loadingPreflight}
                  className="px-4 py-2 rounded-xl ep-accent-btn text-xs font-bold flex items-center gap-1.5 cursor-pointer shadow-lg disabled:opacity-50"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                  Desinstalar ahora
                </button>
              </div>
            </>
          )}

          {step === "residuals" && (
            <>
              <button
                onClick={() => onClose(didAnyChange)}
                className="px-4 py-2 rounded-xl bg-white/6 hover:bg-white/12 text-xs text-zinc-200 cursor-pointer"
              >
                Omitir limpieza de sobras
              </button>
              <button
                onClick={() => void handleCleanup()}
                className="px-4 py-2 rounded-xl ep-accent-btn text-xs font-bold flex items-center gap-1.5 cursor-pointer shadow-lg"
              >
                <Trash2 className="w-3.5 h-3.5" />
                {selectedItems.length > 0
                  ? `Limpiar seleccionados (${selectedItems.length}${
                      selectedBytes > 0 ? ` · ${formatBytes(selectedBytes)}` : ""
                    })`
                  : "Finalizar"}
              </button>
            </>
          )}

          {step === "done" && (
            <div className="w-full flex justify-end gap-2">
              {hasNextInQueue ? (
                <button
                  onClick={() => setQueueIndex((idx) => idx + 1)}
                  className="px-4 py-2 rounded-xl ep-accent-btn text-xs font-bold cursor-pointer"
                >
                  Siguiente app del lote ({queueIndex + 2}/{queue.length})
                </button>
              ) : (
                <button
                  onClick={() => onClose(true)}
                  className="px-5 py-2 rounded-xl ep-accent-btn text-xs font-bold cursor-pointer"
                >
                  Listo
                </button>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
