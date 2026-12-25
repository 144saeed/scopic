/**
 * §17.4 "Live update": editing a paragraph above the reader keeps the block they are
 * reading in place (±2 px) and leaves the zoom stack alone (§12.11).
 */
import { expect, test } from "@playwright/test";
import { type ChildProcess, spawn } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { REPO, scopicBin } from "./global-setup";
import { atRest } from "./helpers";

let server: ChildProcess | undefined;
let dir = "";
let url = "";

test.beforeAll(async () => {
  dir = mkdtempSync(join(tmpdir(), "scopic-e2e-"));
  cpSync(join(REPO, "examples", "showcase"), dir, { recursive: true });
  server = spawn(scopicBin(), ["--map", join(dir, ".scopic"), "serve", "--port", "0"], {
    stdio: ["ignore", "pipe", "pipe"],
  });
  url = await new Promise<string>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("scopic serve did not start")), 30_000);
    server!.stdout!.on("data", (chunk: Buffer) => {
      const m = /http:\/\/[^\s)]+/.exec(chunk.toString());
      if (m) {
        clearTimeout(timer);
        resolve(m[0]);
      }
    });
    server!.on("exit", (code) => reject(new Error(`scopic serve exited with ${code}`)));
  });
});

test.afterAll(() => {
  server?.kill();
  rmSync(dir, { recursive: true, force: true });
});

test("live update keeps the reading position and the zoom stack (§12.11)", async ({ page, browserName }) => {
  test.skip(browserName !== "chromium", "dev server behaviour is browser-independent");
  await page.goto(`${url}#/index`);
  await atRest(page, "index");
  await page.locator('.scop-layer[data-active] a.sc-portal-card[data-target-port="implementation"]').click();
  await atRest(page, "implementation");

  const layer = page.locator(".scop-layer[data-active]");
  const target = layer.locator(".sc-anchor", { hasText: "ftcs_step" }).first();
  const offset = () =>
    target.evaluate(
      (el) =>
        el.getBoundingClientRect().top -
        el.closest<HTMLElement>(".scop-layer")!.getBoundingClientRect().top,
    );
  /** The offset once layout has settled (runtimes, fonts, late hydration). */
  const settled = async (): Promise<number> => {
    let last = await offset();
    for (let same = 0, i = 0; same < 3 && i < 40; i++) {
      await page.waitForTimeout(150);
      const now = await offset();
      same = Math.abs(now - last) < 0.5 ? same + 1 : 0;
      last = now;
    }
    return last;
  };
  // Scroll so the block being read sits near the top of the Port, once diagrams and
  // math above it have their final height: scrolled earlier, it was pushed down again
  // and the reader was in fact above the edited paragraph (the old flaky failure).
  await settled();
  await target.evaluate((el) => {
    const l = el.closest<HTMLElement>(".scop-layer")!;
    l.scrollTop += el.getBoundingClientRect().top - l.getBoundingClientRect().top - 40;
  });
  const state = () =>
    layer.evaluate((l) => ({ scrollTop: l.scrollTop, height: l.scrollHeight }));
  const before = await settled();
  const stateBefore = await state();
  expect(before, "the block being read is near the top before the edit").toBeLessThan(100);
  const crumbs = await page.locator(".sc-crumb").allTextContents();

  // Lengthen a paragraph above the reader.
  const file = join(dir, ".scopic", "implementation.md");
  const text = readFileSync(file, "utf8");
  const added = "The grid is a plain struct. ".repeat(30);
  // Write the way editors save (temp file + rename), so the watcher never sees a
  // half-written file.
  writeFileSync(`${file}.tmp`, text.replace("The grid is a plain struct:", `${added}It is:`));
  renameSync(`${file}.tmp`, file);
  await expect(layer).toContainText("It is:", { timeout: 20_000 });

  const after = await settled();
  const stateAfter = await state();
  expect(
    Math.abs(after - before),
    `offset ${before} → ${after}; layer ${JSON.stringify(stateBefore)} → ${JSON.stringify(stateAfter)}`,
  ).toBeLessThanOrEqual(2);
  await expect(page).toHaveURL(/#\/implementation$/);
  expect(await page.locator(".sc-crumb").allTextContents()).toEqual(crumbs);
  await expect(page.locator(".scop-layer")).toHaveCount(1);
});
