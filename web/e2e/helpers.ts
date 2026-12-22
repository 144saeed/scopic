import { type Page, expect } from "@playwright/test";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { OUT } from "./global-setup";

export type Bundle = "folder" | "single";

export function bundleUrl(map: string, bundle: Bundle, route = "index"): string {
  return `${pathToFileURL(join(OUT, map, bundle, "index.html")).href}#/${route}`;
}

/** Open a Bundle at `route` and wait until the shell shows that Port at rest. */
export async function openMap(page: Page, map: string, bundle: Bundle, route = "index"): Promise<void> {
  await page.goto(bundleUrl(map, bundle, route));
  await atRest(page, route);
}

/** One layer, the Port's title shown, no transition running. */
export async function atRest(page: Page, route: string): Promise<void> {
  await expect(page).toHaveURL(new RegExp(`#/${route}$`));
  await expect(page.locator(".scop-layer")).toHaveCount(1);
  await expect(page.locator(`.scop-layer[data-active][data-port="${route}"] h1`)).toBeVisible();
}

export const activeTitle = (page: Page) => page.locator(".scop-layer[data-active] h1.sc-port-title");
export const liveRegion = (page: Page) => page.locator('.sc-topbar [aria-live="polite"]');
export const zoomCard = (page: Page, target: string) =>
  page.locator(`.scop-layer[data-active] a.sc-portal-card[data-target-port="${target}"]`);

/** Durations of `scopic:transition` measures (ms), in order. */
export async function transitionTimes(page: Page): Promise<number[]> {
  return page.evaluate(() =>
    performance.getEntriesByName("scopic:transition").map((e) => e.duration),
  );
}

export interface Recorded {
  /** "transform" and/or "opacity". */
  kinds: string[];
  /** Longest planned animation (delay + duration), ms. */
  longest: number;
}

/** Animations seen while `action` runs: their kinds and the longest planned timing. */
export async function recordAnimations(page: Page, action: () => Promise<void>): Promise<Recorded> {
  await page.evaluate(() => {
    const w = window as unknown as { __rec: { kinds: Set<string>; longest: number; stop: boolean } };
    w.__rec = { kinds: new Set(), longest: 0, stop: false };
    const poll = (): void => {
      for (const a of document.getAnimations()) {
        const effect = a.effect as KeyframeEffect | null;
        const frames = effect?.getKeyframes() ?? [];
        const t = frames.some((f) => typeof f.transform === "string" && f.transform !== "none");
        w.__rec.kinds.add(t ? "transform" : "opacity");
        const timing = effect?.getComputedTiming();
        const total = Number(timing?.delay ?? 0) + Number(timing?.activeDuration ?? 0);
        w.__rec.longest = Math.max(w.__rec.longest, total);
      }
      if (!w.__rec.stop) requestAnimationFrame(poll);
    };
    requestAnimationFrame(poll);
  });
  await action();
  await page.waitForTimeout(500);
  return page.evaluate(() => {
    const w = window as unknown as { __rec: { kinds: Set<string>; longest: number; stop: boolean } };
    w.__rec.stop = true;
    return { kinds: [...w.__rec.kinds], longest: w.__rec.longest };
  });
}

const require = createRequire(import.meta.url);
const AXE = readFileSync(require.resolve("axe-core/axe.min.js"), "utf8");

/** Serious and critical axe-core violations on the current page (WCAG 2 A/AA). */
export async function axeViolations(page: Page): Promise<string[]> {
  await page.addScriptTag({ content: AXE });
  return page.evaluate(async () => {
    const axe = (window as unknown as { axe: { run: (c: Document, o: object) => Promise<{ violations: { id: string; impact: string; nodes: { target: string[] }[] }[] }> } }).axe;
    const r = await axe.run(document, { runOnly: ["wcag2a", "wcag2aa"] });
    return r.violations
      .filter((v) => v.impact === "serious" || v.impact === "critical")
      .map((v) => `${v.impact} ${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
  });
}

/** Console errors and uncaught exceptions, collected for the whole test. */
export function collectErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  page.on("pageerror", (e) => errors.push(String(e)));
  return errors;
}
