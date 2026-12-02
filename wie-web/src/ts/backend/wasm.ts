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
  // The emulator reports when it next needs to run: a ready task continues on the next animation frame,
  // a sleeping task at its deadline, and an idle emulator when a host promise or input wakes it.
  let tickRequested = false;
  const requestTick = () => {
    if (tickRequested) return;
    tickRequested = true;
    // Runs after the current JS task unwinds, so it never enters a running tick.
    queueMicrotask(() => {
      tickRequested = false;
      if (started) tick();
    });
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
  let frameTick = true;
  let frame: number;
  let timeout: ReturnType<typeof setTimeout> | undefined;
  const cancel = () => {
    cancelAnimationFrame(frame);
    clearTimeout(timeout);
  };

  const session: WasmSession = {
    async key(key, pressed) {
      if (!running || preparing || suspended) return;
      if (pressed && !keys.has(key)) {
        emulator.key_down(key);
        keys.add(key);
      } else if (!pressed && keys.delete(key)) {
        emulator.key_up(key);
      }
      requestTick();
    },
    async releaseKeys() {
      if (!running) return;
      for (const key of keys) emulator.key_up(key);
      keys.clear();
      requestTick();
    },
    suspend(paused) {
      if (!running) return;
      suspended = paused;
      for (const key of keys) emulator.key_up(key);
      keys.clear();
      cancel();
      onEvent({ type: "suspended", suspended });
      if (!suspended) {
        frameTick = true;
        frame = requestAnimationFrame(animate);
      }
    },
    async stop() {
      if (!running) return;
      running = false;
      cancel();
      // Aborting panics do not unwind Rust borrows; only JavaScript resources can be released.
      if (rustPanic) audio.dispose();
      else emulator.free();
      onEvent({ type: "stopped", failed: false });
    },
  };

  const tick = () => {
    if (!running || suspended || failed) return;
    clearTimeout(timeout);
    frameTick = false;
    try {
      const delay = emulator.tick();
      if (emulator.is_exited()) {
        void session.stop();
        return;
      }
      if (preparing && !emulator.is_preparing()) {
        preparing = false;
        onEvent({ type: "ready" });
      }
      if (delay === 0) frameTick = true;
      else if (delay !== undefined) timeout = setTimeout(tick, delay);
    } catch (error) {
      failed = true;
      cancel();
      const cause = rustPanic ?? error;
      onEvent({ type: "error", message: String(cause), cause });
    }
  };
  // Animation frames present redraws and key repeats, and continue ticking while a task stays ready.
  const animate = () => {
    started = true;
    if (emulator.frame() || frameTick) tick();
    if (running && !suspended && !failed) frame = requestAnimationFrame(animate);
  };
  onEvent({ type: "suspended", suspended });
  if (!suspended) frame = requestAnimationFrame(() => { frame = requestAnimationFrame(animate); });
  return session;
};
