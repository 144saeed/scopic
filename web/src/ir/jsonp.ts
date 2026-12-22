/**
 * Static-folder transport (§11.2, ADR-0005): JSONP shards loaded by `<script>`
 * injection, which works from `file://` where `fetch` does not. Each shard calls one
 * of `__scop.manifest(map)`, `__scop.port(id, port)` or `__scop.asset(hash, text)`.
 */

import type { MapIR, PortIR } from "./generated";

interface ScopGlobal {
  manifest(map: MapIR): void;
  port(id: string, port: PortIR): void;
  asset(hash: string, text: string): void;
}

declare global {
  interface Window {
    __scop?: ScopGlobal;
  }
}

type Waiter = { resolve: (v: unknown) => void; reject: (e: Error) => void };
const waiters = new Map<string, Waiter>();
const results = new Map<string, Promise<unknown>>();

function settle(key: string, value: unknown): void {
  waiters.get(key)?.resolve(value);
  waiters.delete(key);
}

function install(): void {
  if (window.__scop) return;
  window.__scop = {
    manifest: (map) => settle("manifest", map),
    port: (id, port) => settle(`port:${id}`, port),
    asset: (hash, text) => settle(`asset:${hash}`, text),
  };
}

/** Inject `src` once and resolve with what the shard registers under `key`. */
export function loadShard<T>(key: string, src: string): Promise<T> {
  const hit = results.get(key);
  if (hit) return hit as Promise<T>;
  install();
  const promise = new Promise<unknown>((resolve, reject) => {
    waiters.set(key, { resolve, reject });
    const script = document.createElement("script");
    script.src = src;
    script.onload = () => {
      // A shard that loaded without registering `key` is a broken Bundle.
      const w = waiters.get(key);
      if (w) {
        waiters.delete(key);
        results.delete(key);
        w.reject(new Error(`shard ${src} did not register ${key}`));
      }
      script.remove();
    };
    script.onerror = () => {
      waiters.delete(key);
      results.delete(key);
      script.remove();
      reject(new Error(`failed to load ${src}`));
    };
    document.head.appendChild(script);
  });
  results.set(key, promise);
  return promise as Promise<T>;
}

/** The static folder names its manifest shard here; absent elsewhere (dev server). */
export function staticManifestUrl(): string | undefined {
  if (typeof document === "undefined") return undefined;
  const meta = document.querySelector<HTMLMetaElement>('meta[name="scopic-manifest"]');
  return meta?.content || undefined;
}

const ASSET_URL = /^(.*\/)?scop\/assets\/([0-9a-f]+)\.[a-z0-9]+$/u;

/**
 * Text asset from the static folder: its JSONP twin `scop/assets/<h>.js`. Returns
 * `undefined` for any other URL (the caller then decodes `data:` or fetches).
 */
export function loadAssetText(url: string): Promise<string> | undefined {
  if (!staticManifestUrl()) return undefined;
  const m = ASSET_URL.exec(url);
  if (!m) return undefined;
  const [, dir = "", hash] = m;
  return loadShard<string>(`asset:${hash}`, `${dir}scop/assets/${hash}.js`);
}

/** Test hook. */
export function resetJsonpForTests(): void {
  waiters.clear();
  results.clear();
  delete window.__scop;
}
