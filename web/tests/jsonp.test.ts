// @vitest-environment jsdom
import { afterEach, describe, expect, it } from "vitest";
import type { MapIR, PortIR } from "../src/ir/generated";
import { resetJsonpForTests } from "../src/ir/jsonp";
import { createDataSource } from "../src/ir/loader";
import { loadText } from "../src/render/plot";

// jsdom runs no `<script src>`: play each shard by its URL instead.
const shards: Record<string, () => void> = {};
const requested: string[] = [];
const observer = new MutationObserver((records) => {
  for (const r of records) {
    for (const node of r.addedNodes) {
      if (!(node instanceof HTMLScriptElement)) continue;
      const src = node.getAttribute("src") ?? "";
      requested.push(src);
      const play = shards[src];
      queueMicrotask(() => {
        if (play) {
          play();
          node.dispatchEvent(new Event("load"));
        } else {
          node.dispatchEvent(new Event("error"));
        }
      });
    }
  }
});
observer.observe(document.head, { childList: true });

afterEach(() => {
  resetJsonpForTests();
  document.head.querySelectorAll("meta").forEach((m) => m.remove());
  for (const k of Object.keys(shards)) delete shards[k];
  requested.length = 0;
});

function staticFolder(): void {
  const meta = document.createElement("meta");
  meta.name = "scopic-manifest";
  meta.content = "scop/m1.js";
  document.head.appendChild(meta);
}

const map = { ports: [{ id: "index", shard_hash: "aa11" }] } as unknown as MapIR;
const port = { id: "index" } as unknown as PortIR;

describe("static-folder JSONP transport (§11.2)", () => {
  it("loads the manifest and Port shards by content hash, without fetch", async () => {
    staticFolder();
    shards["scop/m1.js"] = () => window.__scop?.manifest(map);
    shards["scop/ports/aa11.js"] = () => window.__scop?.port("index", port);
    const fetchSpy = (globalThis.fetch = (() => {
      throw new Error("fetch used");
    }) as typeof fetch);
    const src = createDataSource();
    expect(await src.loadManifest()).toBe(map);
    expect(await src.loadPort("index")).toBe(port);
    expect(await src.loadPort("index")).toBe(port);
    expect(requested).toEqual(["scop/m1.js", "scop/ports/aa11.js"]);
    expect(src.resolveAssetUrl({ hash: "bb22", ext: "json" } as never)).toBe(
      "scop/assets/bb22.json",
    );
    expect(fetchSpy).toBeDefined();
  });

  it("reads text assets from their JSONP twin", async () => {
    staticFolder();
    shards["scop/assets/bb22.js"] = () => window.__scop?.asset("bb22", '{"a":1}');
    expect(await loadText("scop/assets/bb22.json")).toBe('{"a":1}');
  });

  it("rejects a shard that fails to load or registers nothing", async () => {
    staticFolder();
    shards["scop/m1.js"] = () => {};
    await expect(createDataSource().loadManifest()).rejects.toThrow("did not register");
    delete shards["scop/m1.js"];
    await expect(createDataSource().loadPort("index")).rejects.toThrow("failed to load");
  });
});
