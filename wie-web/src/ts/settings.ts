import { Languages, Maximize2, Music2, Volume2, X, ZoomIn, createIcons } from "lucide";

import type { Settings, Wie } from "./backend";
import { configStore, type LcdBacklight } from "./config_store";
import { getLocale, setLanguagePreference, t, type LanguagePreference } from "./i18n";

export interface SettingsController {
  get<K extends keyof Settings>(key: K): Settings[K];
  set<K extends keyof Settings>(key: K, value: Settings[K]): Promise<void>;
  setMonochromeApp(id: string | undefined): void;
  open(): void;
}

export const initializeSettings = async (backend: Wie): Promise<SettingsController> => {
  const dialog = document.getElementById("settings-dialog") as HTMLDialogElement;
  const midiSlider = document.getElementById("volume-midi") as HTMLInputElement;
  const pcmSlider = document.getElementById("volume-pcm") as HTMLInputElement;
  const languageSelects = document.querySelectorAll<HTMLSelectElement>(".language-preference");
  let values = await backend.readSettings();
  let pending = Promise.resolve();

  const settings: SettingsController = {
    get(key) {
      return values[key];
    },
    set(key, value) {
      const saved = pending.then(async () => {
        const next = { ...values, [key]: value };
        await backend.writeSettings(next);
        values = next;
      });
      pending = saved.catch(() => {});
      return saved;
    },
    setMonochromeApp() {},
    open() {
      dialog.showModal();
    },
  };

  midiSlider.value = String(values.midiVolume * 100);
  pcmSlider.value = String(values.pcmVolume * 100);
  for (const [slider, key] of [[midiSlider, "midiVolume"], [pcmSlider, "pcmVolume"]] as const) {
    slider.addEventListener("input", () => {
      void settings.set(key, slider.valueAsNumber / 100).catch(error => {
        slider.value = String(values[key] * 100);
        window.alert(t("settingsSaveFailed", { error: String(error) }));
      });
    });
  }
  if (backend.rendering === "canvas") {
    const zoomSetting = document.getElementById("screen-zoom-setting")!;
    const zoomSlider = document.getElementById("screen-zoom") as HTMLInputElement;
    const zoomValue = document.getElementById("screen-zoom-value")!;
    const showZoom = () => {
      const percent = configStore.get("screenZoom");
      const label = `${percent}%`;
      zoomSlider.value = String(percent);
      zoomSlider.setAttribute("aria-valuetext", label);
      zoomValue.textContent = label;
      document.documentElement.style.setProperty("--screen-zoom", String(percent / 100));
    };
    zoomSlider.addEventListener("input", () => {
      try {
        configStore.set("screenZoom", zoomSlider.valueAsNumber);
      } catch (error) {
        window.alert(t("settingsSaveFailed", { error: String(error) }));
      }
      showZoom();
    });
    showZoom();
    zoomSetting.hidden = false;

    const canvas = document.getElementById("canvas")!;
    const expandMenus = document.getElementById("screen-expand") as HTMLInputElement;
    const updateExpansion = () => {
      expandMenus.checked = configStore.get("expandMenus");
      canvas.toggleAttribute("data-expand-menus", expandMenus.checked);
    };
    expandMenus.addEventListener("change", () => {
      try {
        configStore.set("expandMenus", expandMenus.checked);
      } catch (error) {
        window.alert(t("settingsSaveFailed", { error: String(error) }));
      }
      updateExpansion();
    });
    updateExpansion();
    document.getElementById("screen-expand-setting")!.hidden = false;

    const backlightSetting = document.getElementById("lcd-backlight-setting")!;
    const presets = backlightSetting.querySelectorAll<HTMLInputElement>('input[name="lcd-backlight"]');
    let monochromeAppId: string | undefined;
    const updateBacklight = () => {
      const backlight = monochromeAppId === undefined ? "original" : configStore.getLcdBacklight(monochromeAppId);
      backlightSetting.hidden = monochromeAppId === undefined;
      for (const preset of presets) preset.checked = preset.value === backlight;
      if (backlight === "original") delete canvas.dataset.lcdBacklight;
      else canvas.dataset.lcdBacklight = backlight;
    };
    settings.setMonochromeApp = (id) => {
      monochromeAppId = id;
      updateBacklight();
    };
    for (const preset of presets) {
      preset.addEventListener("change", () => {
        if (monochromeAppId === undefined) return;
        try {
          configStore.setLcdBacklight(monochromeAppId, preset.value as LcdBacklight);
        } catch (error) {
          window.alert(t("settingsSaveFailed", { error: String(error) }));
        }
        updateBacklight();
      });
    }
  }
  for (const languageSelect of languageSelects) {
    languageSelect.value = getLocale();
    document.addEventListener("wie:languagechange", () => {
      languageSelect.value = getLocale();
    });
    languageSelect.addEventListener("change", () => {
      try {
        setLanguagePreference(languageSelect.value as LanguagePreference);
      } catch (error) {
        languageSelect.value = getLocale();
        window.alert(t("settingsSaveFailed", { error: String(error) }));
      }
    });
  }
  createIcons({ icons: { Languages, Maximize2, Music2, Volume2, X, ZoomIn }, root: dialog });

  return settings;
};
