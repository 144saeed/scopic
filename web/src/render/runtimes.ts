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

/**
 * Run `activate` once `el` comes within one viewport of the screen (§11.4); at once
 * where `IntersectionObserver` is unavailable.
 */
export function whenNearViewport(el: Element, activate: () => void): void {
  if (typeof IntersectionObserver === "undefined") {
    activate();
    return;
  }
  observer ??= new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        observer?.unobserve(entry.target);
        const run = waiting.get(entry.target);
        waiting.delete(entry.target);
        run?.();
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
}
