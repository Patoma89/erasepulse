export type SkinId = "ember" | "cyan" | "matrix" | "blurple" | "oled";

export interface SkinDefinition {
  id: SkinId;
  name: string;
  shortName: string;
  swatchPrimary: string;
  swatchSecondary: string;
}

export const SKIN_STORAGE_KEY = "erasepulse_skin";

export const SKINS: SkinDefinition[] = [
  {
    id: "ember",
    name: "Pulse Ember",
    shortName: "Ember",
    swatchPrimary: "#fb7185",
    swatchSecondary: "#f59e0b",
  },
  {
    id: "cyan",
    name: "Pulse Cyan",
    shortName: "Cyan",
    swatchPrimary: "#22d3ee",
    swatchSecondary: "#10b981",
  },
  {
    id: "matrix",
    name: "Neon Matrix",
    shortName: "Matrix",
    swatchPrimary: "#4ade80",
    swatchSecondary: "#10b981",
  },
  {
    id: "blurple",
    name: "Discord Blurple",
    shortName: "Blurple",
    swatchPrimary: "#818cf8",
    swatchSecondary: "#c084fc",
  },
  {
    id: "oled",
    name: "Stealth OLED",
    shortName: "OLED",
    swatchPrimary: "#e4e4e7",
    swatchSecondary: "#71717a",
  },
];

export function getSkinById(id: string): SkinDefinition {
  return SKINS.find((s) => s.id === id) ?? SKINS[0];
}

export function getInitialSkin(): SkinId {
  try {
    const saved = localStorage.getItem(SKIN_STORAGE_KEY) as SkinId | null;
    if (saved && SKINS.some((s) => s.id === saved)) {
      return saved;
    }
  } catch {
    // Ignore storage errors
  }
  return "ember";
}

export function applySkinToDocument(skinId: SkinId): void {
  document.documentElement.dataset.skin = skinId;
  try {
    localStorage.setItem(SKIN_STORAGE_KEY, skinId);
  } catch {
    // Ignore storage errors
  }
}
