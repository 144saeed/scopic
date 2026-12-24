// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { DevChannel } from "../src/ir/dev";
import type { MapIR, PortIR } from "../src/ir/generated";
import { ScopicApp } from "../src/main";
import { manifestOf } from "./fixtures";

const tick = (ms = 5) => new Promise((r) => setTimeout(r, ms));

function shard(id: string, text: string): PortIR {
  return {
    ir_version: "1.0.0",
    id,
    // Distinct content → distinct hash (the shell skips identical shards).
    content_hash: `${id}:${text}`,
    title: [{ type: "text", text: id }],
    blocks: [{ id: "p-1", type: "paragraph", inlines: [{ type: "text", text }] }],
    bibliography: [],
    footnotes: [],
    diagnostics: [],
    source_path: `${id}.md`,
  };
}

const manifest: MapIR = manifestOf([
  ["index", null, "Overview"],
  ["notes", "index", "Notes"],
]);

async function mount(shown: string[] = []): Promise<{ el: HTMLElement; app: ScopicApp }> {
  document.body.innerHTML = '<div id="app"></div>';
  history.replaceState(null, "", "/#/notes");
  const el = document.getElementById("app")!;
  const cache = new Map<string, PortIR>();
  const app = new ScopicApp(
    el,
    {
      loadManifest: async () => manifest,
      loadPort: async (id) => cache.get(id) ?? shard(id, `${id} v1`),
      resolveAssetUrl: () => "",
      prime: (p) => cache.set(p.id, p),
      evict: (ids) => ids.forEach((id) => cache.delete(id)),
    },
    { motionPrefs: () => ({ reduced: true }), onShow: (p) => shown.push(p) },
  );
  await app.mount();
  await tick();
  return { el, app };
}

const body = (el: HTMLElement) => el.querySelector(".scop-layer[data-active] .sc-port-body")?.textContent;

describe("live updates (§10.7, §12.11)", () => {
  it("re-renders the Port on screen in place, keeping scroll and URL", async () => {
    const shown: string[] = [];
    const { el, app } = await mount(shown);
    expect(shown).toEqual(["notes"]);
    const layer = el.querySelector<HTMLElement>(".scop-layer[data-active]")!;
    layer.scrollTop = 40;
    app.applyPort(shard("notes", "notes v2"));
    expect(body(el)).toBe("notes v2");
    expect(el.querySelectorAll(".scop-layer").length).toBe(1);
    expect(el.querySelector<HTMLElement>(".scop-layer[data-active]")!.scrollTop).toBe(40);
    expect(window.location.hash).toBe("#/notes");
    // Off-screen Ports are only cached.
    app.applyPort(shard("index", "index v2"));
    expect(body(el)).toBe("notes v2");
  });

  it("ignores the echo of a subscription and never cuts a running zoom short", async () => {
    const { el, app } = await mount();
    const body = () => el.querySelector(".scop-layer[data-active] .sc-port-body")!;
    const first = body().firstElementChild;
    // The server answers a Subscribe with the shard already on screen: no redraw.
    app.applyPort(shard("notes", "notes v1"));
    expect(body().firstElementChild).toBe(first);

    // A real change during a transition waits for it to finish.
    const motion = (app as unknown as { motion: { busy: boolean } }).motion;
    Object.defineProperty(motion, "busy", { configurable: true, get: () => true });
    app.applyPort(shard("notes", "notes v2"));
    expect(body().textContent).toBe("notes v1");
    expect((app as unknown as { deferred: PortIR | null }).deferred?.id).toBe("notes");
  });

  it("keeps the DOM of unchanged blocks and focus inside them", async () => {
    const { el, app } = await mount();
    const two = (a: string, b: string): PortIR => ({
      ...shard("notes", a),
      content_hash: `${a}|${b}`,
      blocks: [
        { id: "p-1", type: "paragraph", inlines: [{ type: "text", text: a }] },
        { id: "p-2", type: "paragraph", inlines: [{ type: "text", text: b }] },
      ],
    });
    app.applyPort(two("first", "second"));
    const first = el.querySelector<HTMLElement>('[data-block-id="p-1"]')!;
    const second = el.querySelector<HTMLElement>('[data-block-id="p-2"]')!;
    first.tabIndex = 0;
    first.focus();
    app.applyPort(two("first", "second, edited"));
    expect(el.querySelector('[data-block-id="p-1"]')).toBe(first);
    expect(el.querySelector('[data-block-id="p-2"]')).not.toBe(second);
    expect(el.querySelector('[data-block-id="p-2"]')!.textContent).toBe("second, edited");
    expect(document.activeElement).toBe(first);

    // The focused block is replaced: focus falls back to the Port title.
    app.applyPort(two("first, edited", "second, edited"));
    expect(document.activeElement).toBe(el.querySelector(".sc-port-title"));
  });

  it("refreshes chrome, shows fatal banners, and leaves a removed Port for the root", async () => {
    const { el, app } = await mount();
    app.markCompiling();
    expect(el.hasAttribute("data-compiling")).toBe(true);
    app.showFatal({
      code: "SCOP-C001",
      severity: "error",
      message: "scop.toml: bad",
      port: null,
      block: null,
      span: null,
      help: null,
      related: [],
    });
    const banner = el.querySelector<HTMLElement>(".sc-dev-banner")!;
    expect(banner.hidden).toBe(false);
    expect(banner.textContent).toContain("SCOP-C001: scop.toml: bad");

    const renamed = manifestOf(
      [
        ["index", null, "Overview"],
        ["notes", "index", "Notes (renamed)"],
      ],
      { diagnostics: { error: 1, warning: 0, info: 0, hint: 0 } },
    );
    app.applyMap(renamed, ["notes"], []);
    expect(banner.hidden).toBe(true);
    expect(el.hasAttribute("data-compiling")).toBe(false);
    expect(el.querySelector(".sc-crumb-active")!.textContent).toBe("Notes (renamed)");
    expect(el.querySelector<HTMLElement>(".sc-diag-summary")!.hidden).toBe(false);

    app.applyMap(manifestOf([["index", null, "Overview"]]), [], ["notes"]);
    await tick(20);
    expect(window.location.hash).not.toContain("notes");
    expect(el.querySelector(".sc-toast")!.textContent).toBe("This Port was removed");
  });
});

class FakeSocket {
  static last: FakeSocket;
  readyState = 0;
  sent: unknown[] = [];
  onopen: (() => void) | null = null;
  onmessage: ((ev: { data: string }) => void) | null = null;
  onclose: (() => void) | null = null;
  constructor(readonly url: string) {
    FakeSocket.last = this;
  }
  send(text: string): void {
    this.sent.push(JSON.parse(text));
  }
  close(): void {}
  open(): void {
    this.readyState = 1;
    this.onopen?.();
  }
  push(msg: unknown): void {
    this.onmessage?.({ data: JSON.stringify(msg) });
  }
}

describe("top bar", () => {
  it("shows the map title once when the root Port has the same title", async () => {
    const { el, app } = await mount();
    const title = el.querySelector<HTMLElement>(".sc-map-title")!;
    // Fixture map title "Map", root "Overview": both shown.
    expect(title.hidden).toBe(false);
    app.applyMap(manifestOf([["index", null, "Map"], ["notes", "index", "Notes"]]), ["index"], []);
    expect(title.hidden).toBe(true);
    expect(el.querySelector(".sc-crumb")!.textContent).toBe("Map");
  });
});

describe("DevChannel (§4.7)", () => {
  it("says hello, re-subscribes on connect and routes server messages", () => {
    const seen: string[] = [];
    const ch = new DevChannel(
      "ws://x/__scop/ws?session=s",
      "1.0.0",
      {
        onMap: (_m, changed) => seen.push(`map:${changed.join(",")}`),
        onPort: (p) => seen.push(`port:${p.id}`),
        onCompiling: () => seen.push("compiling"),
        onFatal: (d) => seen.push(`fatal:${d.code}`),
        onReload: () => seen.push("reload"),
        onAckResult: (keys, ok, message) => seen.push(`ack:${keys.join(",")}:${ok}:${message}`),
      },
      FakeSocket as unknown as new (url: string) => WebSocket,
    );
    ch.subscribe(["b", "a", "a"]);
    ch.connect();
    const sock = FakeSocket.last;
    sock.open();
    expect(sock.sent).toEqual([
      { type: "hello", shell_ir_version: "1.0.0", have_manifest: null },
      { type: "subscribe", ports: ["a", "b"] },
    ]);
    sock.push({ type: "compiling", rev: 1 });
    sock.push({ type: "map_updated", rev: 1, manifest, changed: ["a"], removed: [] });
    sock.push({ type: "port_updated", rev: 1, port: shard("a", "x") });
    sock.push({ type: "fatal", rev: 2, diagnostic: { code: "SCOP-X900" } });
    sock.push({ type: "shell_reload" });
    sock.push({ type: "ack_result", keys: ["p/a"], ok: false, message: "conflict" });
    sock.push({ type: "from_the_future" });
    expect(seen).toEqual([
      "compiling",
      "map:a",
      "port:a",
      "fatal:SCOP-X900",
      "reload",
      "ack:p/a:false:conflict",
    ]);
    ch.ack(["p/a"]);
    ch.openInEditor("target", "src/a.rs", 3);
    expect(sock.sent.slice(2)).toEqual([
      { type: "ack", keys: ["p/a"] },
      { type: "open_in_editor", origin: "target", file: "src/a.rs", line: 3 },
    ]);
  });
});
