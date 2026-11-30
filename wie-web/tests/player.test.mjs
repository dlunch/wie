import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, resolve, sep } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const dist = fileURLToPath(new URL("../dist/", import.meta.url));
const suite = new URL("../../tests/fixtures/wie-probe.zip", import.meta.url);
const types = {
  ".html": "text/html",
  ".json": "application/json",
  ".js": "text/javascript",
  ".css": "text/css",
  ".wasm": "application/wasm",
  ".ttf": "font/ttf",
  ".zip": "application/zip",
};
let server, browser, url;
const dialogsByPage = new WeakMap();

before(async () => {
  const archive = await readFile(suite);
  const catalog = ["a", "b"].map((name) => ({
    id: `demo:probe-${name}`,
    title: `Probe ${name.toUpperCase()}`,
    filename: `probe-${name}.zip`,
    addedAt: 0,
    demo: { archive: `/suites/${name}.zip` },
  }));
  const index = (await readFile(resolve(dist, "index.html"), "utf8"))
    .replace("</head>", `<script id="wie-demo-catalog" type="application/json">${JSON.stringify(catalog)}</script></head>`);
  server = createServer(async (request, reply) => {
    const path = new URL(request.url, "http://localhost").pathname;
    if (path === "/") {
      reply.writeHead(200, { "Content-Type": types[".html"] }).end(index);
      return;
    }
    if (path === "/suites/a.zip" || path === "/suites/b.zip") {
      reply.writeHead(200, { "Content-Type": types[".zip"] }).end(archive);
      return;
    }
    const file = resolve(dist, "." + path);
    try {
      if (!file.startsWith(resolve(dist) + sep)) throw new Error("Outside dist");
      const contents = await readFile(file);
      reply.writeHead(200, { "Content-Type": types[extname(file)] ?? "application/octet-stream" }).end(contents);
    } catch {
      reply.writeHead(404).end();
    }
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  url = `http://127.0.0.1:${server.address().port}/`;
  browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE || undefined });
});

after(async () => {
  await browser?.close();
  if (server) await new Promise((done) => server.close(done));
});

async function openPlayer() {
  const page = await browser.newPage({ viewport: { width: 900, height: 900 }, locale: "en-US" });
  page.setDefaultTimeout(8_000);
  const dialogs = [];
  page.on("dialog", async (dialog) => {
    dialogs.push(dialog.message());
    await dialog.dismiss();
  });
  dialogsByPage.set(page, dialogs);
  await page.route("**/*", (route) => route.request().url().startsWith(url) ? route.continue() : route.abort());
  await page.goto(url);
  await page.getByRole("button", { name: /Probe A/ }).waitFor();
  return page;
}

async function gameFrame(page, expected, texture = null) {
  try {
    await page.waitForFunction(({ expected, texture }) => {
      const canvas = document.querySelector("#canvas");
      if (canvas.width !== 101 || canvas.height !== 64) return false;
      const context = canvas.getContext("2d");
      // Browser color conversion can round an opaque channel by one unit.
      const matches = (pixels, offset, rgb) => pixels[offset + 3] === 255
        && rgb.every((value, index) => Math.abs(pixels[offset + index] - value) <= 2);
      const pixels = context.getImageData(0, 0, canvas.width, canvas.height).data;
      if (texture) {
        const center = (32 * canvas.width + 50) * 4;
        return matches(pixels, 0, expected) && matches(pixels, pixels.length - 4, expected) && matches(pixels, center, texture);
      }
      // A previous menu or splash can leave stale pixels anywhere in a resized frame.
      for (let offset = 0; offset < pixels.length; offset += 4) {
        if (!matches(pixels, offset, expected)) return false;
      }
      return true;
    }, { expected, texture });
  } catch (error) {
    const frame = await page.locator("#canvas").evaluate((canvas, rgb) => {
      const { width, height } = canvas;
      const context = canvas.getContext("2d");
      const color = (x, y) => [...context.getImageData(x, y, 1, 1).data];
      const frame = { width, height, corner: color(0, 0), center: color(width >> 1, height >> 1) };
      if (!rgb || width !== 101 || height !== 64) return frame;
      const pixels = context.getImageData(0, 0, width, height).data;
      for (let offset = 0; offset < pixels.length; offset += 4) {
        if (pixels[offset + 3] !== 255 || rgb.some((value, channel) => Math.abs(pixels[offset + channel] - value) > 2)) {
          const pixel = offset / 4;
          frame.firstMismatch = { x: pixel % width, y: Math.floor(pixel / width), rgba: [...pixels.slice(offset, offset + 4)] };
          break;
        }
      }
      return frame;
    }, texture ? null : expected);
    throw new Error(`Expected RGB ${expected} on 101×64${texture ? ` with texture ${texture}` : ""}, got ${JSON.stringify(frame)}. Dialogs: ${dialogsByPage.get(page).join(" | ")}`, { cause: error });
  }
}

async function launch(page, title) {
  const card = page.getByRole("button", { name: new RegExp(title) });
  await card.click();
  await gameFrame(page, [32, 80, 160], [232, 96, 40]); // The textured splash awaits input inside startApp.
  await page.waitForFunction(() => document.querySelector("#player-view").getAttribute("aria-busy") === "false");
  await page.keyboard.press("ArrowRight");
}

test("a ZIP with the entry point in its JAD is importable and remains in the library", { timeout: 20_000 }, async () => {
  const page = await openPlayer();
  try {
    await page.locator("#archive-input").setInputFiles({
      name: "probe-a.zip", mimeType: "application/zip", buffer: await readFile(suite),
    });
    const card = page.locator('button.app-launch[title="WIE Probe"]');
    await card.waitFor({ state: "visible" });
    await page.reload();
    await card.waitFor({ state: "visible" });
  } finally {
    await page.close();
  }
});

test("catalog variants keep separate saves while accepting keyboard and keypad input", { timeout: 30_000 }, async () => {
  const page = await openPlayer();
  const loaded = [];
  page.on("response", (response) => {
    if (response.ok() && response.url().includes("/suites/")) loaded.push(new URL(response.url()).pathname);
  });
  try {
    for (const title of ["Probe A", "Probe B"]) {
      await launch(page, title);
      await page.waitForFunction(() => document.querySelector("#canvas").width === 176);
      await page.keyboard.press("Enter");
      await gameFrame(page, [32, 80, 160]);
      for (const [key, color] of [
        ["a", [160, 32, 64]], ["ArrowRight", [32, 128, 64]],
        ["ArrowLeft", [160, 32, 64]], ["d", [32, 128, 64]],
        ["w", [128, 64, 160]], ["ArrowDown", [32, 144, 160]],
        ["ArrowUp", [128, 64, 160]], ["s", [32, 144, 160]],
      ]) {
        await page.keyboard.press(key);
        await gameFrame(page, color);
      }
      await page.locator('button[data-key="OK"]').click();
      await gameFrame(page, [208, 160, 32]);
      await page.locator('button[data-key="SOFT2"]').click();
      await page.locator("#library-view").waitFor({ state: "visible" });
    }
    await launch(page, "Probe A");
    await page.waitForFunction(() => document.querySelector("#canvas").width === 176);
    await page.keyboard.press("Enter");
    await gameFrame(page, [64, 128, 160]);
    assert.deepEqual(loaded, ["/suites/a.zip", "/suites/b.zip", "/suites/a.zip"]);
  } finally {
    await page.close();
  }
});

test("rapid OK presses do not call the listener of a closed game menu", { timeout: 20_000 }, async () => {
  const page = await openPlayer();
  try {
    await launch(page, "Probe A");
    await page.waitForFunction(() => document.querySelector("#canvas").width === 176);
    // Send both taps in one browser turn, before the emulator can consume either.
    await page.evaluate(() => {
      for (const type of ["keydown", "keyup", "keydown", "keyup"]) {
        document.dispatchEvent(new KeyboardEvent(type, { key: "Enter", code: "Enter", bubbles: true, cancelable: true }));
      }
    });
    await gameFrame(page, [32, 80, 160]);
    await page.keyboard.press("ArrowLeft");
    await gameFrame(page, [160, 32, 64]);
    await page.locator('button[data-key="SOFT2"]').click();
    await page.locator("#library-view").waitFor({ state: "visible" });
    assert.deepEqual(dialogsByPage.get(page), []);
  } finally {
    await page.close();
  }
});

test("expanded menus repaint immediately and zoom changes presentation without resizing the game", { timeout: 30_000 }, async () => {
  const page = await openPlayer();
  const canvas = page.locator("#canvas");
  const zoom = page.locator("#screen-zoom");
  const expand = page.locator("#screen-expand");
  const width = (expected) => page.waitForFunction((size) => document.querySelector("#canvas").width === size, expected);
  const checkLayout = async (expectedWidth, expectedHeight) => {
    await page.evaluate(() => new Promise((done) => requestAnimationFrame(done)));
    const box = await canvas.boundingBox();
    assert.ok(Math.abs(box.width - expectedWidth) < 1, `canvas width ${box.width}, expected ${expectedWidth}`);
    assert.ok(Math.abs(box.x + box.width / 2 - 450) < 1);
    assert.ok(Math.abs(box.height - expectedHeight) < 1);
  };
  const closeSettings = () => page.getByRole("button", { name: "Close", exact: true }).click();
  try {
    await launch(page, "Probe A");
    await width(176);
    await checkLayout(352, 288);

    await page.locator("#app-settings").click();
    await expand.uncheck();
    await width(101);
    await checkLayout(202, 128);
    await zoom.focus();
    await page.keyboard.press("Home");
    assert.equal(await zoom.inputValue(), "50");
    await checkLayout(101, 64);
    await expand.check();
    await width(176);
    await checkLayout(176, 144);
    await closeSettings();

    await page.keyboard.press("Enter");
    await gameFrame(page, [32, 80, 160]);
    await checkLayout(101, 64);
    await page.locator("#app-settings").click();
    await expand.uncheck();
    await closeSettings();
    await gameFrame(page, [32, 80, 160]);
    await page.reload();

    await launch(page, "Probe A");
    await page.waitForFunction(() => {
      const canvas = document.querySelector("#canvas");
      const pixel = canvas.getContext("2d").getImageData(0, 0, 1, 1).data;
      return canvas.width === 101 && [32, 80, 160].some((value, index) => Math.abs(pixel[index] - value) > 2);
    });
    await checkLayout(101, 64);
    await page.locator("#app-settings").click();
    assert.equal(await zoom.inputValue(), "50");
    assert.equal(await expand.isChecked(), false);
    await page.setViewportSize({ width: 375, height: 480 });
    await zoom.focus();
    await page.keyboard.press("End");
    await closeSettings();
    await page.keyboard.press("Enter");
    await gameFrame(page, [64, 128, 160]);
    const limits = await page.evaluate(() => {
      const frame = document.querySelector("#canvas").getBoundingClientRect();
      const keypad = document.querySelector('button[data-key="#"]').getBoundingClientRect();
      return { left: frame.left, right: frame.right, keypadBottom: keypad.bottom, width: innerWidth, height: innerHeight };
    });
    assert.ok(limits.left >= 0 && limits.right <= limits.width);
    assert.ok(limits.keypadBottom <= limits.height, "on-screen keys stay visible at maximum zoom");
  } finally {
    await page.close();
  }
});
