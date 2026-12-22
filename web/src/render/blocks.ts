import { formatRoute } from "../core/route";
import type {
  AnchorIR,
  AssetRefIR,
  BlockIR,
  CodeSliceIR,
  DiagnosticIR,
  HlLineIR,
  PortalIR,
} from "../ir/generated";
import { renderDiagram } from "./diagram";
import { renderEmbed } from "./embed";
import { renderPlot } from "./plot";
import {
  type InlineRenderContext,
  renderInlines,
  renderTexInto,
} from "./inlines";

/** IR highlight class table v1 (§4.4): index → `sc-hl-<suffix>`; 0 is plain text. */
export const HL_CLASS_SUFFIXES: readonly string[] = [
  "",
  "kw",
  "fn",
  "ty",
  "str",
  "num",
  "cmt",
  "op",
  "pun",
  "var",
  "const",
  "attr",
  "mod",
  "prop",
  "mac",
  "lbl",
];

/** Append one highlighted line's segments; unknown classes render as plain text. */
export function appendHlLine(parent: HTMLElement, line: HlLineIR): void {
  for (const [cls, text] of line) {
    const suffix = HL_CLASS_SUFFIXES[cls];
    if (!suffix) {
      parent.appendChild(document.createTextNode(text));
      continue;
    }
    const span = document.createElement("span");
    span.className = `sc-hl-${suffix}`;
    span.textContent = text;
    parent.appendChild(span);
  }
}

export interface RenderCallbacks {
  resolveAssetUrl: (asset: AssetRefIR) => string;
  diagnostics: readonly DiagnosticIR[];
  macros?: Record<string, string>;
  /** Drift badges and notes (`[drift].show_in_bundle`; always on in dev). Default true. */
  showDrift?: boolean;
  /** Dev only: "Mark reviewed" on Changed/Moved anchors (§7.7). */
  onAck?: (key: string) => void;
  /** Dev only: open a source location in the editor (§10.8). */
  onOpen?: (origin: "map" | "target", file: string, line: number) => void;
}

export function renderBlocks(
  blocks: readonly BlockIR[],
  container: HTMLElement,
  callbacks: RenderCallbacks,
): void {
  const inlineCtx: InlineRenderContext = {
    resolveAssetUrl: callbacks.resolveAssetUrl,
    macros: callbacks.macros,
    diagnostics: callbacks.diagnostics,
  };

  for (const block of blocks) {
    const el = renderSingleBlock(block, callbacks, inlineCtx);
    if (el) {
      el.dataset.blockId = block.id;
      el.id = block.id;
      container.appendChild(el);
    }
  }
}

function renderSingleBlock(
  block: BlockIR,
  callbacks: RenderCallbacks,
  inlineCtx: InlineRenderContext,
): HTMLElement | null {
  switch (block.type) {
    case "heading": {
      const level = Math.min(Math.max(block.level, 1), 6);
      const h = document.createElement(`h${level}`);
      h.dataset.slug = block.slug;
      h.className = `sc-heading sc-h${level}`;
      renderInlines(block.inlines, h, inlineCtx);
      return h;
    }
    case "paragraph": {
      const p = document.createElement("p");
      p.className = "sc-paragraph";
      renderInlines(block.inlines, p, inlineCtx);
      return p;
    }
    case "list": {
      let list: HTMLOListElement | HTMLUListElement;
      if (block.ordered) {
        const ol = document.createElement("ol");
        if (block.start != null) {
          ol.start = Number(block.start);
        }
        list = ol;
      } else {
        list = document.createElement("ul");
      }
      list.className = "sc-list";
      for (const itemBlocks of block.items) {
        const li = document.createElement("li");
        renderBlocks(itemBlocks, li, callbacks);
        list.appendChild(li);
      }
      return list;
    }
    case "table": {
      const wrap = document.createElement("div");
      wrap.className = "sc-table-wrap";
      const table = document.createElement("table");
      table.className = "sc-table";
      if (block.head.length > 0) {
        const thead = document.createElement("thead");
        const tr = document.createElement("tr");
        block.head.forEach((cell: any, idx: number) => {
          const th = document.createElement("th");
          const align = block.align[idx];
          if (align && align !== "none") th.style.textAlign = align;
          renderInlines(cell, th, inlineCtx);
          tr.appendChild(th);
        });
        thead.appendChild(tr);
        table.appendChild(thead);
      }
      if (block.rows.length > 0) {
        const tbody = document.createElement("tbody");
        for (const row of block.rows) {
          const tr = document.createElement("tr");
          row.forEach((cell: any, idx: number) => {
            const td = document.createElement("td");
            const align = block.align[idx];
            if (align && align !== "none") td.style.textAlign = align;
            renderInlines(cell, td, inlineCtx);
            tr.appendChild(td);
          });
          tbody.appendChild(tr);
        }
        table.appendChild(tbody);
      }
      wrap.appendChild(table);
      return wrap;
    }
    case "block_quote": {
      const bq = document.createElement("blockquote");
      bq.className = "sc-blockquote";
      renderBlocks(block.children, bq, callbacks);
      return bq;
    }
    case "thematic_break": {
      const hr = document.createElement("hr");
      hr.className = "sc-hr";
      return hr;
    }
    case "code": {
      const figure = document.createElement("figure");
      figure.className = "sc-code-figure";
      const pre = document.createElement("pre");
      pre.className = "sc-code-block";
      const code = document.createElement("code");
      const emphSet = new Set(block.emphasize);
      block.lines.forEach((hlLine: HlLineIR, idx: number) => {
        const lineNum = idx + 1;
        const lineSpan = document.createElement("span");
        lineSpan.className = emphSet.has(lineNum)
          ? "sc-code-line sc-code-line-emph"
          : "sc-code-line";
        appendHlLine(lineSpan, hlLine);
        code.appendChild(lineSpan);
      });
      pre.appendChild(code);
      figure.appendChild(pre);
      if (block.caption && block.caption.length > 0) {
        const cap = document.createElement("figcaption");
        cap.className = "sc-anchor-caption";
        renderInlines(block.caption, cap, inlineCtx);
        figure.appendChild(cap);
      }
      return figure;
    }
    case "math": {
      const box = document.createElement("div");
      box.className = "sc-math-block";

      const row = document.createElement("div");
      row.className = "sc-math-row";

      const formula = document.createElement("div");
      formula.className = "sc-math-formula";
      renderTexInto(block.tex, formula, true, callbacks.macros);
      row.appendChild(formula);

      if (block.number) {
        const num = document.createElement("span");
        num.className = "sc-math-number";
        num.textContent = `(${block.number})`;
        row.appendChild(num);
      }
      box.appendChild(row);

      if (block.implemented_by.length > 0) {
        const bar = document.createElement("div");
        bar.className = "sc-math-impl-bar";
        const lbl = document.createElement("span");
        lbl.className = "sc-impl-label";
        lbl.textContent = "Implemented by: ";
        bar.appendChild(lbl);

        for (const anchorRef of block.implemented_by) {
          const chip = teleportLink(
            anchorRef.port,
            anchorRef.block,
            "sc-impl-chip",
            "implements",
          );
          chip.textContent = `${anchorRef.key} ↗`;
          bar.appendChild(chip);
        }
        box.appendChild(bar);
      }

      return box;
    }
    case "admonition": {
      const aside = document.createElement("aside");
      aside.className = `sc-admonition sc-admonition-${block.kind}`;

      const header = document.createElement("div");
      header.className = "sc-admonition-title";
      if (block.title && block.title.length > 0) {
        renderInlines(block.title, header, inlineCtx);
      } else {
        header.textContent = block.kind.toUpperCase();
      }
      aside.appendChild(header);

      const body = document.createElement("div");
      body.className = "sc-admonition-body";
      renderBlocks(block.children, body, callbacks);
      aside.appendChild(body);
      return aside;
    }
    case "figure": {
      const figure = document.createElement("figure");
      figure.className = "sc-figure";
      const img = document.createElement("img");
      img.className = "sc-figure-img";
      img.alt = block.alt;
      img.src = callbacks.resolveAssetUrl(block.asset);
      if (block.width) {
        img.style.width = block.width;
      }
      figure.appendChild(img);

      if ((block.caption && block.caption.length > 0) || block.number) {
        const cap = document.createElement("figcaption");
        cap.className = "sc-figure-caption";
        if (block.number) {
          const prefix = document.createElement("strong");
          prefix.textContent = `Figure ${block.number}: `;
          cap.appendChild(prefix);
        }
        if (block.caption) {
          renderInlines(block.caption, cap, inlineCtx);
        }
        figure.appendChild(cap);
      }
      return figure;
    }
    case "diagram":
      return renderDiagram(block, callbacks.resolveAssetUrl, inlineCtx);
    case "plot":
      return renderPlot(block, callbacks.resolveAssetUrl, inlineCtx);
    case "embed":
      return renderEmbed(block, callbacks.resolveAssetUrl, inlineCtx);
    case "portal_grid": {
      const grid = document.createElement("section");
      grid.className = "sc-portal-grid";
      for (const card of block.cards) {
        grid.appendChild(renderPortalCard(card, callbacks, inlineCtx));
      }
      return grid;
    }
    case "anchor":
      return renderAnchorBlock(block, callbacks, inlineCtx);
    case "html": {
      const div = document.createElement("div");
      div.className = "sc-raw-html";
      div.innerHTML = block.sanitized;
      return div;
    }
    case "bibliography":
      return null;
    case "error": {
      const box = document.createElement("div");
      box.className = "sc-error-block";
      const diag = callbacks.diagnostics[block.diagnostic];
      if (diag) {
        const loc = diag.span ? ` (${diag.span.file}:${diag.span.line})` : "";
        box.textContent = `[${diag.code}] ${diag.message}${loc}`;
      } else {
        box.textContent = `Directive compile error (diagnostic #${block.diagnostic})`;
      }
      return box;
    }
    case "custom": {
      const box = document.createElement("div");
      box.className = "sc-custom-block";
      box.textContent = `[custom:${block.renderer}]`;
      return box;
    }
    default:
      return null;
  }
}

function teleportLink(
  port: string,
  block: string,
  className: string,
  linkType: string,
): HTMLAnchorElement {
  const a = document.createElement("a");
  a.href = formatRoute(port, { kind: "block", value: block });
  a.className = className;
  a.dataset.nav = "teleport";
  a.dataset.linkType = linkType;
  return a;
}

/** Id of the shared hidden description for teleport cards (§12.5). */
export const TELEPORT_DESC_ID = "scop-teleport-desc";

/**
 * A card is a real link (§12.9): middle-click and assistive tech work. Plain clicks
 * are intercepted by the shell, which reads `data-nav` to pick zoom vs teleport.
 */
function renderPortalCard(
  card: PortalIR,
  _callbacks: RenderCallbacks,
  inlineCtx: InlineRenderContext,
): HTMLElement {
  const isChild = card.kind.type === "child";
  const a = document.createElement("a");
  a.href = formatRoute(card.target);
  a.className = [
    "sc-portal-card",
    `sc-emphasis-${card.emphasis}`,
    isChild ? "sc-portal-child" : "sc-portal-teleport",
  ].join(" ");
  a.dataset.targetPort = card.target;
  a.dataset.nav = isChild ? "zoom" : "teleport";
  if (card.kind.type === "teleport") {
    a.dataset.linkType = card.kind.link_type;
    a.setAttribute("aria-describedby", TELEPORT_DESC_ID);
  }

  const header = document.createElement("span");
  header.className = "sc-portal-header";

  const title = document.createElement("span");
  title.className = "sc-portal-title";
  renderInlines(card.title, title, inlineCtx);
  header.appendChild(title);

  const badge = document.createElement("span");
  badge.className = "sc-portal-badge";
  badge.setAttribute("aria-hidden", "true");
  badge.textContent =
    card.kind.type === "teleport" ? `↗ ${card.kind.link_type}` : "Zoom in →";
  header.appendChild(badge);
  a.appendChild(header);

  if (card.summary && card.summary.length > 0) {
    const sum = document.createElement("span");
    sum.className = "sc-portal-summary";
    renderInlines(card.summary, sum, inlineCtx);
    a.appendChild(sum);
  }
  return a;
}

function renderAnchorBlock(
  anchor: AnchorIR,
  callbacks: RenderCallbacks,
  inlineCtx: InlineRenderContext,
): HTMLElement {
  const showDrift = callbacks.showDrift !== false;
  const figure = document.createElement("figure");
  figure.className = showDrift ? `sc-anchor sc-drift-${anchor.drift.state}` : "sc-anchor";
  figure.dataset.anchorName = anchor.name;
  figure.dataset.anchorKey = anchor.key;

  const bar = document.createElement("figcaption");
  bar.className = "sc-anchor-header";

  const left = document.createElement("span");
  left.className = "sc-anchor-meta";

  const nameEl = document.createElement("strong");
  nameEl.className = "sc-anchor-name";
  nameEl.textContent = anchor.name;
  left.appendChild(nameEl);

  if (anchor.slice) {
    const { file, start_line, end_line } = anchor.slice;
    const text = `${file}:${start_line}–${end_line}`;
    const onOpen = callbacks.onOpen;
    const loc = document.createElement(onOpen ? "button" : "span");
    loc.className = "sc-anchor-loc";
    loc.textContent = onOpen ? text : ` · ${text}`;
    if (onOpen && loc instanceof HTMLButtonElement) {
      loc.type = "button";
      loc.title = "Open in editor";
      loc.addEventListener("click", () => onOpen("target", file, start_line));
    }
    left.appendChild(loc);
  }
  bar.appendChild(left);

  const right = document.createElement("span");
  right.className = "sc-anchor-actions";

  for (const eqRef of anchor.implements) {
    const eqLink = teleportLink(
      eqRef.port,
      eqRef.block,
      "sc-implements-pill",
      "implements",
    );
    eqLink.textContent = eqRef.number
      ? `Implements Eq. (${eqRef.number}) ↗`
      : `Implements ${eqRef.label} ↗`;
    right.appendChild(eqLink);
  }

  if (showDrift) {
    right.appendChild(driftPill(anchor));
    const onAck = callbacks.onAck;
    const state = anchor.drift.state;
    if (onAck && (state === "changed" || state === "moved")) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "sc-ack-btn";
      btn.textContent = "Mark reviewed";
      btn.title = "Record the current code as reviewed in scop.lock";
      btn.addEventListener("click", () => {
        btn.disabled = true;
        onAck(anchor.key);
      });
      right.appendChild(btn);
    }
  }

  bar.appendChild(right);
  figure.appendChild(bar);

  if (showDrift) {
    const note = driftNote(anchor);
    if (note) {
      figure.appendChild(note);
    }
  }

  if (anchor.slice) {
    const slice = renderSlice(anchor.slice, anchor.collapse === "signature");
    if (anchor.slice.stale) {
      slice.classList.add("sc-slice-stale");
    }
    figure.appendChild(slice);
  } else {
    const missing = document.createElement("div");
    missing.className = "sc-anchor-missing";
    missing.textContent = `Unresolved anchor target (${anchor.target.type})`;
    figure.appendChild(missing);
  }

  if (anchor.caption && anchor.caption.length > 0) {
    const cap = document.createElement("div");
    cap.className = "sc-anchor-caption";
    renderInlines(anchor.caption, cap, inlineCtx);
    figure.appendChild(cap);
  }

  return figure;
}

/**
 * A code slice with line numbers. With `:collapse: signature`, lines after the
 * signature start folded behind a toggle (§6.5.2); emphasis is slice-relative.
 */
function renderSlice(slice: CodeSliceIR, collapse: boolean): HTMLElement {
  const pre = document.createElement("pre");
  pre.className = "sc-code-block";
  const code = document.createElement("code");
  const emphSet = new Set(slice.emphasize);
  const sig = slice.signature_lines ?? 0;
  const foldable = collapse && sig > 0 && sig < slice.lines.length;

  slice.lines.forEach((hlLine, idx) => {
    const lineSpan = document.createElement("span");
    lineSpan.className = emphSet.has(idx + 1)
      ? "sc-code-line sc-code-line-emph"
      : "sc-code-line";
    if (foldable && idx >= sig) {
      lineSpan.classList.add("sc-code-line-folded");
    }

    const numSpan = document.createElement("span");
    numSpan.className = "sc-line-num";
    numSpan.textContent = String(slice.start_line + idx);
    lineSpan.appendChild(numSpan);

    const textSpan = document.createElement("span");
    textSpan.className = "sc-line-text";
    appendHlLine(textSpan, hlLine);
    lineSpan.appendChild(textSpan);
    code.appendChild(lineSpan);
  });
  pre.appendChild(code);
  if (!foldable) {
    return pre;
  }

  const hidden = slice.lines.length - sig;
  const wrap = document.createElement("div");
  wrap.className = "sc-slice sc-slice-collapsed";
  const toggle = document.createElement("button");
  toggle.type = "button";
  toggle.className = "sc-fold-toggle";
  const label = (expanded: boolean): string =>
    expanded ? "Hide body" : `⋯ ${hidden} more line${hidden === 1 ? "" : "s"}`;
  toggle.textContent = label(false);
  toggle.setAttribute("aria-expanded", "false");
  toggle.addEventListener("click", (ev) => {
    ev.stopPropagation();
    const expanded = wrap.classList.toggle("sc-slice-collapsed") === false;
    toggle.setAttribute("aria-expanded", String(expanded));
    toggle.textContent = label(expanded);
  });
  wrap.appendChild(pre);
  wrap.appendChild(toggle);
  return wrap;
}

const DRIFT_LABELS: Record<AnchorIR["drift"]["state"], string> = {
  fresh: "Code matches the last review.",
  moved: "Same code, new location: review and run `scopic check --fix-moved` or `--ack`.",
  changed: "Code changed since the last review: check that the prose still holds, then `scopic check --ack`.",
  broken: "The target cannot be found.",
};

/** State pill; unreviewed anchors (no baseline yet) say so instead of "fresh". */
function driftPill(anchor: AnchorIR): HTMLElement {
  const { state, baselined } = anchor.drift;
  const pill = document.createElement("span");
  const unreviewed = state === "fresh" && !baselined;
  pill.className = `sc-drift-pill sc-drift-${unreviewed ? "unbaselined" : state}`;
  pill.textContent = unreviewed ? "unreviewed" : state;
  pill.title = unreviewed
    ? "No baseline in scop.lock yet: run `scopic check --baseline`."
    : DRIFT_LABELS[state];
  return pill;
}

function loc(l: { file: string; path: string; start_line: number }): string {
  return l.path.startsWith("L") ? `${l.file}:${l.path}` : `${l.file}#${l.path} (line ${l.start_line})`;
}

/** Moved/Changed relocation, Broken candidates, stale slice (§7.4). */
function driftNote(anchor: AnchorIR): HTMLElement | null {
  const { state, relocated_to, candidates } = anchor.drift;
  const lines: string[] = [];
  if (relocated_to) {
    lines.push(
      state === "moved" ? `Moved to ${loc(relocated_to)}.` : `Not found; closest match at ${loc(relocated_to)}.`,
    );
  }
  if (state === "broken" && candidates.length > 0) {
    lines.push(`The code exists ${candidates.length} times: ${candidates.map(loc).join("; ")}.`);
  }
  if (anchor.slice?.stale) {
    lines.push("Showing the last known lines; they may no longer be this code.");
  }
  if (lines.length === 0) {
    return null;
  }
  const note = document.createElement("div");
  note.className = `sc-drift-note sc-drift-${state}`;
  note.setAttribute("role", "note");
  for (const text of lines) {
    const p = document.createElement("p");
    p.textContent = text;
    note.appendChild(p);
  }
  return note;
}
