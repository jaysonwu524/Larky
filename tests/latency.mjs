import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { chromium } from "playwright-core";

const browser = await chromium.launch({ channel: "chrome" });
try {
  const page = await browser.newPage({ viewport: { width: 980, height: 800 } });
  page.setDefaultTimeout(5000);
  const issues = [];
  page.on("pageerror", e => issues.push(e.message));
  page.on("request", r => { if (!r.url().startsWith("file:")) issues.push(r.url()); });
  await page.goto(new URL("../docs/latency.html", import.meta.url).href);
  const text = id => page.innerText("#" + id);
  const version = JSON.parse(readFileSync(new URL("../package.json", import.meta.url))).version;
  assert((await page.innerText("header")).includes(version));
  if (process.env.PREVIEW_DIR) await page.screenshot({ path: process.env.PREVIEW_DIR + "/desktop.png" });
  await page.click("#timer");
  assert(await page.isDisabled("#from"));
  await page.click("#cancel");
  assert.equal(await text("number"), "0 / 50");
  await page.click("#timer");
  await page.click("#timer");
  assert.equal(await text("number"), "1 / 50");
  await page.click("#edit summary");
  const fifty = "25 ".repeat(47) + "60，61\n75";
  await page.fill("#samples", fifty);
  assert.equal(await text("p95"), "60 秒");
  assert.equal(await text("status"), "本组送达样本达标");
  await page.fill("#samples", fifty.replace("60", "60.01"));
  assert.match(await text("status"), /超过/);
  await page.fill("#samples", "25 ".repeat(49));
  assert.match(await text("status"), /还需 1 次/);
  await page.fill("#samples", fifty);
  await page.selectOption("#from", "B");
  assert(await page.isDisabled("#timer"));
  await page.selectOption("#to", "A");
  assert.equal(await text("number"), "0 / 50");
  await page.fill("#samples", "30 ".repeat(47));
  for (const flag of "漏重错") await page.click('[data-result="'+flag+'"]');
  assert.equal(await text("errors"), "3");
  assert.match(await text("status"), /未达标.*漏报 1，重复 1，错投 1/);
  await page.selectOption("#os", { index: 1 });
  assert.equal(await text("number"), "0 / 50");
  for (const invalid of ["-1", "86401", "NaN", "a name", "3.1234"]) {
    await page.fill("#samples", invalid);
    assert(await page.isDisabled("#download"));
    assert(await page.isDisabled("#to"));
    assert.equal(await text("p95"), "—");
  }
  await page.fill("#samples", "55");
  await page.selectOption("#os", { index: 0 });
  assert.equal(await text("errors"), "3");
  const [file] = await Promise.all([page.waitForEvent("download"), page.click("#download")]);
  const report = readFileSync(await file.path(), "utf8");
  assert(file.suggestedFilename().includes(version) && report.includes(version));
  assert.match(report, /A → B\n50 次 · P95 60 秒 · 本组送达样本达标/);
  assert.match(report, /B → A\n50 次 · P95 30 秒 · 未达标/);
  assert.match(report, /Windows · x64  B → A\n1 次 · P95 55 秒/);
  assert(!report.includes("a name"));
  for (const width of [390, 320]) {
    await page.setViewportSize({ width, height: 840 });
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    if (process.env.PREVIEW_DIR) await page.screenshot({ path: process.env.PREVIEW_DIR + "/" + width + ".png", fullPage: true });
  }
  assert.deepEqual(issues, []);
  console.log("OK: offline timer, nearest-rank P95, failures, device and route isolation, mobile layout and report");
} finally {
  await browser.close();
}
