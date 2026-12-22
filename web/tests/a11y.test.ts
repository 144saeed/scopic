// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import type { MapIR, PortIR } from "../src/ir/generated";
import { ScopicApp } from "../src/main";
import {
  loadMotionSetting,
  resetMotionSettingForTests,
  resolveMotion,
} from "../src/motion/prefs";
import { manifestOf } from "./fixtures";

const tick = (ms = 5) => new Promise((r) => setTimeout(r, ms));

function shard(id: string, text: string): PortIR {
  return {
    ir_version: "1.0.0",
    id,
    content_hash: text.padEnd(32, "0").slice(0, 32),
    title: [{ type: "text", text: id }],
    blocks: [{ id: "p-1", type: "paragraph", inlines: [{ type: "text", text }] }],
    bibliography: [],
    footnotes: [],
    diagnostics: [],
    source_path: `${id}.md`,
  };
}

const manifest: MapIR = manifestOf([["index", null, "Overview"]]);

async function mountApp(): Promise<{ el: HTMLElement; app: ScopicApp }> {
  document.body.innerHTML = '<div id="app"></div>';
  history.replaceState(null, "", "/");
  const el = document.getElementById("app")!;
  const app = new ScopicApp(el, {
    loadManifest: async () => manifest,
    loadPort: async (id) => shard(id, "one"),
    resolveAssetUrl: () => "",
  });
  await app.mount();
  return { el, app };
}

const key = (k: string, target: EventTarget = window) =>
  target.dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true }));

afterEach(() => {
  resetMotionSettingForTests();
  window.localStorage.clear();
  vi.restoreAllMocks();
});

describe("motion setting (§12.6.7, MG-2)", () => {
  it("overrides the system preference and is persisted", () => {
    expect(resolveMotion("system", true)).toEqual({ reduced: true });
    expect(resolveMotion("full", true)).toEqual({ reduced: false });
    expect(resolveMotion("reduced", false)).toEqual({ reduced: true });
    window.localStorage.setItem("scopic.motion", "reduced");
    expect(loadMotionSetting()).toBe("reduced");
    window.localStorage.setItem("scopic.motion", "bogus");
    expect(loadMotionSetting()).toBe("reduced");
  });

  it("is chosen in the help dialog and drives data-motion", async () => {
    const { el, app } = await mountApp();
    expect(el.dataset.motion).toBe("full"); // jsdom: no reduced-motion preference
    key("?");
    const dialog = el.querySelector<HTMLDialogElement>("dialog.sc-help")!;
    expect(dialog.hasAttribute("open")).toBe(true);
    const reduced = dialog.querySelector<HTMLInputElement>('input[value="reduced"]')!;
    expect(dialog.querySelector<HTMLInputElement>('input[value="system"]')!.checked).toBe(true);
    reduced.checked = true;
    reduced.dispatchEvent(new Event("change"));
    expect(el.dataset.motion).toBe("reduced");
    expect(app.motionSettingInUse()).toBe("reduced");
    expect(window.localStorage.getItem("scopic.motion")).toBe("reduced");
  });
});

describe("keyboard map (§12.8, MG-3)", () => {
  it("? opens a modal help that keeps keys to itself and returns focus on close", async () => {
    const { el, app } = await mountApp();
    const h1 = el.querySelector<HTMLElement>(".scop-layer[data-active] h1")!;
    h1.focus();
    key("?");
    const dialog = el.querySelector<HTMLDialogElement>("dialog.sc-help")!;
    expect(dialog.getAttribute("aria-labelledby")).toBe("sc-help-title");
    expect(dialog.textContent).toContain("Backspace");
    expect(document.activeElement?.className).toBe("sc-help-close");
    // While open, shell shortcuts are ignored.
    key("Home");
    key("u");
    await tick();
    expect(app.currentPort()).toBe("index");
    dialog.querySelector<HTMLButtonElement>(".sc-help-close")!.click();
    expect(dialog.hasAttribute("open")).toBe(false);
    expect(document.activeElement).toBe(h1);
  });

  it("the help button opens the same dialog; F toggles full screen", async () => {
    const { el } = await mountApp();
    el.querySelector<HTMLButtonElement>(".sc-help-btn")!.click();
    expect(el.querySelector("dialog.sc-help")!.hasAttribute("open")).toBe(true);
    el.querySelector<HTMLButtonElement>(".sc-help-close")!.click();

    const request = vi.fn(async () => {});
    document.documentElement.requestFullscreen = request;
    key("f");
    expect(request).toHaveBeenCalledOnce();
    // Not inside inputs.
    const input = document.createElement("input");
    el.appendChild(input);
    key("f", input);
    expect(request).toHaveBeenCalledOnce();
  });
});

describe("announcements (§12.9, MG-8)", () => {
  it("live updates say 'Content updated.' at most once per 5 s", async () => {
    vi.spyOn(performance, "now").mockReturnValue(10_000);
    const { el, app } = await mountApp();
    const live = el.querySelector<HTMLElement>('[aria-live="polite"]')!;
    app.applyPort(shard("index", "two"));
    await tick();
    expect(live.textContent).toBe("Content updated.");
    live.textContent = "";
    app.applyPort(shard("index", "three"));
    await tick();
    expect(live.textContent).toBe("");
    vi.spyOn(performance, "now").mockReturnValue(15_001);
    app.applyPort(shard("index", "four"));
    await tick();
    expect(live.textContent).toBe("Content updated.");
  });
});
