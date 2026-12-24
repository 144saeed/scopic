// §16.7 release smoke test: open a Bundle from file:// and zoom into one child Port.
//
//   node e2e/smoke.mjs <path/to/index.html> [child-port-id]
//
// Exits 0 when the root Port shows, a zoom card opens the child and nothing logs an
// error. Uses Playwright's Chromium (SCOPIC_E2E_CHROME for an installed Chrome). On
// failure it prints what the page logged and saves `smoke-failure.png` next to the
// Bundle.
import { chromium } from "@playwright/test";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [file, child] = process.argv.slice(2);
if (!file) {
  console.error("usage: node e2e/smoke.mjs <index.html> [child-port-id]");
  process.exit(2);
}
const exe = process.env.SCOPIC_E2E_CHROME;
const browser = await chromium.launch(exe ? { executablePath: exe, args: ["--no-sandbox"] } : {});
const errors = [];
const log = [];
const page = await browser.newPage();
page.on("console", (m) => {
  log.push(`[console.${m.type()}] ${m.text()}`);
  if (m.type() === "error") errors.push(m.text());
});
page.on("pageerror", (e) => {
  log.push(`[pageerror] ${e.stack ?? e}`);
  errors.push(String(e));
});
page.on("requestfailed", (r) => log.push(`[requestfailed] ${r.url()} ${r.failure()?.errorText}`));
try {
  const url = `${pathToFileURL(resolve(file)).href}#/index`;
  log.push(`[goto] ${url}`);
  await page.goto(url);
  await page.locator(".scop-layer[data-active] h1").waitFor({ timeout: 15_000 });
  const card = child
    ? page.locator(`.scop-layer[data-active] a.sc-portal-card[data-target-port="${child}"]`)
    : page.locator(".scop-layer[data-active] a.sc-portal-card[data-nav=zoom]").first();
  const target = await card.getAttribute("data-target-port");
  await card.click();
  await page.waitForURL(new RegExp(`#/${target}$`), { timeout: 15_000 });
  await page.locator(`.scop-layer[data-active][data-port="${target}"] h1`).waitFor({ timeout: 15_000 });
  if (errors.length) throw new Error(`console errors: ${errors.join(" | ")}`);
  console.log(`[OK] smoke: opened index, zoomed into ${target}`);
} catch (e) {
  console.error(`[FAIL] smoke: ${e instanceof Error ? e.message : e}`);
  console.error(log.join("\n"));
  const state = await page
    .evaluate(() => ({
      url: location.href,
      layers: [...document.querySelectorAll(".scop-layer")].map(
        (l) => `${l.getAttribute("data-port")}${l.hasAttribute("data-active") ? " (active)" : ""}`,
      ),
      body: document.body?.innerHTML.slice(0, 3000) ?? "(no body)",
    }))
    .catch((err) => ({ error: String(err) }));
  console.error(JSON.stringify(state, null, 2));
  await page
    .screenshot({ path: join(dirname(resolve(file)), "smoke-failure.png"), fullPage: true })
    .catch(() => {});
  process.exitCode = 1;
} finally {
  await browser.close();
}
