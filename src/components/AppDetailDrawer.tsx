import {
  AlertTriangle,
  ExternalLink,
  FolderOpen,
  KeyRound,
  Search,
  ShieldAlert,
  Trash2,
  X,
} from "lucide-react";
import {
  appMonogramColor,
  formatBytes,
  getAppEffectiveBytes,
  sourceLabel,
} from "../lib/format";
import { openInExplorer, openInRegedit } from "../lib/tauri";
import type { InstalledApp } from "../types/erase";

interface AppDetailDrawerProps {
  app: InstalledApp | null;
  onClose: () => void;
  onUninstall: (app: InstalledApp, scanOnly: boolean) => void;
}

export function AppDetailDrawer({
  app,
  onClose,
  onUninstall,
}: AppDetailDrawerProps) {
  if (!app) return null;

  const bytes = getAppEffectiveBytes(app);
  const monogram = app.name.trim().slice(0, 2).toUpperCase() || "AP";

  return (
    <div className="w-96 shrink-0 glass-panel rounded-2xl p-5 flex flex-col justify-between gap-4 h-full overflow-y-auto">
      <div className="space-y-4">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-3 min-w-0">
            {app.iconDataUrl ? (
              <img
                src={app.iconDataUrl}
                alt=""
                className="w-11 h-11 rounded-xl bg-white/5 p-1 object-contain border border-white/10 shrink-0"
              />
            ) : (
              <div
                className={`w-11 h-11 rounded-xl bg-gradient-to-br border flex items-center justify-center font-bold text-sm shrink-0 ${appMonogramColor(app.name)}`}
              >
                {monogram}
              </div>
            )}
            <div className="min-w-0">
              <h3 className="text-sm font-bold text-white leading-snug break-words">
                {app.name}
              </h3>
              <p className="text-xs text-zinc-400 truncate mt-0.5">
                {app.publisher}
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-white/8 text-zinc-400 hover:text-white cursor-pointer"
            title="Cerrar detalle"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {app.isSystemComponent && (
          <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 p-3 text-xs text-amber-200 flex items-start gap-2.5">
            <ShieldAlert className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
            <div>
              <strong className="block text-amber-100">
                Componente protegido del sistema
              </strong>
              <span className="text-amber-200/80">
                {app.protectionReason ??
                  "Eliminar este componente puede afectar otros programas o juegos."}
              </span>
            </div>
          </div>
        )}

        {app.isBroken && (
          <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 p-3 text-xs text-rose-200 flex items-start gap-2.5">
            <AlertTriangle className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
            <div>
              <strong className="block text-rose-100">Entrada fantasma</strong>
              <span className="text-rose-200/80">
                Su desinstalador o carpeta ya no existen. Usá{" "}
                <b>Solo buscar sobras</b> para limpiarla de forma segura.
              </span>
            </div>
          </div>
        )}

        <div className="grid grid-cols-2 gap-2 text-xs">
          <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
            <span className="text-zinc-500 block text-[11px]">Origen</span>
            <span className="text-zinc-200 font-semibold">
              {sourceLabel(app.source)}
            </span>
          </div>
          <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
            <span className="text-zinc-500 block text-[11px]">Tamaño real</span>
            <span className="text-zinc-200 font-semibold">
              {formatBytes(bytes)}
            </span>
          </div>
          <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
            <span className="text-zinc-500 block text-[11px]">Versión</span>
            <span className="text-zinc-200 font-semibold truncate block">
              {app.version}
            </span>
          </div>
          <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
            <span className="text-zinc-500 block text-[11px]">Instalada</span>
            <span className="text-zinc-200 font-semibold">
              {app.installDate ?? "—"}
            </span>
          </div>
        </div>

        <div className="space-y-2 text-xs">
          {app.installLocation && (
            <div className="rounded-xl bg-white/[0.02] border border-white/6 p-3 space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-zinc-400 font-medium">
                  Carpeta de instalación
                </span>
                <button
                  onClick={() => void openInExplorer(app.installLocation!)}
                  className="ep-accent-text hover:underline flex items-center gap-1 cursor-pointer text-[11px]"
                >
                  <FolderOpen className="w-3.5 h-3.5" />
                  Abrir
                </button>
              </div>
              <p className="text-[11px] text-zinc-300 font-mono break-all">
                {app.installLocation}
              </p>
            </div>
          )}

          {app.registryKey && (
            <div className="rounded-xl bg-white/[0.02] border border-white/6 p-3 space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-zinc-400 font-medium">Registro</span>
                <button
                  onClick={() => void openInRegedit(app.registryKey!)}
                  className="ep-accent-text hover:underline flex items-center gap-1 cursor-pointer text-[11px]"
                >
                  <KeyRound className="w-3.5 h-3.5" />
                  Regedit
                  <ExternalLink className="w-3 h-3" />
                </button>
              </div>
              <p className="text-[11px] text-zinc-300 font-mono break-all">
                {app.registryKey}
              </p>
            </div>
          )}

          {app.uninstallString && (
            <div className="rounded-xl bg-white/[0.02] border border-white/6 p-3 space-y-1">
              <span className="text-zinc-400 font-medium block">
                Comando oficial
              </span>
              <p className="text-[11px] text-zinc-400 font-mono break-all">
                {app.uninstallString}
              </p>
            </div>
          )}
        </div>
      </div>

      <div className="space-y-2 pt-2 border-t border-white/8">
        <button
          onClick={() => onUninstall(app, false)}
          className="w-full py-2.5 px-4 rounded-xl ep-accent-btn font-semibold text-xs flex items-center justify-center gap-2 shadow-lg hover:opacity-95 transition-opacity cursor-pointer"
        >
          <Trash2 className="w-4 h-4" />
          Desinstalar &amp; limpiar sobras
        </button>
        <button
          onClick={() => onUninstall(app, true)}
          className="w-full py-2 px-4 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 border border-white/10 font-medium text-xs flex items-center justify-center gap-2 transition-colors cursor-pointer"
        >
          <Search className="w-3.5 h-3.5" />
          Solo buscar sobras (sin desinstalador)
        </button>
      </div>
    </div>
  );
}
