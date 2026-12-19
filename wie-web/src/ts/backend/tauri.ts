import { Channel, invoke } from "@tauri-apps/api/core";

import type { LibraryApp, SessionEvent, Wie } from "../backend";
import { requestTextInput } from "../text_input";
import { TauriHost, type HostEvent, type HostLifecycle } from "./tauri-host";
import type { WasmSession } from "./wasm";

type NativeApp = Omit<LibraryApp, "icon"> & { icon: number[] | null };

// `import_app` and `start_app` reject with a serialized `WieError`, named by its variant like the web build's errors;
// Tauri rejects its own IPC failures with a string.
const commandError = (error: string | { name: string; message: string }) =>
  typeof error === "string" ? error : Object.assign(new Error(error.message), { name: error.name });

export const initializeWie = async (): Promise<Wie> => {
  const runtime = await invoke<"wasm" | "native">("runtime_kind");
  const wasm = runtime === "wasm" ? await import("./wasm") : undefined;
  return {
    rendering: runtime === "wasm" ? "canvas" : "native",
    async listApps() {
      return (await invoke<NativeApp[]>("list_apps")).map(app => ({
        ...app,
        icon: app.icon?.length ? new Blob([Uint8Array.from(app.icon).buffer]) : undefined,
      }));
    },
    async importApp(file) {
      const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
      await invoke("import_app", { filename: file.name, bytes }).catch(error => { throw commandError(error); });
    },
    async packJ2meSuite(jad, jar) {
      const [jadBytes, jarBytes] = await Promise.all([jad.arrayBuffer(), jar.arrayBuffer()]);
      return Uint8Array.from(
        await invoke<number[]>("pack_j2me_suite", {
          jadFilename: jad.name,
          jad: Array.from(new Uint8Array(jadBytes)),
          jarFilename: jar.name,
          jar: Array.from(new Uint8Array(jarBytes)),
        }),
      );
    },
    async installAdditionalArchive(id, file) {
      const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
      await invoke("install_additional_archive", { id, filename: file.name, bytes });
    },
    deleteApp(id) {
      return invoke("delete_app", { id });
    },
    deleteAppStorage(id) {
      return invoke("delete_app_storage", { id });
    },
    readSettings() {
      return invoke("read_settings");
    },
    writeSettings(settings) {
      return invoke("write_settings", { settings });
    },
    async startApp(id, onEvent) {
      if (wasm) {
        let host: TauriHost | undefined;
        let session: WasmSession | undefined;
        let lifecycle: HostLifecycle | undefined;
        let startupError: unknown;
        let ended = false;
        let receivedClock!: () => void;
        const clockReady = new Promise<void>(resolve => { receivedClock = resolve; });
        const report = (event: SessionEvent) => {
          if (ended) return;
          if (event.type === "error" || event.type === "stopped") ended = true;
          onEvent(event);
        };
        const events = new Channel<HostEvent>(event => {
          if (event.type === "lifecycle") {
            lifecycle = event;
            host?.lifecycle(event);
            session?.suspend(event.suspended);
            receivedClock();
          } else if (event.type === "warning") {
            report(event);
          } else {
            receivedClock();
            report(event);
          }
        });
        const started = await invoke<{ sessionId: number; filename: string; bytes: number[]; additionalArchives: number[][] } | null>("start_app", { id, events }).catch(error => { throw commandError(error); });
        if (started === null) {
          report({ type: "stopped", failed: true });
          return;
        }
        host = new TauriHost(started.sessionId, error => {
          startupError ??= error;
          if (session) report({ type: "error", message: String(error), cause: error });
        });
        try {
          await clockReady;
          if (ended) return;
          if (startupError !== undefined) throw startupError;
          host.lifecycle(lifecycle!);
          const fontResponse = await fetch(new URL("../../../../assets/neodgm.ttf", import.meta.url));
          if (!fontResponse.ok) throw new Error(`Failed to load font: ${fontResponse.status} ${fontResponse.statusText}`);
          const font = new Uint8Array(await fontResponse.arrayBuffer());
          if (ended) return;
          if (startupError !== undefined) throw startupError;
          const additionalArchives = started.additionalArchives.map(bytes => new Uint8Array(bytes));
          const startedSession = wasm.startWasmSession(id, started.filename, new Uint8Array(started.bytes), additionalArchives, font, report, host, lifecycle!.suspended);
          session = startedSession;
          let stopping: Promise<void> | undefined;
          return {
            key: startedSession.key,
            releaseKeys: startedSession.releaseKeys,
            stop() {
              stopping ??= (async () => {
                try {
                  await startedSession.stop();
                } finally {
                  await host.stop();
                }
              })();
              return stopping;
            },
          };
        } catch (error) {
          await host.stop().catch(() => {});
          throw error;
        }
      }
      let ended = false;
      let stopping: Promise<void> | undefined;
      const events = new Channel<Exclude<SessionEvent, { type: "error" }> | { type: "textInput"; initial: string }>(event => {
        if (ended) return;
        if (event.type === "textInput") {
          void requestTextInput(event.initial)
            .then(text => send("text_input", { text }))
            .catch(error => onEvent({ type: "error", message: String(error), cause: error }));
          return;
        }
        if (event.type === "stopped") ended = true;
        onEvent(event);
      });
      const sessionId = await invoke<number | null>("start_app", { id, events }).catch(error => { throw commandError(error); });
      if (sessionId === null) {
        onEvent({ type: "stopped", failed: true });
        return;
      }
      let commands = Promise.resolve();

      const send = (command: string, args: Record<string, unknown> = {}) => {
        const request = commands.then(() => {
          if (!ended) return invoke<void>(command, { sessionId, ...args });
        });
        // A rejected input must not prevent cleanup; the caller still receives the error.
        commands = request.catch(() => {});
        return request;
      };

      return {
        key(key, pressed) {
          if (stopping) return Promise.resolve();
          return send("key_event", { key, pressed });
        },
        releaseKeys() {
          if (stopping) return Promise.resolve();
          return send("release_keys");
        },
        stop() {
          stopping ??= send("stop_app").then(() => { ended = true; });
          return stopping;
        },
      };
    },
  };
};
