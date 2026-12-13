import { chromium } from "playwright-core";
import assert from "node:assert/strict";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { mkdtemp } from "node:fs/promises";
const dir = await mkdtemp(join(tmpdir(), "rangerate-"));
const key = process.env.UNDETECT_KEY;
assert(key);
const browser = await chromium
  .connectOverCDP(
    "ws://localhost:9706/launch/rr-" +
      Date.now() +
      "?key=" +
      encodeURIComponent(key),
  )
  .catch(() => {
    throw Error("CDP connection failed");
  });
const context = browser.contexts()[0];
const har = join(dir, "test.har");
let harId;
try {
  harId = await context.tracing._recordIntoHAR(har, undefined, {
    updateContent: "embed",
    updateMode: "full",
  });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.setDefaultTimeout(6000);
  const base = `http://127.0.0.1:${Number(process.argv[2] ?? 8787)}`;
  await page.route(base + "/**", async (route) =>
    route.fulfill({ response: await page.request.get(route.request().url()) }),
  );
  await page.goto(base);
  const click = (name) =>
    page.getByRole("button", { name, exact: true }).click();
  await page.getByText("Synthetic", { exact: true }).waitFor();
  const preview = await context.newPage();
  await preview.route(base + "/**", async (route) =>
    route.fulfill({
      response: await preview.request.get(route.request().url()),
    }),
  );
  for (const width of [1440, 390]) {
    await preview.setContent(
      '<iframe src="' +
        base +
        '" style="width:' +
        width +
        'px;height:960px;border:none"></iframe>',
    );
    const frame = preview.frames()[1];
    await frame.getByText("Synthetic", { exact: true }).waitFor();
    const dimensions = await frame.evaluate(() => [
      innerWidth,
      document.documentElement.scrollWidth -
        document.documentElement.clientWidth,
    ]);
    assert.deepEqual(dimensions, [width, 0]);
    await preview
      .locator("iframe")
      .screenshot({ path: join(dir, width + ".png") });
  }
  await preview.close();
  await click("First frame");
  await click("Play");
  await page.waitForTimeout(400);
  await click("Pause");
  assert(+(await page.locator("[type=range]").inputValue()) > 0);
  await click("Spectrum");
  await page.locator(".water canvas").click();
  for (const tab of [
    "Station",
    "Orbital",
    "Experiments",
    "Archive",
    "synthetic/demo.json",
  ])
    await click(tab);
  await page.locator("[type=file]").setInputFiles({
    name: "bad.json",
    mimeType: "application/json",
    buffer: Buffer.from("{}"),
  });
  await page.getByRole("alert").waitFor();
  assert.deepEqual(errors, []);
  console.log("Replay checks passed", dir);
} finally {
  try {
    await context.tracing._exportHAR(harId);
  } finally {
    await browser.close();
  }
}
