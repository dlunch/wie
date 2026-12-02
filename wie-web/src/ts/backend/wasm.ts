import init, { WieWeb, appPlatform } from "@pkg";
import * as Sentry from "@sentry/browser";

import type { PlayerSession, SessionEvent } from "../backend";
import { AudioPlayer } from "../midi";
import { rustPanic } from "../panic";
import type { EmulatorHost } from "./tauri-host";

await init();

export interface WasmSession extends PlayerSession {
  suspend(suspended: boolean): void;
}

export const startWasmSession = (
  id: string,
  filename: string,
  archive: Uint8Array,
  additionalArchives: Uint8Array[],
  font: Uint8Array,
  onEvent: (event: SessionEvent) => void,
  host?: EmulatorHost,
  suspended = false,
): WasmSession => {
  if (rustPanic) throw rustPanic;
  // Stack-only grouping merges unrelated apps that fail in the same host frames.
  Sentry.getCurrentScope().setFingerprint(["{{ default }}", appPlatform(filename, archive), id]);
  const canvas = document.getElementById("canvas") as HTMLCanvasElement;
  canvas.width = 240;
  canvas.height = 320;
  const audio = host?.audio ?? new AudioPlayer();
  // Host storage and IPC resolve between frames. Resuming woken tasks in the next event-loop task keeps
  // each round trip from costing a frame; animation frames still pace redraws, key repeat and timers.
  const ticks = new MessageChannel();
  let tickRequested = false;
  // Wakes while stepping, such as from events queued before the tick, are handled by that step's tick.
  let stepping = false;
  const requestTick = () => {
    if (stepping || tickRequested) return;
    tickRequested = true;
    ticks.port2.postMessage(null);
  };
  let emulator: WieWeb;
  try {
    emulator = new WieWeb(filename, archive, additionalArchives, canvas, font, audio, requestTick, host);
  } catch (error) {
    audio.dispose();
    throw rustPanic ?? error;
  }
  const keys = new Set<string>();
  let running = true;
  let preparing = true;
  let started = false;
  let failed = false;
  let frame: number;

  const session: WasmSession = {
    async key(key, pressed) {
      if (!running || preparing || suspended) return;
      if (pressed && !keys.has(key)) {
        emulator.key_down(key);
        keys.add(key);
      } else if (!pressed && keys.delete(key)) {
        emulator.key_up(key);
      }
    },
    async releaseKeys() {
      if (!running) return;
      for (const key of keys) emulator.key_up(key);
      keys.clear();
    },
    suspend(paused) {
      if (!running) return;
      suspended = paused;
      for (const key of keys) emulator.key_up(key);
      keys.clear();
      cancelAnimationFrame(frame);
      onEvent({ type: "suspended", suspended });
      if (!suspended) frame = requestAnimationFrame(update);
    },
    async stop() {
      if (!running) return;
      running = false;
      cancelAnimationFrame(frame);
      ticks.port1.close();
      // Aborting panics do not unwind Rust borrows; only JavaScript resources can be released.
      if (rustPanic) audio.dispose();
      else emulator.free();
      onEvent({ type: "stopped", failed: false });
    },
  };

  const step = (run: () => void) => {
    if (!running || suspended || failed) return false;
    try {
      stepping = true;
      run();
      stepping = false;
      if (emulator.is_exited()) {
        void session.stop();
        return false;
      }
      if (preparing && !emulator.is_preparing()) {
        preparing = false;
        onEvent({ type: "ready" });
      }
      return true;
    } catch (error) {
      failed = true;
      const cause = rustPanic ?? error;
      onEvent({ type: "error", message: String(cause), cause });
      return false;
    }
  };
  const update = () => {
    started = true;
    if (step(() => emulator.update())) frame = requestAnimationFrame(update);
  };
  ticks.port1.onmessage = () => {
    tickRequested = false;
    if (started) step(() => emulator.tick());
  };
  onEvent({ type: "suspended", suspended });
  if (!suspended) frame = requestAnimationFrame(() => { frame = requestAnimationFrame(update); });
  return session;
};
