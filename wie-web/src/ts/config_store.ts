import type { LanguagePreference } from "./i18n";

export type LcdBacklight = "original" | "amber" | "blue";

const defaults = {
  language: "system" as LanguagePreference,
  midiVolume: 0.5,
  pcmVolume: 0.5,
  screenZoom: 100,
  expandMenus: true,
  helpDismissed: false,
  welcomeSeen: false,
};

type Config = typeof defaults;

export const configStore = {
  get<K extends keyof Config>(key: K): Config[K] {
    try {
      const value: unknown = JSON.parse(localStorage.getItem(`wie_config_${key}`) ?? "null");
      if (key === "language" && value !== "system" && value !== "ko" && value !== "en") {
        return defaults[key];
      }
      if (typeof value === "number" && (key === "screenZoom" ? value < 50 || value > 200 || value % 5 !== 0 : value < 0 || value > 1)) {
        return defaults[key];
      }
      if (typeof value === typeof defaults[key]) {
        return value as Config[K];
      }
    } catch {
      // Missing access or malformed stored values use the setting's default.
    }
    return defaults[key];
  },
  set<K extends keyof Config>(key: K, value: Config[K]): void {
    localStorage.setItem(`wie_config_${key}`, JSON.stringify(value));
  },
  getLcdBacklight(appId: string): LcdBacklight {
    try {
      const value = localStorage.getItem(`wie_config_lcdBacklight_${appId}`);
      if (value === "amber" || value === "blue") return value;
    } catch {
      // Storage can be disabled by the browser.
    }
    return "original";
  },
  setLcdBacklight(appId: string, value: LcdBacklight): void {
    localStorage.setItem(`wie_config_lcdBacklight_${appId}`, value);
  },
};
