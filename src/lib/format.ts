import type { AppSource, InstalledApp, ResidualKind } from "../types/erase";

export function formatBytes(bytes: number | null | undefined): string {
  if (bytes === null || bytes === undefined || bytes <= 0) return "—";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx++;
  }
  return idx >= 2 ? `${value.toFixed(1)} ${units[idx]}` : `${Math.round(value)} ${units[idx]}`;
}

export function getAppEffectiveBytes(app: InstalledApp): number {
  if (app.actualSizeBytes !== null && app.actualSizeBytes > 0) {
    return app.actualSizeBytes;
  }
  if (app.estimatedSizeKb !== null && app.estimatedSizeKb > 0) {
    return app.estimatedSizeKb * 1024;
  }
  return 0;
}

export function sourceLabel(source: AppSource): string {
  switch (source) {
    case "win32":
      return "Programa";
    case "msi":
      return "MSI";
    case "store":
      return "Store";
    case "game":
      return "Juego";
  }
}

export function kindLabel(kind: ResidualKind): string {
  switch (kind) {
    case "folder":
      return "Carpeta";
    case "file":
      return "Archivo";
    case "registryKey":
      return "Registro";
    case "shortcut":
      return "Acceso directo";
    case "startup":
      return "Inicio";
    case "scheduledTask":
      return "Tarea prog.";
    case "service":
      return "Servicio";
  }
}

export function appMonogramColor(name: string): string {
  const palette = [
    "from-rose-500/30 to-amber-500/20 text-rose-200 border-rose-400/30",
    "from-cyan-500/30 to-emerald-500/20 text-cyan-200 border-cyan-400/30",
    "from-indigo-500/30 to-purple-500/20 text-indigo-200 border-indigo-400/30",
    "from-emerald-500/30 to-teal-500/20 text-emerald-200 border-emerald-400/30",
    "from-amber-500/30 to-orange-500/20 text-amber-200 border-amber-400/30",
  ];
  let sum = 0;
  for (let i = 0; i < name.length; i++) {
    sum = (sum + name.charCodeAt(i)) % palette.length;
  }
  return palette[sum];
}
