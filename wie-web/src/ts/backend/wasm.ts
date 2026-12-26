import init, { WieWeb, appPlatform } from "@pkg";
import * as Sentry from "@sentry/browser";

import type { PlayerSession, SessionEvent } from "../backend";
import { AudioPlayer } from "../midi";
import { isWasmTrap, rustPanic } from "../panic";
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
  // and a sleeping task at its deadline. Its external waker reports a task that became ready between ticks.
  const wake = () => {
    // Runs after the current JS task unwinds, so it never enters a running tick.
    queueMicrotask(() => {
      if (started) tick();
    });
  };
  let emulator: WieWeb;
  try {
    emulator = new WieWeb(filename, archive, additionalArchives, canvas, font, audio, wake, host);
  } catch (error) {
    audio.dispose();
    throw rustPanic ?? error;
  }
  const keys = new Set<string>();
  let running = true;
  let preparing = true;
  let started = false;
  let failed = false;
  let trapped = false;
  let frameTick = true;
  let frame: number;
  let timeout: ReturnType<typeof setTimeout> | undefined;
  const cancel = () => {
    cancelAnimationFrame(frame);
    clearTimeout(timeout);
  };
  const run = (call: () => void) => {
    if (!running || failed || rustPanic) return;
    try {
      call();
    } catch (error) {
      trapped = isWasmTrap(error);
      failed = true;
      cancel();
      // A trap or panic leaves the emulator borrowed, so it cannot be called again.
      const stateDump = trapped || rustPanic ? undefined : emulator.take_state_dump();
      if (stateDump) Sentry.getCurrentScope().addAttachment({ data: stateDump.data, filename: stateDump.filename });
      const cause = rustPanic ?? error;
      onEvent({ type: "error", message: String(cause), cause });
    }
  };
  const releaseKeys = () => {
    for (const key of keys) emulator.key_up(key);
    keys.clear();
  };

  const session: WasmSession = {
    async key(key, pressed) {
      if (preparing || suspended) return;
      run(() => {
        if (pressed && !keys.has(key)) {
          emulator.key_down(key);
          keys.add(key);
        } else if (!pressed && keys.delete(key)) {
          emulator.key_up(key);
        }
      });
    },
    async releaseKeys() {
      run(releaseKeys);
    },
    suspend(paused) {
      run(() => {
        suspended = paused;
        releaseKeys();
        cancel();
        onEvent({ type: "suspended", suspended });
        if (!suspended) {
          frameTick = true;
          frame = requestAnimationFrame(animate);
        }
      });
    },
    async stop() {
      if (!running) return;
      running = false;
      cancel();
      // Traps and aborting panics leave Rust borrows held at the point of failure.
      if (trapped || rustPanic) audio.dispose();
      else emulator.free();
      onEvent({ type: "stopped", failed: false });
    },
  };

  const tick = (onFrame = false) => {
    if (suspended) return;
    run(() => {
      if (onFrame && !emulator.frame() && !frameTick) return;
      clearTimeout(timeout);
      frameTick = false;
      const delay = emulator.tick();
      if (delay === "exited") {
        void session.stop();
        return;
      }
      if (preparing && !emulator.is_preparing()) {
        preparing = false;
        onEvent({ type: "ready" });
      }
      if (delay === 0) frameTick = true;
      else if (delay !== undefined) timeout = setTimeout(tick, delay);
    });
  };
  // Animation frames present redraws and key repeats, and continue ticking while a task stays ready.
  const animate = () => {
    started = true;
    tick(true);
    if (running && !suspended && !failed && !rustPanic) frame = requestAnimationFrame(animate);
  };
  onEvent({ type: "suspended", suspended });
  if (!suspended) frame = requestAnimationFrame(() => { frame = requestAnimationFrame(animate); });
  return session;
};
