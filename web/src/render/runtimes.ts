/**
 * Lazy runtime loading (§11.4). A Bundle ships each runtime it uses in an inert
 * `<script type="text/plain" id="scopic-rt-{name}">` holder: inline (single-file) or
 * with `data-src` (static folder, dev server). Nothing runs until a block needs it.
 */

const loading = new Map<string, Promise<boolean>>();

/**
 * Load runtime `name` once; resolves `true` when `ready()` holds afterwards. Never
 * rejects: a missing holder or a failed load resolves `false`, and the caller keeps
 * its fallback (source text).
 */
export function loadRuntime(name: string, ready: () => boolean): Promise<boolean> {
  if (typeof window === "undefined") return Promise.resolve(false);
  if (ready()) return Promise.resolve(true);
  const pending = loading.get(name);
  if (pending) return pending;
  const holder = document.getElementById(`scopic-rt-${name}`);
  if (!holder) return Promise.resolve(false);
  const promise = new Promise<boolean>((resolve) => {
    const script = document.createElement("script");
    const src = holder.dataset.src ?? blobUrl(holder);
    if (src) {
      script.src = src;
      script.onload = () => resolve(ready());
      script.onerror = () => resolve(false);
      document.head.appendChild(script);
    } else {
      script.textContent = holder.textContent ?? "";
      document.head.appendChild(script);
      resolve(ready());
    }
  });
  loading.set(name, promise);
  return promise;
}

/** Single-file Bundles carry runtimes as base64 (§11.5): decode them into a `blob:` URL. */
function blobUrl(holder: HTMLElement): string | undefined {
  if (holder.dataset.encoding !== "base64" || typeof URL.createObjectURL !== "function") {
    return undefined;
  }
  const binary = atob((holder.textContent ?? "").trim());
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return URL.createObjectURL(new Blob([bytes], { type: "text/javascript" }));
}

let observer: IntersectionObserver | null = null;
const waiting = new WeakMap<Element, () => void>();

/** Hydration is held while a transition runs (MG-6): heavy blocks start after it. */
let held = 0;
let deferred: Array<() => void> = [];

/** Hold hydration (one call per running transition). */
export function holdHydration(): void {
  held += 1;
}

/** Release one hold; at zero, start every hydration that became due meanwhile. */
export function releaseHydration(): void {
  held = Math.max(0, held - 1);
  if (held > 0) return;
  const due = deferred;
  deferred = [];
  for (const run of due) run();
}

function hydrate(run: () => void): void {
  if (held > 0) deferred.push(run);
  else run();
}

/**
 * Run `activate` once `el` comes within one viewport of the screen (§11.4); at once
 * where `IntersectionObserver` is unavailable. Either way it waits for any running
 * transition to end (MG-6): text is readable at once, plots and diagrams follow.
 */
export function whenNearViewport(el: Element, activate: () => void): void {
  if (typeof IntersectionObserver === "undefined") {
    hydrate(activate);
    return;
  }
  observer ??= new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        observer?.unobserve(entry.target);
        const run = waiting.get(entry.target);
        waiting.delete(entry.target);
        if (run) hydrate(run);
      }
    },
    { rootMargin: "100% 0px" },
  );
  waiting.set(el, activate);
  observer.observe(el);
}

/** Test hook: forget loader and observer state between tests. */
export function resetRuntimesForTests(): void {
  loading.clear();
  observer?.disconnect();
  observer = null;
  held = 0;
  deferred = [];
}
