import type { AssetRefIR, DiagnosticIR, InlineIR } from "../ir/generated";
import type { PortId } from "../ir/loader";

export interface InlineRenderContext {
  onTeleport?: (targetPort: PortId, focusBlockId?: string) => void;
  resolveAssetUrl?: (asset: AssetRefIR) => string;
  macros?: Record<string, string>;
  /** Port diagnostics, indexed by `InlineIR::Unresolved.diagnostic` (G-5). */
  diagnostics?: readonly DiagnosticIR[];
}

/** Link allowlist mirrored from the engine (§14.4): http(s), mailto, `#` fragments. */
export function isSafeHref(href: string): boolean {
  const h = href.trim();
  if (h === "" || /[\u0000-\u001f\u007f]/.test(h)) return false;
  return /^(https?:\/\/|mailto:|#)/i.test(h);
}

interface PendingTex {
  tex: string;
  el: HTMLElement;
  displayMode: boolean;
  macros?: Record<string, string>;
}

const pendingTex: PendingTex[] = [];
let katexLoading: Promise<void> | null = null;

/**
 * Load the KaTeX runtime on first use (§11.4). The bundle ships it in an inert
 * `<script type="text/plain" id="scopic-rt-katex">` element: either inline (single-file)
 * or as `data-src` (static folder / dev server). Resolves even if loading fails, so
 * formulas simply stay as TeX source.
 */
export function ensureKatex(): Promise<void> {
  if (typeof window === "undefined" || window.katex) return Promise.resolve();
  if (katexLoading) return katexLoading;
  const holder = document.getElementById("scopic-rt-katex");
  if (!holder) return Promise.resolve();
  katexLoading = new Promise<void>((resolve) => {
    const script = document.createElement("script");
    const src = holder.dataset.src;
    if (src) {
      script.src = src;
      script.onload = () => resolve();
      script.onerror = () => resolve();
    } else {
      script.textContent = holder.textContent ?? "";
    }
    document.head.appendChild(script);
    if (!src) resolve();
  });
  return katexLoading;
}

function renderNow(p: PendingTex): void {
  window.katex?.render(p.tex, p.el, {
    displayMode: p.displayMode,
    throwOnError: false,
    macros: p.macros,
  });
}

/** Render TeX into `el`, loading KaTeX lazily; shows the TeX source until it is ready. */
export function renderTexInto(
  tex: string,
  el: HTMLElement,
  displayMode: boolean,
  macros?: Record<string, string>,
): void {
  const item: PendingTex = { tex, el, displayMode, macros };
  if (typeof window !== "undefined" && window.katex) {
    renderNow(item);
    return;
  }
  el.textContent = displayMode ? `$$${tex}$$` : `$${tex}$`;
  pendingTex.push(item);
  void ensureKatex().then(() => {
    if (!window.katex) return;
    for (const p of pendingTex.splice(0)) {
      if (p.el.isConnected) renderNow(p);
    }
  });
}

/** Test hook: forget loader state between tests. */
export function resetKatexLoaderForTests(): void {
  katexLoading = null;
  pendingTex.length = 0;
}

export function renderInlines(
  inlines: readonly InlineIR[],
  parent: HTMLElement,
  ctx?: InlineRenderContext,
): void {
  for (const item of inlines) {
    switch (item.type) {
      case "text":
        parent.appendChild(document.createTextNode(item.text));
        break;
      case "emph": {
        const em = document.createElement("em");
        renderInlines(item.children, em, ctx);
        parent.appendChild(em);
        break;
      }
      case "strong": {
        const strong = document.createElement("strong");
        renderInlines(item.children, strong, ctx);
        parent.appendChild(strong);
        break;
      }
      case "strike": {
        const del = document.createElement("del");
        renderInlines(item.children, del, ctx);
        parent.appendChild(del);
        break;
      }
      case "sub": {
        const sub = document.createElement("sub");
        renderInlines(item.children, sub, ctx);
        parent.appendChild(sub);
        break;
      }
      case "sup": {
        const sup = document.createElement("sup");
        renderInlines(item.children, sup, ctx);
        parent.appendChild(sup);
        break;
      }
      case "code": {
        const code = document.createElement("code");
        code.className = "sc-inline-code";
        code.textContent = item.text;
        parent.appendChild(code);
        break;
      }
      case "math": {
        const span = document.createElement("span");
        span.className = "sc-inline-math";
        renderTexInto(item.tex, span, false, ctx?.macros);
        parent.appendChild(span);
        break;
      }
      case "link": {
        if (!isSafeHref(item.href)) {
          // Defence in depth (§14.4): the engine already rejects these.
          const span = document.createElement("span");
          span.className = "sc-unresolved";
          renderInlines(item.children, span, ctx);
          parent.appendChild(span);
          break;
        }
        const a = document.createElement("a");
        a.className = "sc-ext-link";
        a.href = item.href;
        if (item.title) a.title = item.title;
        if (/^https?:\/\//i.test(item.href)) {
          a.target = "_blank";
          a.rel = "noopener noreferrer";
        }
        renderInlines(item.children, a, ctx);
        parent.appendChild(a);
        break;
      }
      case "port_ref": {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "sc-inline-ref sc-port-ref";
        btn.title = `Teleport to Port: ${item.target} (${item.link_type})`;
        renderInlines(item.children, btn, ctx);
        const arrow = document.createElement("span");
        arrow.className = "sc-ref-glyph";
        arrow.textContent = " ↗";
        btn.appendChild(arrow);
        btn.addEventListener("click", () => {
          ctx?.onTeleport?.(item.target);
        });
        parent.appendChild(btn);
        break;
      }
      case "sym_ref": {
        const span = document.createElement("span");
        span.className = "sc-sym-ref";
        if (item.resolved) {
          span.title = `${item.resolved.file}:${item.resolved.start_line} (${item.resolved.path})`;
        } else {
          span.title = `Unresolved symbol: ${item.target}`;
        }
        renderInlines(item.children, span, ctx);
        parent.appendChild(span);
        break;
      }
      case "eq_ref": {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "sc-inline-ref sc-eq-ref";
        btn.textContent = item.number
          ? `Eq. (${item.number})`
          : `(${item.label})`;
        btn.addEventListener("click", () => {
          ctx?.onTeleport?.(item.port, item.block);
        });
        parent.appendChild(btn);
        break;
      }
      case "ref": {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "sc-inline-ref sc-label-ref";
        renderInlines(item.children, btn, ctx);
        btn.addEventListener("click", () => {
          ctx?.onTeleport?.(item.port, item.block);
        });
        parent.appendChild(btn);
        break;
      }
      case "cite": {
        const span = document.createElement("span");
        span.className = "sc-cite";
        span.textContent = item.rendered;
        parent.appendChild(span);
        break;
      }
      case "image": {
        const img = document.createElement("img");
        img.className = "sc-inline-img";
        img.alt = item.alt;
        img.src = ctx?.resolveAssetUrl?.(item.asset) ?? "";
        parent.appendChild(img);
        break;
      }
      case "footnote_ref": {
        const sup = document.createElement("sup");
        sup.className = "sc-fn-ref";
        sup.textContent = `[${item.n}]`;
        parent.appendChild(sup);
        break;
      }
      case "soft_break":
        parent.appendChild(document.createTextNode(" "));
        break;
      case "hard_break":
        parent.appendChild(document.createElement("br"));
        break;
      case "html": {
        const span = document.createElement("span");
        span.innerHTML = item.sanitized;
        parent.appendChild(span);
        break;
      }
      case "unresolved": {
        const span = document.createElement("span");
        span.className = "sc-unresolved";
        const diag = ctx?.diagnostics?.[item.diagnostic];
        span.title = diag
          ? `[${diag.code}] ${diag.message}${diag.span ? ` (${diag.span.file}:${diag.span.line})` : ""}`
          : `Unresolved reference (diagnostic #${item.diagnostic})`;
        span.textContent = item.text;
        parent.appendChild(span);
        break;
      }
    }
  }
}

export function inlinesToPlainText(inlines: readonly InlineIR[]): string {
  return inlines
    .map((item) => {
      switch (item.type) {
        case "text":
        case "code":
        case "unresolved":
          return item.text;
        case "math":
          return item.tex;
        case "cite":
          return item.rendered;
        case "eq_ref":
          return item.number ? `(${item.number})` : item.label;
        case "footnote_ref":
          return `[${item.n}]`;
        case "soft_break":
        case "hard_break":
          return " ";
        case "image":
          return item.alt;
        case "html":
          return "";
        case "emph":
        case "strong":
        case "strike":
        case "sub":
        case "sup":
        case "link":
        case "port_ref":
        case "sym_ref":
        case "ref":
          return inlinesToPlainText(item.children);
      }
    })
    .join("");
}
