import { useCallback, useEffect, useState } from "react";
import { ArrowDownToLine, CheckCircle2, ExternalLink, Loader2, RefreshCw, X } from "lucide-react";
import { checkAppUpdate, openExternalUrl } from "../lib/tauri";
import type { UpdateInfo } from "../types/erase";

interface UpdateModalProps {
  initialInfo: UpdateInfo | null;
  onClose: () => void;
}

export function UpdateModal({ initialInfo, onClose }: UpdateModalProps) {
  const [info, setInfo] = useState<UpdateInfo | null>(initialInfo);
  const [loading, setLoading] = useState(!initialInfo);

  const checkNow = useCallback(async () => {
    setLoading(true);
    try {
      const res = await checkAppUpdate();
      setInfo(res);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (!initialInfo) {
      void checkNow();
    }
  }, [initialInfo, checkNow]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="w-full max-w-md glass-panel rounded-2xl border border-white/15 p-6 space-y-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <ArrowDownToLine className="w-4 h-4 ep-accent-text" />
            <h3 className="text-sm font-bold text-white">
              Actualizaciones de ErasePulse
            </h3>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-white/8 text-zinc-400 hover:text-white cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {loading ? (
          <div className="py-6 flex items-center justify-center gap-2 text-xs text-zinc-300">
            <Loader2 className="w-4 h-4 animate-spin ep-accent-text" />
            Consultando GitHub Releases...
          </div>
        ) : info ? (
          <div className="space-y-3 text-xs">
            <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3.5 space-y-1">
              <div className="flex justify-between">
                <span className="text-zinc-400">Versión instalada</span>
                <span className="font-semibold text-white">
                  v{info.currentVersion}
                </span>
              </div>
              {info.latestVersion && (
                <div className="flex justify-between">
                  <span className="text-zinc-400">Última versión</span>
                  <span className="font-semibold ep-accent-text">
                    v{info.latestVersion}
                  </span>
                </div>
              )}
            </div>

            {info.error ? (
              <p className="text-rose-300">{info.error}</p>
            ) : info.hasUpdate ? (
              <p className="text-emerald-300 font-medium">
                ¡Hay una nueva versión disponible en GitHub Releases!
              </p>
            ) : (
              <p className="text-emerald-300 flex items-center gap-1.5">
                <CheckCircle2 className="w-4 h-4 shrink-0" />
                {info.releaseNotes ?? "Ya tenés la última versión instalada."}
              </p>
            )}

            <div className="flex flex-wrap justify-between items-center gap-2 pt-2">
              <button
                onClick={() => void checkNow()}
                disabled={loading}
                className="px-3 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-300 flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
              >
                <RefreshCw className="w-3.5 h-3.5" />
                Comprobar ahora
              </button>
              <div className="flex items-center gap-2">
                <button
                  onClick={onClose}
                  className="px-4 py-2 rounded-xl bg-white/6 hover:bg-white/12 text-zinc-200 cursor-pointer"
                >
                  Cerrar
                </button>
                <button
                  onClick={() => void openExternalUrl(info.releaseUrl)}
                  className="px-4 py-2 rounded-xl ep-accent-btn font-semibold flex items-center gap-1.5 cursor-pointer"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  Abrir en GitHub
                </button>
              </div>
            </div>
          </div>
        ) : null}
      </div>
    </div>
  );
}
