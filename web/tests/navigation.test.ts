// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import type { BlockIR, MapIR, PortIR } from "../src/ir/generated";
import { ScopicApp } from "../src/main";
import { manifestOf } from "./fixtures";

const tick = (ms = 5) => new Promise((r) => setTimeout(r, ms));

function shard(id: string, title: string, blocks: BlockIR[]): PortIR {
  return {
    ir_version: "1.0.0",
    id,
    content_hash: "0".repeat(32),
    title: [{ type: "text", text: title }],
    blocks,
    bibliography: [],
    footnotes: [],
    diagnostics: [],
    source_path: `${id}.md`,
  };
}

const card = (target: string, kind: "child" | "teleport" = "child"): BlockIR => ({
  id: `g-${target}`,
  type: "portal_grid",
  cards: [
    {
      target,
      kind: kind === "child" ? { type: "child" } : { type: "teleport", link_type: "see-also" },
      title: [{ type: "text", text: target }],
      summary: null,
      teaser: null,
      emphasis: "normal",
      group: null,
      auto: false,
    },
  ],
});

// index ─┬─ solver ── step
//        └─ notes
const manifest: MapIR = manifestOf([
  ["index", null, "Overview"],
  ["solver", "index", "Solver Core"],
  ["step", "solver", "Step"],
  ["notes", "index", "Notes"],
]);
const ports: Record<string, PortIR> = {
  index: shard("index", "Overview", [
    // A Markdown H1 that repeats the title must not be rendered twice.
    { id: "h-1", type: "heading", level: 1, slug: "overview", label: null, inlines: [{ type: "text", text: "Overview" }] },
    card("solver"),
    card("notes"),
  ]),
  solver: shard("solver", "Solver Core", [card("step"), card("notes", "teleport")]),
  step: shard("step", "Step", [{ id: "p-1", type: "paragraph", inlines: [{ type: "text", text: "body" }] }]),
  notes: shard("notes", "Notes", []),
};

async function mountApp(hash = ""): Promise<HTMLElement> {
  document.body.innerHTML = '<div id="app"></div>';
  history.replaceState(null, "", `/${hash}`);
  const el = document.getElementById("app")!;
  const app = new ScopicApp(
    el,
    {
      loadManifest: async () => manifest,
      loadPort: async (id) => ports[id]!,
      resolveAssetUrl: () => "",
    },
    { motionPrefs: () => ({ reduced: false }) },
  );
  await app.mount();
  return el;
}

const title = (el: HTMLElement) => el.querySelector(".scop-layer[data-active] h1")?.textContent;
const cardFor = (el: HTMLElement, id: string) =>
  el.querySelector<HTMLAnchorElement>(`.scop-layer[data-active] a.sc-portal-card[data-target-port="${id}"]`)!;

describe("ScOpic shell navigation (§12)", () => {
  beforeEach(() => {
    document.title = "";
  });

  it("zooms in through a card link, goes Up, and keeps exactly one layer at rest", async () => {
    const el = await mountApp();
    expect(title(el)).toBe("Overview");
    expect(el.querySelectorAll(".scop-layer h1").length).toBe(1);
    expect(el.querySelectorAll(".sc-heading").length).toBe(0); // duplicate title dropped

    const c = cardFor(el, "solver");
    expect(c.tagName).toBe("A");
    expect(c.getAttribute("href")).toBe("#/solver");
    c.click();
    await tick();
    expect(title(el)).toBe("Solver Core");
    expect(location.hash).toBe("#/solver");
    expect(el.querySelectorAll(".scop-layer").length).toBe(1);
    expect(document.activeElement?.textContent).toBe("Solver Core");

    el.querySelector<HTMLButtonElement>(".sc-up-btn")!.click();
    await tick();
    expect(title(el)).toBe("Overview");
    expect(el.querySelector<HTMLButtonElement>(".sc-up-btn")!.hidden).toBe(true);
  });

  it("announces transitions and renders an accessible breadcrumb", async () => {
    const el = await mountApp("#/solver");
    cardFor(el, "step").click();
    await tick(20);
    expect(el.querySelector("[aria-live]")?.textContent).toBe("Entered Step, inside Solver Core.");
    const crumbs = [...el.querySelectorAll<HTMLAnchorElement>("nav[aria-label=Breadcrumb] a")];
    expect(crumbs.map((a) => a.textContent)).toEqual(["Overview", "Solver Core", "Step"]);
    expect(crumbs[2]!.getAttribute("aria-current")).toBe("page");
    expect(crumbs[0]!.getAttribute("href")).toBe("#/index");

    crumbs[0]!.click();
    await tick(20);
    expect(title(el)).toBe("Overview");
    expect(el.querySelector("[aria-live]")?.textContent).toBe("Went up to Overview.");
  });

  it("teleports via a teleport card; Back returns to the origin, Up to the parent", async () => {
    const el = await mountApp("#/solver");
    const tc = cardFor(el, "notes");
    expect(tc.getAttribute("aria-describedby")).toBe("scop-teleport-desc");
    tc.click();
    await tick(20);
    expect(title(el)).toBe("Notes");
    expect(el.querySelector("[aria-live]")?.textContent).toContain("Jumped to Notes — related (see-also)");

    history.back();
    await tick(30);
    expect(title(el)).toBe("Solver Core");

    // A deep link seeds ancestors, so Back from the deep-linked Port goes up.
    history.back();
    await tick(30);
    expect(title(el)).toBe("Overview");
  });

  it("leaves modified clicks to the browser and rewrites legacy/alias URLs", async () => {
    const el = await mountApp("#/port/solver");
    expect(title(el)).toBe("Solver Core");
    expect(location.hash).toBe("#/solver");

    const ev = new MouseEvent("click", { bubbles: true, cancelable: true, ctrlKey: true });
    cardFor(el, "step").dispatchEvent(ev);
    await tick();
    // Not intercepted: the browser opens the link itself (new tab in a real browser).
    expect(ev.defaultPrevented).toBe(false);
  });

  it("falls back to the root with a toast for an unknown Port", async () => {
    const el = await mountApp("#/missing");
    expect(title(el)).toBe("Overview");
    expect(el.querySelector(".sc-toast")?.textContent).toBe("Port not found");
    expect(location.hash).toBe("#/index");
  });
});
