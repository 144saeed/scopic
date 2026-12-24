/**
 * §17.4 E2E rows: zoom, Up vs Back, interrupt, reduced motion, keyboard-only,
 * screen-reader text, `file://`, embed isolation, axe-core.
 */
import { expect, test } from "@playwright/test";
import {
  activeTitle,
  atRest,
  axeViolations,
  collectErrors,
  liveRegion,
  openMap,
  recordAnimations,
  transitionTimes,
  zoomCard,
} from "./helpers";

const ROOT_TITLE = "Heat Equation, End to End";

test.describe("showcase, single file", () => {
  test("zoom in and out: URL, breadcrumb, focus, one layer, ≤ 300 ms (MG-1)", async ({ page }) => {
    const errors = collectErrors(page);
    await openMap(page, "showcase", "single");
    const zoomIn = await recordAnimations(page, () => zoomCard(page, "implementation").click());
    await atRest(page, "implementation");
    await expect(page.locator(".sc-crumb-active")).toHaveText("The Implementation");
    await expect(activeTitle(page)).toBeFocused();

    const zoomOut = await recordAnimations(page, () => page.keyboard.press("Backspace"));
    await atRest(page, "index");
    await expect(page.locator(".sc-crumb-active")).toHaveText(ROOT_TITLE);
    // Focus is back inside the parent, not lost to <body>.
    expect(await page.evaluate(() => !!document.activeElement?.closest(".scop-layer[data-active]"))).toBe(true);

    // MG-1: every planned animation is at most 300 ms …
    for (const r of [zoomIn, zoomOut]) {
      expect(r.kinds).toContain("transform");
      expect(r.longest).toBeGreaterThan(0);
      expect(r.longest).toBeLessThanOrEqual(300);
    }
    // … and the measured transition (layer swap to settled) stays close to it. The
    // slack covers the first frame and the settle callback on slow CI runners.
    const times = await transitionTimes(page);
    expect(times).toHaveLength(2);
    for (const t of times) expect(t).toBeLessThanOrEqual(300 + 150);
    expect(errors).toEqual([]);
  });

  test("Up vs Back after a teleport (MG-5)", async ({ page }) => {
    await openMap(page, "showcase", "single", "implementation");
    // A see-also card on `implementation` teleports to `numerics`.
    await page.locator('.scop-layer[data-active] a.sc-portal-card[data-target-port="numerics"]').click();
    await atRest(page, "numerics");
    await expect(liveRegion(page)).toHaveText(/^Jumped to The Numerics — related \(see-also\)\./);

    await page.keyboard.press("Alt+ArrowLeft");
    await atRest(page, "implementation");
    await expect(liveRegion(page)).toHaveText("Back to The Implementation.");

    await page.keyboard.press("Alt+ArrowRight");
    await atRest(page, "numerics");
    await page.keyboard.press("Backspace"); // Up: the target's parent, not the origin
    await atRest(page, "index");
    await expect(liveRegion(page)).toHaveText(`Went up to ${ROOT_TITLE}.`);
  });

  test("interrupt: Backspace mid zoom-in settles, then zooms out (MG-1)", async ({ page }) => {
    await openMap(page, "showcase", "single");
    await zoomCard(page, "implementation").click();
    await page.keyboard.press("Backspace"); // while the zoom-in runs
    await atRest(page, "index");
    const stray = await page.evaluate(() =>
      [...document.querySelectorAll<HTMLElement>(".scop-layer")].map((l) => l.style.transform),
    );
    expect(stray).toEqual([""]);
  });

  test("reduced motion: crossfade only, no transform animations (MG-2)", async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
    await openMap(page, "showcase", "single");
    const reduced = await recordAnimations(page, () => zoomCard(page, "implementation").click());
    await atRest(page, "implementation");
    expect(reduced.kinds).toEqual(["opacity"]);

    // The in-app setting overrides the system preference.
    await page.keyboard.press("?");
    await page.locator('dialog.sc-help input[value="full"]').check();
    await page.keyboard.press("Escape");
    const full = await recordAnimations(page, () => page.keyboard.press("Backspace"));
    await atRest(page, "index");
    expect(full.kinds).toContain("transform");
  });

  test("keyboard only: root → child → diagram node → up → home (MG-3)", async ({ page }) => {
    await openMap(page, "showcase", "single");
    const focusOn = async (selector: string): Promise<void> => {
      for (let i = 0; i < 80; i++) {
        if (await page.evaluate((s) => !!document.activeElement?.matches(s), selector)) return;
        await page.keyboard.press("Tab");
      }
      throw new Error(`Tab never reached ${selector}`);
    };
    await focusOn('.scop-layer[data-active] a.sc-portal-card[data-target-port="implementation"]');
    await page.keyboard.press("Enter");
    await atRest(page, "implementation");
    // A Mermaid node bound as a diagram portal (D-12) is a link in the tab order.
    await focusOn('.scop-layer[data-active] .sc-dp-node[data-target-port="time-loop"]');
    await page.keyboard.press("Enter");
    await atRest(page, "time-loop");
    await page.keyboard.press("u");
    await atRest(page, "implementation");
    await page.keyboard.press("Home");
    await atRest(page, "index");
  });

  test("screen reader: the live region says what §12.9 says (MG-8)", async ({ page }) => {
    await openMap(page, "showcase", "single");
    await zoomCard(page, "implementation").click();
    await atRest(page, "implementation");
    await expect(liveRegion(page)).toHaveText(
      `Entered The Implementation, inside ${ROOT_TITLE}. 1 section.`,
    );
    await page.keyboard.press("Backspace");
    await atRest(page, "index");
    await expect(liveRegion(page)).toHaveText(`Went up to ${ROOT_TITLE}.`);
    await page.keyboard.press("Alt+ArrowLeft");
    await atRest(page, "implementation");
    await expect(liveRegion(page)).toHaveText("Back to The Implementation.");
  });

  test("embeds cannot reach the shell (§11.9)", async ({ page }) => {
    await openMap(page, "showcase", "single", "stability");
    const frame = page.frameLocator(".scop-layer[data-active] iframe.sc-embed-frame");
    await expect(frame.locator("body")).toBeVisible();
    const handle = await page.locator(".scop-layer[data-active] iframe.sc-embed-frame").elementHandle();
    const inner = await handle!.contentFrame();
    const probe = await inner!.evaluate(() => {
      const r: Record<string, string> = {};
      try {
        r.parent = String(window.parent.document.title);
      } catch (e) {
        r.parent = `threw ${(e as Error).name}`;
      }
      try {
        r.storage = String(window.localStorage.length);
      } catch (e) {
        r.storage = `threw ${(e as Error).name}`;
      }
      r.origin = window.origin;
      return r;
    });
    expect(probe.parent).toMatch(/^threw/);
    expect(probe.storage).toMatch(/^threw/);
    expect(probe.origin).toBe("null");
  });
});

test.describe("axe-core: no serious or critical violations (NFR-12)", () => {
  for (const map of ["showcase", "golden-path"]) {
    test(`${map}: every Port`, async ({ browser }) => {
      // The Bundle's CSP would refuse the injected axe script; the page is unchanged.
      const context = await browser.newContext({ bypassCSP: true });
      const page = await context.newPage();
      await openMap(page, map, "single");
      const ports = await page.evaluate(() => {
        const bundle = JSON.parse(document.getElementById("scopic-bundle")!.textContent!) as {
          manifest: { ports: { id: string }[] };
        };
        return bundle.manifest.ports.map((p) => p.id);
      });
      const found: string[] = [];
      for (const id of ports) {
        await openMap(page, map, "single", id);
        // Lazy blocks (plots, diagrams) hydrate near the viewport: bring them in.
        await page.evaluate(() =>
          document.querySelector(".scop-layer[data-active]")!.scrollTo(0, 1e6),
        );
        await page.waitForTimeout(800);
        for (const v of await axeViolations(page)) found.push(`${id}: ${v}`);
      }
      expect(found).toEqual([]);
      await context.close();
    });
  }
});

test.describe("file:// in every browser @cross", () => {
  test("single file opens and navigates @cross", async ({ page }) => {
    const errors = collectErrors(page);
    await openMap(page, "showcase", "single");
    await zoomCard(page, "physics").click();
    await atRest(page, "physics");
    await expect(activeTitle(page)).toHaveText("The Physics");
    await page.keyboard.press("Backspace");
    await atRest(page, "index");
    expect(errors).toEqual([]);
  });
});

test.describe("a phone (WebKit, touch) @mobile", () => {
  test("tap in, tap Up, tap in again, tap a diagram box @mobile", async ({ page }) => {
    const errors = collectErrors(page);
    const notes: string[] = [];
    page.on("console", (m) => {
      if (m.text().startsWith("ScOpic:")) notes.push(m.text());
    });
    await openMap(page, "showcase", "single");
    for (const target of ["physics", "numerics"]) {
      await zoomCard(page, target).tap();
      await atRest(page, target);
      await page.locator(".sc-up-btn").tap();
      await atRest(page, "index");
    }
    const box = page.locator('.scop-layer[data-active] [data-nav][data-href="#/implementation"]');
    await box.first().tap();
    await atRest(page, "implementation");
    await page.locator(".sc-up-btn").tap();
    await atRest(page, "index");
    // A settled-by-guard transition is not an error, but the log should say so.
    for (const n of notes) test.info().annotations.push({ type: "shell", description: n });
    expect(errors).toEqual([]);
  });

  test("the top bar stays one line, three levels down @mobile", async ({ page }) => {
    await openMap(page, "showcase", "single");
    await zoomCard(page, "physics").tap();
    await atRest(page, "physics");
    await zoomCard(page, "boundary-conditions").tap();
    await atRest(page, "boundary-conditions");
    const bar = page.locator(".sc-topbar");
    const up = await page.locator(".sc-up-btn").boundingBox();
    const box = await bar.boundingBox();
    // One row: no taller than its tallest control plus padding.
    expect(box!.height).toBeLessThanOrEqual(up!.height + 24);
    // The root stands in for the (hidden, identical) map title; the middle level is hidden.
    expect(await page.locator(".sc-crumb:visible").allTextContents()).toEqual([ROOT_TITLE, await page.locator(".sc-crumb-active").textContent()]);
  });
});

test("static folder opens from file:// with JSONP shards (§11.2)", async ({ page }) => {
  const errors = collectErrors(page);
  const requests: string[] = [];
  page.on("request", (r) => requests.push(r.resourceType()));
  await openMap(page, "showcase", "folder");
  await zoomCard(page, "implementation").click();
  await atRest(page, "implementation");
  expect(requests).not.toContain("fetch");
  expect(requests).not.toContain("xhr");
  expect(errors).toEqual([]);
});
