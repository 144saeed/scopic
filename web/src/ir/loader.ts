import type { AssetRefIR, MapIR, PortIR } from "./generated";

export type PortId = string;

export interface EmbeddedAsset {
  mime: string;
  ext: string;
  base64: string;
}

export interface EmbeddedBundle {
  manifest: MapIR;
  ports: Record<PortId, PortIR>;
  assets?: Record<string, EmbeddedAsset>;
}

declare global {
  interface Window {
    __SCOPIC_BUNDLE__?: EmbeddedBundle;
    katex?: {
      render(
        tex: string,
        el: HTMLElement,
        opts?: {
          displayMode?: boolean;
          throwOnError?: boolean;
          macros?: Record<string, string>;
        },
      ): void;
    };
  }
}

export interface MapDataSource {
  loadManifest(): Promise<MapIR>;
  loadPort(id: PortId): Promise<PortIR>;
  resolveAssetUrl(asset: AssetRefIR): string;
  /** Dev: replace a cached Port with a pushed one. */
  prime?(port: PortIR): void;
  /** Dev: drop cached Ports. */
  evict?(ids: readonly PortId[]): void;
}

/**
 * The single-file payload: inert JSON in `<script type="application/json"
 * id="scopic-bundle">` (§11.5; nothing executable, so the CSP needs no hash for it).
 * `window.__SCOPIC_BUNDLE__` is still accepted (tests, older bundles).
 */
function embeddedBundle(): EmbeddedBundle | undefined {
  if (window.__SCOPIC_BUNDLE__) return window.__SCOPIC_BUNDLE__;
  const el = document.getElementById("scopic-bundle");
  if (!el?.textContent) return undefined;
  const parsed = JSON.parse(el.textContent) as EmbeddedBundle;
  window.__SCOPIC_BUNDLE__ = parsed;
  return parsed;
}

export function createDataSource(): MapDataSource {
  const embedded = typeof window !== "undefined" ? embeddedBundle() : undefined;
  if (embedded) {
    return {
      async loadManifest(): Promise<MapIR> {
        return embedded.manifest;
      },
      async loadPort(id: PortId): Promise<PortIR> {
        const shard = embedded.ports[id];
        if (!shard) {
          throw new Error(`Port shard not found in embedded bundle: ${id}`);
        }
        return shard;
      },
      resolveAssetUrl(asset: AssetRefIR): string {
        const entry = embedded.assets?.[asset.hash];
        if (!entry) return "";
        return `data:${entry.mime};base64,${entry.base64}`;
      },
    };
  }

  const cache = new Map<PortId, PortIR>();
  return {
    async loadManifest(): Promise<MapIR> {
      const res = await fetch("./manifest.json", { cache: "no-store" });
      if (!res.ok) {
        throw new Error(`Failed to fetch manifest.json (${res.status})`);
      }
      return (await res.json()) as MapIR;
    },
    async loadPort(id: PortId): Promise<PortIR> {
      const hit = cache.get(id);
      if (hit) return hit;
      const res = await fetch(`./ports/${encodeURIComponent(id)}.json`, {
        cache: "no-store",
      });
      if (!res.ok) {
        throw new Error(`Failed to fetch port '${id}' (${res.status})`);
      }
      const shard = (await res.json()) as PortIR;
      cache.set(id, shard);
      return shard;
    },
    resolveAssetUrl(asset: AssetRefIR): string {
      return `./assets/${asset.hash}.${asset.ext}`;
    },
    prime(port: PortIR): void {
      cache.set(port.id, port);
    },
    evict(ids: readonly PortId[]): void {
      for (const id of ids) cache.delete(id);
    },
  };
}
