import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { chromium } from "playwright-core";

const version = JSON.parse(readFileSync(new URL("../package.json", import.meta.url))).version;
const browser = await chromium.launch({channel:"chrome"});
try {
  const page = await browser.newPage();
  page.setDefaultTimeout(5000);
  const issues = [];
  page.on("pageerror", err => issues.push(err.message));
  page.on("request", request => {
    if (/^https?:/.test(request.url())) issues.push(request.url());
  });
  await page.goto(new URL("../docs/trial.html", import.meta.url).href);
  assert((await page.title()).includes(version));
  assert((await page.innerText("header")).includes(version));
  const fields = ["tracked","accepted","received","total"];
  for (const [values, message] of [
    [[3,1,1,3], "计数一致"],
    [[3,2,2,3], "计数一致"],
    [[2,1,1,2], "计入不足"],
    [[4,1,1,4], "多计"],
    [[3,0,0,0], "受理张数"],
    [[3,2,1,2], "受理与收卡"],
    [[3,2,2,2], "合计不符"],
    [[3,1,1,-1], "非负整数"],
    [[3,1,1,""], "填完"],
  ]) {
    for (const [k, value] of values.entries()) {
      await page.fill("#"+fields[k], String(value));
    }
    assert((await page.innerText("#counts")).includes(message), values.join(","));
  }
  await page.fill("#total", "3");
  await page.getByLabel("计数及隐私").selectOption("通过");
  const [download] = await Promise.all([page.waitForEvent("download"), page.click("#save")]);
  const report = readFileSync(await download.path(), "utf8");
  assert(download.suggestedFilename().includes(version));
  assert(report.includes("Larky "+version));
  assert.match(report, /通过\s+计数及隐私/);
  assert.match(report, /计数一致/);
  assert.deepEqual(issues, []);
  console.log("OK: offline trial form, counts, version and text download");
} finally {
  await browser.close();
}
