import {
  ArrowDownToLine,
  Eraser,
  History,
  Package,
  Palette,
  Radar,
  Settings,
} from "lucide-react";
import { formatBytes } from "../lib/format";
import { getSkinById, SKINS, type SkinId } from "../lib/skins";
import type { NavTabId } from "../types/erase";

interface SidebarProps {
  activeTab: NavTabId;
  onSelectTab: (tab: NavTabId) => void;
  totalFreedBytes: number;
  isAdmin: boolean | null;
  skinId: SkinId;
  onChangeSkin: (id: SkinId) => void;
  onOpenUpdates: () => void;
  availableUpdateVersion?: string | null;
  appCount: number;
  appVersion: string;
}

const NAV_ITEMS: {
  id: NavTabId;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
}[] = [
  { id: "apps", label: "Aplicaciones", icon: Package },
  { id: "orphans", label: "Cazador de Sobras", icon: Radar },
  { id: "history", label: "Historial & Respaldos", icon: History },
  { id: "settings", label: "Ajustes", icon: Settings },
];

export function Sidebar({
  activeTab,
  onSelectTab,
  totalFreedBytes,
  isAdmin,
  skinId,
  onChangeSkin,
  onOpenUpdates,
  availableUpdateVersion,
  appCount,
  appVersion,
}: SidebarProps) {
  const currentSkin = getSkinById(skinId);

  return (
    <aside className="w-64 h-full overflow-y-auto shrink-0 border-r border-white/8 ep-sidebar-bg backdrop-blur-xl flex flex-col justify-between p-4 select-none">
      <div>
        {/* Brand */}
        <div className="flex items-center gap-3 px-2 py-2.5 mb-5">
          <div className="w-9 h-9 rounded-xl ep-logo-grad flex items-center justify-center shadow-lg">
            <Eraser className="w-5 h-5 text-white" />
          </div>
          <div className="min-w-0">
            <div className="font-bold text-white tracking-tight leading-none text-base">
              ErasePulse
            </div>
            <div className="text-[11px] text-zinc-400 mt-1 truncate">
              Suite Pulse · Windows x64
            </div>
          </div>
        </div>

        {/* Navigation */}
        <nav className="space-y-1">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isActive = activeTab === item.id;
            return (
              <button
                key={item.id}
                onClick={() => onSelectTab(item.id)}
                className={`w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-sm font-medium transition-all cursor-pointer border ${
                  isActive
                    ? "ep-accent-soft shadow-sm"
                    : "text-zinc-400 hover:text-zinc-100 hover:bg-white/5 border-transparent"
                }`}
              >
                <span className="flex items-center gap-2.5 truncate">
                  <Icon
                    className={`w-4 h-4 shrink-0 ${
                      isActive ? "ep-accent-text" : "text-zinc-500"
                    }`}
                  />
                  <span className="truncate">{item.label}</span>
                </span>
                {item.id === "apps" && appCount > 0 && (
                  <span className="text-[10px] px-1.5 py-0.5 rounded-md bg-white/6 text-zinc-300 font-semibold">
                    {appCount}
                  </span>
                )}
              </button>
            );
          })}
        </nav>
      </div>

      <div className="space-y-2.5 pt-4">
        {/* Skin Switcher */}
        <div className="rounded-xl border border-white/8 bg-white/[0.02] p-3 space-y-2">
          <div className="flex items-center justify-between text-[11px]">
            <span className="text-zinc-400 flex items-center gap-1.5 font-medium">
              <Palette className="w-3.5 h-3.5 ep-accent-text" />
              Skin
            </span>
            <span className="text-zinc-200 font-semibold">{currentSkin.name}</span>
          </div>
          <div className="flex items-center justify-between gap-1.5">
            {SKINS.map((s) => {
              const selected = s.id === skinId;
              return (
                <button
                  key={s.id}
                  onClick={() => onChangeSkin(s.id)}
                  title={s.name}
                  aria-label={`Skin ${s.name}`}
                  className={`flex-1 h-5 rounded-lg border transition-all cursor-pointer flex items-center justify-center ${
                    selected
                      ? "border-white scale-105 shadow-md"
                      : "border-white/10 opacity-75 hover:opacity-100"
                  }`}
                  style={{
                    background: `linear-gradient(135deg, ${s.swatchPrimary}, ${s.swatchSecondary})`,
                  }}
                >
                  {selected && <span className="w-1.5 h-1.5 rounded-full bg-slate-950" />}
                </button>
              );
            })}
          </div>
        </div>

        {/* Space Freed + Admin + Update */}
        <div className="rounded-xl border border-white/8 bg-white/[0.02] p-3 space-y-2">
          <div className="flex items-center justify-between text-xs">
            <span className="text-zinc-400">Espacio recuperado</span>
            <span className="font-bold text-emerald-400">
              {totalFreedBytes > 0 ? formatBytes(totalFreedBytes) : "0 MB"}
            </span>
          </div>
          <div className="flex items-center justify-between text-[11px] text-zinc-500 pt-0.5">
            <span>0% telemetría</span>
            <span className="flex items-center gap-1.5">
              {isAdmin !== null && (
                <span
                  className={`px-1.5 py-0.5 rounded text-[10px] font-semibold ${
                    isAdmin
                      ? "bg-emerald-500/15 text-emerald-300"
                      : "bg-amber-500/15 text-amber-300"
                  }`}
                >
                  {isAdmin ? "Admin" : "Estándar"}
                </span>
              )}
              <span className="ep-accent-text font-semibold">v{appVersion}</span>
            </span>
          </div>
          <button
            onClick={onOpenUpdates}
            className="w-full py-1.5 px-2.5 rounded-lg text-[11px] font-medium flex items-center justify-center gap-1.5 transition-colors cursor-pointer border bg-white/5 hover:bg-white/10 text-zinc-300 border-white/8"
          >
            {availableUpdateVersion && (
              <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse shrink-0" />
            )}
            <ArrowDownToLine className="w-3.5 h-3.5 ep-accent-text shrink-0" />
            {availableUpdateVersion
              ? `¡v${availableUpdateVersion} disponible!`
              : "Buscar actualización"}
          </button>
        </div>
      </div>
    </aside>
  );
}
