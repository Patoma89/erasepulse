import { useState } from "react";
import {
  CheckCircle2,
  ExternalLink,
  Palette,
  Shield,
  Trash2,
} from "lucide-react";
import { SKINS, type SkinId } from "../lib/skins";
import { openExternalUrl, saveSettings } from "../lib/tauri";
import type { AppSettings } from "../types/erase";

interface SettingsViewProps {
  settings: AppSettings;
  skinId: SkinId;
  onChangeSkin: (id: SkinId) => void;
  onSettingsUpdated: (next: AppSettings) => void;
}

export function SettingsView({
  settings,
  skinId,
  onChangeSkin,
  onSettingsUpdated,
}: SettingsViewProps) {
  const [saving, setSaving] = useState(false);
  const [savedMsg, setSavedMsg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const updateField = async (patch: Partial<AppSettings>) => {
    setSaving(true);
    setError(null);
    setSavedMsg(null);
    try {
      const updated = await saveSettings({ ...settings, ...patch });
      onSettingsUpdated(updated);
      setSavedMsg("Ajustes guardados.");
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-4 max-w-3xl">
      {savedMsg && (
        <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 p-3 text-xs text-emerald-200 flex items-center gap-2">
          <CheckCircle2 className="w-4 h-4 text-emerald-400" />
          <span>{savedMsg}</span>
        </div>
      )}
      {error && (
        <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 p-3 text-xs text-rose-200">
          {error}
        </div>
      )}

      {/* Delete Behavior */}
      <div className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex items-center gap-2">
          <Trash2 className="w-4 h-4 ep-accent-text" />
          <h3 className="text-sm font-bold text-white">
            Comportamiento de limpieza
          </h3>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <button
            onClick={() => void updateField({ deleteMode: "trash" })}
            disabled={saving}
            className={`text-left p-4 rounded-xl border transition-colors cursor-pointer ${
              settings.deleteMode === "trash"
                ? "ep-accent-soft"
                : "bg-white/[0.02] border-white/8 hover:bg-white/[0.05]"
            }`}
          >
            <strong className="text-xs font-bold text-white block">
              Papelera de Reciclaje (Recomendado)
            </strong>
            <span className="text-[11px] text-zinc-400 mt-1 block">
              Reversible en 1 clic desde Windows si alguna vez querés recuperar
              un archivo.
            </span>
          </button>

          <button
            onClick={() => void updateField({ deleteMode: "permanent" })}
            disabled={saving}
            className={`text-left p-4 rounded-xl border transition-colors cursor-pointer ${
              settings.deleteMode === "permanent"
                ? "ep-accent-soft"
                : "bg-white/[0.02] border-white/8 hover:bg-white/[0.05]"
            }`}
          >
            <strong className="text-xs font-bold text-white block">
              Borrado definitivo directo
            </strong>
            <span className="text-[11px] text-zinc-400 mt-1 block">
              Libera espacio al instante sin pasar por Papelera (el respaldo .reg
              se sigue creando igual).
            </span>
          </button>
        </div>
      </div>

      {/* System & Integration */}
      <div className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex items-center gap-2">
          <Shield className="w-4 h-4 ep-accent-text" />
          <h3 className="text-sm font-bold text-white">
            Seguridad e Integración con Windows
          </h3>
        </div>

        <label className="flex items-center justify-between gap-4 cursor-pointer">
          <div>
            <strong className="text-xs text-white block">
              Activar menú contextual &quot;Desinstalar con ErasePulse&quot;
            </strong>
            <span className="text-[11px] text-zinc-400">
              Agrega la opción al clic derecho en archivos .exe y accesos
              directos .lnk (solo para tu usuario, sin tocar todo el sistema).
            </span>
          </div>
          <input
            type="checkbox"
            checked={settings.contextMenuEnabled}
            disabled={saving}
            onChange={(e) =>
              void updateField({ contextMenuEnabled: e.target.checked })
            }
            className="w-4 h-4 accent-rose-500 cursor-pointer"
          />
        </label>

        <div className="border-t border-white/6 pt-4">
          <label className="flex items-center justify-between gap-4 cursor-pointer">
            <div>
              <strong className="text-xs text-white block">
                Pre-marcar Punto de Restauración automático
              </strong>
              <span className="text-[11px] text-zinc-400">
                Requiere abrir ErasePulse como Administrador para surtir efecto.
              </span>
            </div>
            <input
              type="checkbox"
              checked={settings.autoRestorePoint}
              disabled={saving}
              onChange={(e) =>
                void updateField({ autoRestorePoint: e.target.checked })
              }
              className="w-4 h-4 accent-rose-500 cursor-pointer"
            />
          </label>
        </div>

        <div className="border-t border-white/6 pt-4">
          <label className="flex items-center justify-between gap-4 cursor-pointer">
            <div>
              <strong className="text-xs text-white block">
                Mostrar componentes del sistema por defecto
              </strong>
              <span className="text-[11px] text-zinc-400">
                Muestra runtimes C++, .NET, WebView2 y drivers (desactivado por
                seguridad).
              </span>
            </div>
            <input
              type="checkbox"
              checked={settings.showSystemComponents}
              disabled={saving}
              onChange={(e) =>
                void updateField({ showSystemComponents: e.target.checked })
              }
              className="w-4 h-4 accent-rose-500 cursor-pointer"
            />
          </label>
        </div>
      </div>

      {/* Skins */}
      <div className="glass-panel rounded-2xl p-5 space-y-3">
        <div className="flex items-center gap-2">
          <Palette className="w-4 h-4 ep-accent-text" />
          <h3 className="text-sm font-bold text-white">
            Skin visual (Suite Pulse)
          </h3>
        </div>
        <div className="grid grid-cols-2 sm:grid-cols-5 gap-2.5">
          {SKINS.map((s) => (
            <button
              key={s.id}
              onClick={() => {
                onChangeSkin(s.id);
                setError(null);
                setSavedMsg("Skin actualizado.");
              }}
              className={`p-3 rounded-xl border text-left cursor-pointer transition-all ${
                skinId === s.id
                  ? "ep-accent-soft"
                  : "bg-white/[0.02] border-white/8 hover:bg-white/[0.05]"
              }`}
            >
              <div
                className="h-5 w-full rounded-md mb-2"
                style={{
                  background: `linear-gradient(135deg, ${s.swatchPrimary}, ${s.swatchSecondary})`,
                }}
              />
              <span className="text-xs font-semibold text-white block">
                {s.shortName}
              </span>
            </button>
          ))}
        </div>
      </div>

      {/* Suite Links */}
      <div className="glass-panel rounded-2xl p-5 flex flex-wrap items-center justify-between gap-3">
        <div>
          <strong className="text-xs text-white block">
            Patoma89 App Center — Suite Pulse
          </strong>
          <span className="text-[11px] text-zinc-400">
            100% local-first · 0% telemetría · Código abierto MIT
          </span>
        </div>
        <div className="flex gap-2">
          <button
            onClick={() => void openExternalUrl("https://patoma89.github.io/")}
            className="px-3 py-1.5 rounded-xl bg-white/6 hover:bg-white/12 text-xs text-zinc-200 border border-white/10 flex items-center gap-1.5 cursor-pointer"
          >
            <ExternalLink className="w-3.5 h-3.5" />
            App Center
          </button>
          <button
            onClick={() =>
              void openExternalUrl("https://github.com/Patoma89/")
            }
            className="px-3 py-1.5 rounded-xl bg-white/6 hover:bg-white/12 text-xs text-zinc-200 border border-white/10 flex items-center gap-1.5 cursor-pointer"
          >
            <ExternalLink className="w-3.5 h-3.5" />
            GitHub
          </button>
        </div>
      </div>
    </div>
  );
}
