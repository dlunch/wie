import { isTauri } from "@tauri-apps/api/core";

export interface LibraryApp {
  id: string;
  title: string;
  filename: string;
  icon?: Blob;
  addedAt: number;
}

export interface Settings {
  midiVolume: number;
  pcmVolume: number;
  helpDismissed: boolean;
  welcomeSeen: boolean;
}

export type SessionEvent =
  | { type: "ready" }
  | { type: "suspended"; suspended: boolean }
  | { type: "warning"; message: string }
  | { type: "stopped"; failed: boolean }
  | { type: "error"; message: string; cause?: unknown };

export interface PlayerSession {
  key(key: string, pressed: boolean): Promise<void>;
  releaseKeys(): Promise<void>;
  stop(): Promise<void>;
}

export interface Wie {
  readonly rendering: "canvas" | "native";
  listApps(): Promise<LibraryApp[]>;
  importApp(file: File): Promise<void>;
  packJ2meSuite(jad: File, jar: File): Promise<Uint8Array<ArrayBuffer>>;
  installAdditionalArchive(id: string, file: File): Promise<void>;
  deleteApp(id: string): Promise<void>;
  deleteAppStorage(id: string): Promise<void>;
  readSettings(): Promise<Settings>;
  writeSettings(settings: Settings): Promise<void>;
  startApp(id: string, onEvent: (event: SessionEvent) => void): Promise<PlayerSession | undefined>;
}

export const initializeWie = async (): Promise<Wie> => {
  const backend = isTauri()
    ? await import("./backend/tauri")
    : await import("./backend/browser");

  return backend.initializeWie();
};
