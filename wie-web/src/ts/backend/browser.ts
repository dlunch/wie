import { extractAppMetadata, validateAdditionalArchive } from "@pkg";

import { AppLibraryStore } from "../app_library_store";
import type { LibraryApp, Wie } from "../backend";
import { configStore } from "../config_store";
import { openFilesystemStore } from "../filesystem_store";
import { t } from "../i18n";
import { IndexedDBStore } from "../indexed_db_store";
import { setMasterVolume, setPcmVolume } from "../midi";
import { startWasmSession } from "./wasm";

export const initializeWie = async (): Promise<Wie> => {
  const store = await AppLibraryStore.open();
  const catalog = document.getElementById("wie-demo-catalog");
  const demoApps: LibraryApp[] = catalog ? JSON.parse(catalog.textContent ?? "[]") : [];
  const demosById = new Map(demoApps.map(app => [app.id, app]));

  const backend: Wie = {
    rendering: "canvas",
    async listApps() {
      const apps = await store.list();
      return [...demoApps, ...apps];
    },
    async importApp(file) {
      const archive = new Uint8Array(await file.arrayBuffer());
      const extracted = extractAppMetadata(file.name, archive);
      try {
        const icon = extracted.icon;
        const app: LibraryApp = {
          id: extracted.id,
          title: extracted.title,
          filename: file.name,
          addedAt: Date.now(),
          icon: icon.length ? new Blob([new Uint8Array(icon).buffer]) : undefined,
        };
        try {
          await store.add(app, archive);
        } catch (error) {
          if (error instanceof DOMException && error.name === "ConstraintError") {
            throw new Error(t("appAlreadyAdded", { title: app.title }));
          }
          throw error;
        }
      } finally {
        extracted.free();
      }
    },
    async installAdditionalArchive(id, file) {
      const app = await store.getApp(id);
      if (!app) throw new Error(t("appFileMissing"));
      const bytes = new Uint8Array(await file.arrayBuffer());
      validateAdditionalArchive(app.filename, bytes);
      await store.putAdditionalArchive(id, file.name, bytes);
    },
    deleteApp(id) {
      return store.delete(id);
    },
    async deleteAppStorage(id) {
      const [files, records] = await Promise.all([openFilesystemStore(), IndexedDBStore.open(`wie_${id}`, `wie_${id}`)]);
      // IndexedDB sorts arrays after strings: file keys are [pid, path], and record keys are strings or arrays.
      await Promise.all([files.delete(IDBKeyRange.bound([id], [id, []])), records.delete(IDBKeyRange.lowerBound(""))]);
    },
    async readSettings() {
      return {
        midiVolume: configStore.get("midiVolume"),
        pcmVolume: configStore.get("pcmVolume"),
        helpDismissed: configStore.get("helpDismissed"),
        welcomeSeen: configStore.get("welcomeSeen"),
      };
    },
    async writeSettings(settings) {
      configStore.set("midiVolume", settings.midiVolume);
      configStore.set("pcmVolume", settings.pcmVolume);
      configStore.set("helpDismissed", settings.helpDismissed);
      configStore.set("welcomeSeen", settings.welcomeSeen);
      setMasterVolume(settings.midiVolume);
      setPcmVolume(settings.pcmVolume);
    },
    async startApp(id, onEvent) {
      const demoApp = demosById.get(id);
      const [app, archive, additionalArchives, settings, fontResponse] = await Promise.all([
        demoApp ?? store.getApp(id),
        demoApp?.demo
          ? fetch(demoApp.demo.archive, { mode: "same-origin" }).then(async response => {
            if (!response.ok) throw new Error(`${t("appFileMissing")} (${response.status})`);
            return new Uint8Array(await response.arrayBuffer());
          })
          : store.getArchive(id),
        demoApp ? [] : store.getAdditionalArchives(id),
        backend.readSettings(),
        fetch(new URL("../../../../assets/neodgm.ttf", import.meta.url)),
      ]);
      if (!app || !archive) throw new Error(t("appFileMissing"));
      if (!fontResponse.ok) throw new Error(`Failed to load font: ${fontResponse.status} ${fontResponse.statusText}`);
      const fontData = new Uint8Array(await fontResponse.arrayBuffer());
      setMasterVolume(settings.midiVolume);
      setPcmVolume(settings.pcmVolume);
      return startWasmSession(app.id, app.filename, archive, additionalArchives, fontData, onEvent, undefined, false, demoApp?.id);
    },
  };
  return backend;
};
