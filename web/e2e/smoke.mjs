// §16.7 release smoke test: open a Bundle from file:// and zoom into one child Port.
//
//   node e2e/smoke.mjs <path/to/index.html> [child-port-id]
//
// Exits 0 when the root Port shows, a zoom card opens the child and nothing logs an
// error. Uses Playwright's Chromium (SCOPIC_E2E_CHROME for an installed Chrome).
import { chromium } from "@playwright/test";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [file, child] = process.argv.slice(2);
if (!file) {
  console.error("usage: node e2e/smoke.mjs <index.html> [child-port-id]");
  process.exit(2);
}
const exe = process.env.SCOPIC_E2E_CHROME;
const browser = await chromium.launch(exe ? { executablePath: exe, args: ["--no-sandbox"] } : {});
const errors = [];
try {
  const page = await browser.newPage();
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto(`${pathToFileURL(resolve(file)).href}#/index`);
  await page.locator(".scop-layer[data-active] h1").waitFor();
  const card = child
    ? page.locator(`.scop-layer[data-active] a.sc-portal-card[data-target-port="${child}"]`)
    : page.locator(".scop-layer[data-active] a.sc-portal-card[data-nav=zoom]").first();
  const target = await card.getAttribute("data-target-port");
  await card.click();
  await page.waitForURL(new RegExp(`#/${target}$`));
  await page.locator(`.scop-layer[data-active][data-port="${target}"] h1`).waitFor();
  if (errors.length) throw new Error(`console errors: ${errors.join(" | ")}`);
  console.log(`[OK] smoke: opened index, zoomed into ${target}`);
} finally {
  await browser.close();
}
