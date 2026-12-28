import { invoke, isTauri } from "@tauri-apps/api/core";
import * as Sentry from "@sentry/browser";
import { wasmIntegration } from "@sentry/wasm";

import { recordPageView } from "./analytics";
import { runApp } from "./app";
import { initializeWie, type LibraryApp } from "./backend";
import { getLocale, initializeLocalization, t } from "./i18n";
import { initializeLibrary } from "./library";
import { isWasmTrap, rustPanic } from "./panic";
import { initializeSettings } from "./settings";

declare global {
  // Defined by an inline script in index.html.
  function showUnsupportedBrowser(): void;
}

const main = async () => {
  Sentry.init({
    dsn: process.env.SENTRY_DSN,
    environment: process.env.ENVIRONMENT,
    release: process.env.SENTRY_RELEASE,
    integrations: [wasmIntegration()],
    // Ad scripts, injected browser scripts, and dropped connections are outside the app's control.
    denyUrls: [/googlesyndication\.com/],
    ignoreErrors: [
      "Non-Error promise rejection captured with value: undefined",
      "Blocked a frame with origin",
      "Failed to fetch",
      "Load failed",
      "NetworkError when attempting to fetch resource",
      "Response body loading was aborted",
      "ResizeObserver loop limit exceeded",
    ],
  });
  const native = isTauri();
  const backend = await initializeWie();
  document.documentElement.classList.add(backend.rendering === "native" ? "native" : "browser");
  const output = document.getElementById("player-output") as HTMLDivElement;
  if (backend.rendering === "canvas") {
    output.className = "canvas-wrapper";
    const canvas = document.createElement("canvas");
    canvas.id = "canvas";
    canvas.width = 240;
    canvas.height = 320;
    output.prepend(canvas);
  } else {
    output.className = "native-preparation";
    // Soft keys fill the top row, so the toolbar buttons flank CLR where a handset has its call and end keys.
    const keypadClearRow = document.querySelector(".button-container p:nth-child(4)")!;
    keypadClearRow.prepend(document.getElementById("back-to-library")!);
    keypadClearRow.append(document.getElementById("app-settings")!);
  }

  if (native) {
    document.addEventListener("click", event => {
      const link = event.target instanceof Element ? event.target.closest<HTMLAnchorElement>("a[data-external-link]") : null;
      if (!link) return;
      event.preventDefault();
      void invoke("plugin:opener|open_url", { url: link.href }).catch(() => {});
    });
  }

  const libraryView = document.getElementById("library-view") as HTMLDivElement;
  const playerView = document.getElementById("player-view") as HTMLElement;
  const settings = await initializeSettings(backend);
  let pageLeaving = false;
  window.addEventListener("pagehide", () => { pageLeaving = true; });
  window.addEventListener("pageshow", () => {
    pageLeaving = false;
    if (!libraryView.hidden) recordPageView();
  });

  const routeToApp = async (app: LibraryApp) => {
    let failed = false;
    let crashed = false;
    Sentry.setContext("emulated_app", { id: app.id, title: app.title, filename: app.filename });
    libraryView.hidden = true;
    playerView.hidden = false;
    try {
      failed = await runApp(backend, app, settings);
      if (failed) window.alert(t("restartRequired"));
    } catch (error) {
      // A damaged app file is user data to replace, not an emulator failure to report.
      if (error instanceof Error && error.name === "DamagedArchive") {
        window.alert(t("appFileDamaged"));
        return;
      }
      if (error instanceof Error && error.name === "DrmProtected") {
        window.alert(t("appDrmProtected"));
        return;
      }
      failed = true;
      const failure = rustPanic ?? error;
      const panicked = rustPanic !== undefined;
      // A trap or stack overflow aborts WASM mid-call like a panic, so the instance cannot run again.
      crashed = panicked || isWasmTrap(failure);
      const showError = () => {
        window.alert(native ? t("restartRequired") : String(failure));
        if (crashed && !native) window.location.reload();
      };
      if (Sentry.isEnabled()) {
        const eventId = Sentry.captureException(failure, {
          mechanism: { type: "wie", handled: !crashed },
          captureContext: { tags: { error_kind: panicked ? "panic" : crashed ? "trap" : "handled" } },
        });
        Sentry.showReportDialog({
          eventId,
          lang: getLocale(),
          onError: showError,
          ...(native ? { subtitle: t("restartRequired") } : crashed ? {
            subtitle: t("emulatorStopped"),
            onClose: () => window.location.reload(),
          } : {}),
        });
      } else {
        showError();
      }
    } finally {
      Sentry.setContext("emulated_app", null);
      Sentry.getCurrentScope().setFingerprint([]);
      Sentry.getCurrentScope().clearAttachments();
      if (native && failed) {
        const warning = document.getElementById("player-warning") as HTMLElement;
        warning.textContent = t("restartRequired");
        warning.setAttribute("role", "alert");
        warning.hidden = false;
        playerView.querySelectorAll<HTMLButtonElement>("button").forEach(button => { button.disabled = true; });
      } else if (!crashed) {
        playerView.hidden = true;
        libraryView.hidden = false;
        if (!pageLeaving) recordPageView();
      }
    }
  };

  await initializeLibrary(backend, routeToApp, settings);

  const advertisingScripts = document.getElementById("advertising-scripts") as HTMLTemplateElement;
  try {
    const advertising = native
      ? await invoke<"adsense" | "adsense-test" | "sponsor">("initialize_advertising")
      : "adsense";
    if (advertising === "sponsor") {
      document.querySelector(".adsbygoogle")!.remove();
      document.querySelector<HTMLElement>(".library-sponsor")!.hidden = false;
    } else {
      document.querySelector(".library-sponsor")!.remove();
      if (advertising === "adsense-test" || process.env.NODE_ENV !== "production") {
        document.querySelector<HTMLElement>(".adsbygoogle")!.dataset.adtest = "on";
      }
      document.head.append(document.importNode(advertisingScripts.content, true));
    }
  } catch (error) {
    Sentry.captureException(error);
    console.error("Advertising initialization failed", error);
    document.querySelector(".library-ad")!.remove();
  } finally {
    advertisingScripts.remove();
  }
};

const start = () => {
  initializeLocalization();
  const reloadKey = "wie:asset-reload";
  void main().then(() => {
    try {
      sessionStorage.removeItem(reloadKey);
    } catch {
      // Disabled session storage must not prevent startup.
    }
  }).catch(error => {
    // A script that failed to parse has already shown the message; its chunk load error follows.
    if (document.getElementById("unsupported-browser")) return;
    if (error instanceof Error && (error.name === "ChunkLoadError" || error instanceof WebAssembly.CompileError)) {
      try {
        if (!sessionStorage.getItem(reloadKey)) {
          sessionStorage.setItem(reloadKey, "1");
          window.location.reload();
          return;
        }
      } catch {
        // Preserve the original error if a reload cannot be guarded.
      }
    }
    // The module still fails to compile after the reload, so the WebAssembly engine lacks a feature it uses.
    if (error instanceof WebAssembly.CompileError) {
      showUnsupportedBrowser();
      return;
    }
    Sentry.captureException(error);
    window.alert(isTauri() ? t("restartRequired") : t("libraryOpenFailed", { error: String(error) }));
    console.error(t("libraryOpenFailed", { error: String(error) }), error);
  });
};

if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", start);
} else {
  start();
}
