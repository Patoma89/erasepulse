import { useDeferredValue, useMemo, useState } from "react";
import {
  Activity,
  AlertTriangle,
  ArrowUpDown,
  CheckSquare,
  Search,
  Shield,
  Square,
  Trash2,
  Upload,
} from "lucide-react";
import {
  appMonogramColor,
  formatBytes,
  getAppEffectiveBytes,
  sourceLabel,
} from "../lib/format";
import type { AppSource, InstalledApp } from "../types/erase";
import { AppDetailDrawer } from "./AppDetailDrawer";

interface AppsViewProps {
  apps: InstalledApp[];
  loading: boolean;
  hydrating: boolean;
  showSystemComponents: boolean;
  onToggleSystemComponents: (val: boolean) => void;
  selectedApp: InstalledApp | null;
  onSelectApp: (app: InstalledApp | null) => void;
  onStartUninstall: (queue: InstalledApp[], scanOnly: boolean) => void;
}

type FilterKind = "all" | AppSource | "broken";
type SortKind = "size" | "name" | "date";

const NAME_COLLATOR = new Intl.Collator(undefined, { sensitivity: "base" });

export function AppsView({
  apps,
  loading,
  hydrating,
  showSystemComponents,
  onToggleSystemComponents,
  selectedApp,
  onSelectApp,
  onStartUninstall,
}: AppsViewProps) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<FilterKind>("all");
  const [sortBy, setSortBy] = useState<SortKind>("size");
  const [batchIds, setBatchIds] = useState<Set<string>>(() => new Set());
  const deferredQuery = useDeferredValue(query);

  const visibleBase = useMemo(
    () =>
      apps.filter((a) => showSystemComponents || !a.isSystemComponent),
    [apps, showSystemComponents],
  );

  const counts = useMemo(() => {
    let all = 0;
    let win32 = 0;
    let msi = 0;
    let store = 0;
    let game = 0;
    let broken = 0;
    let hiddenSystem = 0;
    for (const a of apps) {
      if (a.isSystemComponent) {
        hiddenSystem++;
        if (!showSystemComponents) continue;
      }
      all++;
      if (a.source === "win32") win32++;
      else if (a.source === "msi") msi++;
      else if (a.source === "store") store++;
      else if (a.source === "game") game++;
      if (a.isBroken) broken++;
    }
    return { all, win32, msi, store, game, broken, hiddenSystem };
  }, [apps, showSystemComponents]);

  const filteredApps = useMemo(() => {
    const q = deferredQuery.trim().toLowerCase();
    const list = visibleBase.filter((a) => {
      if (filter === "broken" && !a.isBroken) return false;
      if (
        filter !== "all" &&
        filter !== "broken" &&
        a.source !== filter
      ) {
        return false;
      }
      if (!q) return true;
      return (
        a.name.toLowerCase().includes(q) ||
        a.publisher.toLowerCase().includes(q)
      );
    });

    list.sort((a, b) => {
      if (sortBy === "size") {
        return getAppEffectiveBytes(b) - getAppEffectiveBytes(a);
      }
      if (sortBy === "date") {
        return (b.installDate ?? "").localeCompare(a.installDate ?? "");
      }
      return NAME_COLLATOR.compare(a.name, b.name);
    });
    return list;
  }, [visibleBase, filter, deferredQuery, sortBy]);

  const batchApps = useMemo(
    () => apps.filter((a) => batchIds.has(a.id)),
    [apps, batchIds],
  );
  const batchBytes = useMemo(
    () => batchApps.reduce((acc, a) => acc + getAppEffectiveBytes(a), 0),
    [batchApps],
  );

  const toggleBatch = (id: string) => {
    setBatchIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  return (
    <div className="flex-1 min-h-0 flex flex-col gap-4">
      {/* Search + Filters */}
      <div className="shrink-0 glass-panel rounded-2xl p-4 space-y-3">
        <div className="flex flex-wrap items-center gap-3">
          <div className="relative flex-1 min-w-[240px]">
            <Search className="w-4 h-4 text-zinc-500 absolute left-3.5 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Buscar aplicación, juego o editor..."
              className="w-full pl-10 pr-4 py-2 rounded-xl bg-black/30 border border-white/10 text-sm text-white placeholder:text-zinc-500 focus:outline-none focus:border-white/25"
            />
          </div>

          <div className="flex items-center gap-2">
            <ArrowUpDown className="w-3.5 h-3.5 text-zinc-400" />
            <select
              value={sortBy}
              onChange={(e) => setSortBy(e.target.value as SortKind)}
              className="px-3 py-2 rounded-xl bg-black/30 border border-white/10 text-xs text-zinc-200 focus:outline-none cursor-pointer"
            >
              <option value="size">Más pesadas primero</option>
              <option value="name">Nombre (A–Z)</option>
              <option value="date">Instaladas recientemente</option>
            </select>
          </div>

          <button
            onClick={() => onToggleSystemComponents(!showSystemComponents)}
            className={`px-3 py-2 rounded-xl border text-xs font-medium flex items-center gap-1.5 transition-colors cursor-pointer ${
              showSystemComponents
                ? "ep-accent-soft"
                : "bg-white/5 border-white/10 text-zinc-400 hover:text-zinc-200"
            }`}
            title="Runtimes C++, .NET, drivers y apps protegidas"
          >
            <Shield className="w-3.5 h-3.5" />
            Componentes sistema ({counts.hiddenSystem})
          </button>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-1.5">
            {(
              [
                ["all", `Todas (${counts.all})`],
                ["win32", `Programas (${counts.win32})`],
                ["msi", `MSI (${counts.msi})`],
                ["store", `Store / AppX (${counts.store})`],
                ["game", `Juegos (${counts.game})`],
                ["broken", `Fantasma (${counts.broken})`],
              ] as [FilterKind, string][]
            ).map(([id, label]) => (
              <button
                key={id}
                onClick={() => setFilter(id)}
                className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-colors cursor-pointer border ${
                  filter === id
                    ? "ep-accent-soft"
                    : "bg-white/[0.03] border-white/6 text-zinc-400 hover:text-zinc-200 hover:bg-white/6"
                }`}
              >
                {label}
              </button>
            ))}
          </div>

          <div className="text-[11px] text-zinc-500 flex items-center gap-1.5">
            <Upload className="w-3.5 h-3.5 ep-accent-text" />
            {hydrating
              ? "Calculando tamaños reales e íconos..."
              : "Tip: arrastrá un .exe o acceso directo acá para desinstalarlo directo"}
          </div>
        </div>
      </div>

      {/* Main Split: List + Detail Drawer */}
      <div className="flex-1 min-h-0 flex items-stretch gap-4">
        <div className="flex-1 min-w-0 min-h-0 glass-panel rounded-2xl overflow-hidden flex flex-col">
          {loading ? (
            <div className="p-6 space-y-3 flex-1 overflow-y-auto">
              {[...Array(7)].map((_, idx) => (
                <div
                  key={idx}
                  className="h-14 rounded-xl bg-white/[0.04] animate-pulse"
                />
              ))}
            </div>
          ) : filteredApps.length === 0 ? (
            <div className="p-12 text-center space-y-2 flex-1 flex flex-col items-center justify-center">
              <p className="text-sm font-semibold text-zinc-200">
                No se encontraron aplicaciones con ese filtro
              </p>
              <p className="text-xs text-zinc-500">
                Probá limpiar el buscador o activar &quot;Componentes sistema&quot;.
              </p>
            </div>
          ) : (
            <div className="divide-y divide-white/6 flex-1 min-h-0 overflow-y-auto">
              {filteredApps.map((app) => {
                const isSelected = selectedApp?.id === app.id;
                const isChecked = batchIds.has(app.id);
                const bytes = getAppEffectiveBytes(app);
                const monogram = app.name.trim().slice(0, 2).toUpperCase() || "AP";

                return (
                  <div
                    key={app.id}
                    onClick={() => onSelectApp(app)}
                    className={`ep-virtual-row flex items-center justify-between gap-3 px-4 py-3 transition-colors cursor-pointer ${
                      isSelected
                        ? "bg-white/[0.07]"
                        : "hover:bg-white/[0.035]"
                    }`}
                  >
                    <div className="flex items-center gap-3 min-w-0 flex-1">
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          toggleBatch(app.id);
                        }}
                        className="text-zinc-500 hover:text-zinc-200 cursor-pointer shrink-0"
                        title="Seleccionar para lote"
                      >
                        {isChecked ? (
                          <CheckSquare className="w-4 h-4 ep-accent-text" />
                        ) : (
                          <Square className="w-4 h-4" />
                        )}
                      </button>

                      {app.iconDataUrl ? (
                        <img
                          src={app.iconDataUrl}
                          alt=""
                          className="w-9 h-9 rounded-xl bg-white/5 p-1 object-contain border border-white/8 shrink-0"
                        />
                      ) : (
                        <div
                          className={`w-9 h-9 rounded-xl bg-gradient-to-br border flex items-center justify-center font-bold text-xs shrink-0 ${appMonogramColor(app.name)}`}
                        >
                          {monogram}
                        </div>
                      )}

                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2 flex-wrap">
                          <span className="text-sm font-semibold text-white truncate max-w-[340px]">
                            {app.name}
                          </span>
                          <span className="px-1.5 py-0.5 rounded text-[10px] font-medium bg-white/6 text-zinc-300 border border-white/8">
                            {sourceLabel(app.source)}
                          </span>
                          {app.runningPids.length > 0 && (
                            <span className="px-1.5 py-0.5 rounded text-[10px] font-semibold bg-amber-500/15 text-amber-300 border border-amber-500/25 flex items-center gap-1">
                              <Activity className="w-2.5 h-2.5" />
                              En ejecución
                            </span>
                          )}
                          {app.isBroken && (
                            <span className="px-1.5 py-0.5 rounded text-[10px] font-semibold bg-rose-500/15 text-rose-300 border border-rose-500/25 flex items-center gap-1">
                              <AlertTriangle className="w-2.5 h-2.5" />
                              Fantasma
                            </span>
                          )}
                          {app.isSystemComponent && (
                            <span className="px-1.5 py-0.5 rounded text-[10px] font-semibold bg-zinc-500/20 text-zinc-300 border border-white/10">
                              Protegido
                            </span>
                          )}
                        </div>
                        <div className="text-xs text-zinc-400 truncate mt-0.5">
                          {app.publisher} · v{app.version}
                          {app.installDate ? ` · ${app.installDate}` : ""}
                        </div>
                      </div>
                    </div>

                    <div className="flex items-center gap-3 shrink-0">
                      <span className="text-xs font-semibold text-zinc-300 w-20 text-right tabular-nums">
                        {formatBytes(bytes)}
                      </span>
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          onStartUninstall([app], app.isBroken);
                        }}
                        className="px-3 py-1.5 rounded-xl bg-white/6 hover:bg-rose-500/20 hover:text-rose-200 hover:border-rose-500/35 text-zinc-200 border border-white/10 text-xs font-semibold flex items-center gap-1.5 transition-colors cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                        Desinstalar
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <AppDetailDrawer
          app={selectedApp}
          onClose={() => onSelectApp(null)}
          onUninstall={(app, scanOnly) => onStartUninstall([app], scanOnly)}
        />
      </div>

      {/* Floating Batch Bar */}
      {batchApps.length > 0 && (
        <div className="fixed bottom-5 left-1/2 -translate-x-1/2 z-30 glass-panel rounded-2xl px-5 py-3 flex items-center gap-4 border border-white/15 shadow-2xl">
          <div className="text-xs">
            <strong className="text-white">
              {batchApps.length}{" "}
              {batchApps.length === 1 ? "app seleccionada" : "apps seleccionadas"}
            </strong>
            <span className="text-zinc-400 ml-2">
              (~{formatBytes(batchBytes)})
            </span>
          </div>
          <button
            onClick={() => {
              const q = [...batchApps];
              setBatchIds(new Set());
              onStartUninstall(q, false);
            }}
            className="px-4 py-2 rounded-xl ep-accent-btn text-xs font-bold flex items-center gap-1.5 cursor-pointer shadow-lg"
          >
            <Trash2 className="w-3.5 h-3.5" />
            Desinstalar lote
          </button>
          <button
            onClick={() => setBatchIds(new Set())}
            className="px-3 py-2 rounded-xl bg-white/6 hover:bg-white/12 text-xs text-zinc-300 cursor-pointer"
          >
            Limpiar
          </button>
        </div>
      )}
    </div>
  );
}
