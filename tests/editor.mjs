import { chromium } from "playwright";
import { createServer } from "vite";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const server = await createServer({
  server: { port: 0, host: "127.0.0.1", strictPort: false },
});
await server.listen();
let browser;
try {
  browser = await chromium.launch({
    channel:
      process.env.BROWSER_CHANNEL ||
      (process.platform === "win32" ? "msedge" : undefined),
  });
  const page = await browser.newPage({
    viewport: { width: 1240, height: 820 },
    permissions: ["clipboard-read", "clipboard-write"],
  });
  page.setDefaultTimeout(12000);
  const errors = [];
  page.on("pageerror", (err) => errors.push(err));
  await page.goto(server.resolvedUrls.local[0]);
  const art = page.locator(".art canvas");
  const output = page.locator("canvas[data-output]");
  await art.waitFor();
  await page.getByText("3 secrets redacted").waitFor();
  if (process.env.REDAN_PREVIEW) {
    await page.screenshot({ path: process.env.REDAN_PREVIEW });
  }
  for (const [width, height] of [
    [850, 600],
    [1024, 768],
    [1536, 900],
    [1240, 820],
  ]) {
    await page.setViewportSize({ width, height });
    await page.waitForFunction(() => {
      const r = document.querySelector(".art canvas").getBoundingClientRect();
      return (
        r.width > 200 &&
        r.top >
          document.querySelector(".toolbar").getBoundingClientRect().bottom &&
        r.bottom <
          document.querySelector(".zoom").getBoundingClientRect().top &&
        r.right < window.innerWidth
      );
    });
  }
  const click = (name) =>
    page.getByRole("button", { name, exact: true }).click();
  const toggle = (name) => page.getByRole("switch", { name }).click();
  const preview = () => output.evaluate((el) => el.toDataURL());
  const original = await preview();
  const initialBox = await art.boundingBox();
  await art.click({
    position: {
      x: (initialBox.width * 540) / 1440,
      y: (initialBox.height * 390) / 1004,
    },
  });
  await page.getByText("2 secrets redacted").waitFor({ timeout: 3000 });
  await page.keyboard.press("Control+z");
  assert.equal(await preview(), original);
  await page.keyboard.press("Control+y");
  assert.notEqual(await preview(), original);
  await page.keyboard.press("Control+z");
  await click("3 secrets redacted");
  for (const kind of ["Pill", "Mosaic", "Blackout"]) {
    await click(kind);
    const invariant = await page.evaluate(async (style) => {
      const { canvas, render } = await import("/src/canvas/render.ts");
      const { initial, empty } = await import("/src/model.ts");
      const image = canvas(93, 73),
        el = canvas(1, 1),
        c = image.getContext("2d");
      const hits = [{ x: 16, y: 13, width: 55, height: 37, kind: "EMAIL" }];
      function draw(color, disabled = []) {
        c.fillStyle = color;
        c.fillRect(16, 13, 55, 37);
        render(
          el,
          { image, hits },
          { ...initial, style },
          { ...empty, disabled },
          false,
        );
        return el.toDataURL();
      }
      return (
        draw("red") === draw("blue") && draw("red", [0]) !== draw("blue", [0])
      );
    }, kind);
    assert.ok(invariant, kind + " leaked source pixels");
  }
  await toggle("Strict mode");
  await click("Frame");
  await toggle("Frame");
  await page.keyboard.press("Escape");
  assert.deepEqual(
    await output.evaluate((c) => [c.width, c.height]),
    [1200, 764],
  );
  async function drag(x, y, endX, endY) {
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(endX, endY, { steps: 4 });
    await page.mouse.up();
  }
  const raw = await preview();
  const box = await art.boundingBox(),
    z = box.width / 1200;
  const x = box.x + 450 * z,
    y = box.y + 277 * z;
  await drag(x, y, x + 30, y + 40);
  assert.notEqual(await preview(), raw);
  const handle = await page.locator(".corner.se").boundingBox();
  const moved = await preview();
  await drag(handle.x + 5, handle.y + 5, handle.x + 34, handle.y + 34);
  assert.notEqual(await preview(), moved);
  await page.keyboard.press("Control+z");
  assert.equal(await preview(), moved);
  await page.keyboard.press("Control+z");
  assert.equal(await preview(), raw);
  await click("Crop");
  await drag(box.x + 50, box.y + 40, box.x + 610, box.y + 490);
  assert.ok(
    await page.getByRole("button", { name: "Copy image" }).isDisabled(),
  );
  if (process.env.REDAN_PREVIEW)
    await page.screenshot({
      path: process.env.REDAN_PREVIEW.replace("preview.png", "crop.png"),
    });
  await click("Apply crop");
  const size = await output.evaluate((c) => [c.width, c.height]);
  assert.ok(Math.abs(size[0] - 560 / z) < 3 && Math.abs(size[1] - 450 / z) < 3);
  assert.deepEqual(
    await output.evaluate((c) =>
      Array.from(c.getContext("2d").getImageData(400, 225, 1, 1).data),
    ),
    [0, 0, 0, 255],
  );
  await page.keyboard.press("Control+z");
  assert.equal(await preview(), raw);
  await page.keyboard.press("Control+y");
  assert.deepEqual(await output.evaluate((c) => [c.width, c.height]), size);
  await page.keyboard.press("Control+z");
  await click("Crop");
  await drag(box.x + 15, box.y + 24, box.x + 240, box.y + 260);
  await page.keyboard.press("Escape");
  assert.equal(await preview(), raw);
  for (const tool of ["Redact", "Arrow", "Box"]) {
    const before = await preview();
    await click(tool);
    const box = await art.boundingBox();
    await page.mouse.move(box.x + 40, box.y + 50);
    await page.mouse.down();
    await page.mouse.move(box.x + 198, box.y + 138);
    await page.mouse.up();
    assert.notEqual(await preview(), before);
    if (tool === "Redact") {
      const created = await preview();
      await drag(box.x + 100, box.y + 80, box.x + 230, box.y + 80);
      assert.notEqual(await preview(), created);
      await page.keyboard.press("Control+z");
      assert.equal(await preview(), created);
    }
    await page.keyboard.press("Control+z");
    assert.equal(await preview(), before);
  }
  await click("Copy image");
  await page.getByText("Copied to clipboard").waitFor({ timeout: 4000 });
  assert.deepEqual(
    await page.evaluate(async () => {
      const [item] = await navigator.clipboard.read();
      const image = await createImageBitmap(await item.getType("image/png"));
      const ctx = document.createElement("canvas").getContext("2d");
      ctx.drawImage(image, -460, -268);
      return [image.width, image.height, ...ctx.getImageData(0, 0, 1, 1).data];
    }),
    [1200, 764, 0, 0, 0, 255],
  );
  const download = page.waitForEvent("download");
  await click("Save PNG");
  const bytes = await readFile(await (await download).path());
  assert.equal(bytes.toString("base64"), (await preview()).split(",")[1]);
  await click("Settings");
  await click("Gruvbox");
  await toggle("Global shortcut");
  await click("Detection");
  await page.getByLabel("Email addresses").uncheck();
  await click("Save settings");
  await click("Settings");
  assert.equal(
    await page.locator(".app").getAttribute("data-theme"),
    "Gruvbox",
  );
  assert.equal(
    await page
      .getByRole("switch", { name: "Global shortcut" })
      .getAttribute("aria-checked"),
    "false",
  );
  await click("Catppuccin");
  await click("Detection");
  assert.equal(await page.getByLabel("Email addresses").isChecked(), false);
  await click("Save settings");
  await click("Screenshot folder");
  await page.getByText("Ask each time").waitFor();
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+1");
  assert.equal((await art.boundingBox()).width, 1200);
  await page.keyboard.press("Control+0");
  await click("Select");
  await page.getByRole("status").waitFor({ state: "hidden" });
  await page.mouse.move(0, 0);
  if (process.env.REDAN_PREVIEW)
    await page.screenshot({
      path: process.env.REDAN_PREVIEW.replace("preview.png", "catppuccin.png"),
    });
  const highDpi = await browser.newPage({
    viewport: { width: 1240, height: 760 },
    deviceScaleFactor: 1.5,
  });
  await highDpi.goto(server.resolvedUrls.local[0]);
  await highDpi.getByText("3 secrets redacted").waitFor();
  await highDpi.keyboard.press("Control+1");
  await highDpi.waitForFunction(
    () =>
      Math.abs(
        document.querySelector(".art canvas").getBoundingClientRect().width *
          devicePixelRatio -
          1440,
      ) < 0.1,
  );
  const dimensions = await highDpi
    .locator(".art canvas")
    .evaluate((c) => [c.width, c.height]);
  assert.deepEqual(dimensions, [1440, 1004]);
  await highDpi.keyboard.press("Control+0");
  await highDpi.waitForFunction(
    () => document.querySelector(".art canvas").width < 1440,
  );
  assert.equal(
    await highDpi.locator("[data-output]").evaluate((c) => c.width),
    1440,
  );
  await highDpi.close();

  // Exercise the editor's native command boundary without accessing the host clipboard.
  await page.addInitScript(() => {
    const events = new Map();
    window.__TAURI_INTERNALS__ = {
      transformCallback: (callback) => callback,
      invoke: async (command, args) => {
        switch (command) {
          case "plugin:event|listen":
            events.set(args.event, args.handler);
            return events.size;
          case "preferences": {
            const { defaults } = await import("/src/model.ts");
            return [
              JSON.parse(sessionStorage.getItem("preferences")) ?? defaults,
              true,
              true,
            ];
          }
          case "configure":
            sessionStorage.setItem(
              "preferences",
              JSON.stringify(args.settings),
            );
            return;
          case "sanitize":
            events.get("sanitize-result")({ payload: "2" });
            return;
          case "scan":
            return [];
          default:
            throw new Error("Unexpected command " + command);
        }
      },
    };
  });
  await page.reload();
  await page.getByText("3 secrets redacted").waitFor();
  await click("Capture");
  await click("Sanitize clipboard");
  await page.getByText("Clipboard updated · 2 areas masked").waitFor();
  await click("Frame");
  await page.getByLabel("Padding").fill("56");
  await page.keyboard.press("Escape");
  await page.waitForFunction(
    () => JSON.parse(sessionStorage.getItem("preferences"))?.pad === 56,
  );
  await click("Settings");
  await toggle("Sanitize clipboard shortcut");
  await click("Save settings");
  await page.reload();
  await page.waitForFunction(
    () => document.querySelector("[data-output]")?.width === 1312,
  );
  await click("Settings");
  assert.equal(
    await page
      .getByRole("switch", { name: "Sanitize clipboard shortcut" })
      .getAttribute("aria-checked"),
    "false",
  );
  await click("Close");
  const fixture = await readFile("tests/email.png");
  await page.locator("input[type=file]").setInputFiles("tests/email.png");
  await page.waitForFunction(
    (width) => document.querySelector("[data-output]")?.width === width,
    fixture.readUInt32BE(16) + 112,
  );
  assert.equal(
    await output.evaluate((c) => c.height),
    fixture.readUInt32BE(20) + 112,
  );
  assert.deepEqual(errors, []);
  console.log(
    "Passed layout, redactions, history, crop, high-DPI, preferences, clipboard and PNG checks",
  );
} finally {
  await browser?.close();
  await server.close();
}
