import type { PortId } from '../ir/loader';
    import type { AnchorIR, BlockIR, PortalIR } from '../ir/generated';
    import { renderInlines } from './inlines';

    export interface RenderCallbacks {
      onNavigatePort: (targetId: PortId, sourceCardEl: HTMLElement) => void;
    }

    export function renderBlocks(
      blocks: readonly BlockIR[],
      container: HTMLElement,
      callbacks: RenderCallbacks,
    ): void {
      for (const block of blocks) {
        const el = renderSingleBlock(block, callbacks);
        if (el) {
          el.dataset.blockId = block.id;
          container.appendChild(el);
        }
      }
    }

    function renderSingleBlock(block: BlockIR, callbacks: RenderCallbacks): HTMLElement | null {
      switch (block.type) {
        case 'heading': {
          const level = Math.min(Math.max(block.level, 1), 6);
          const h = document.createElement(`h${level}`);
          h.id = block.slug;
          h.className = `sc-heading sc-h${level}`;
          renderInlines(block.inlines, h);
          return h;
        }
        case 'paragraph': {
          const p = document.createElement('p');
          p.className = 'sc-paragraph';
          renderInlines(block.inlines, p);
          return p;
        }
        case 'portal_grid': {
          const grid = document.createElement('section');
          grid.className = 'sc-portal-grid';
          for (const card of block.cards) {
            grid.appendChild(renderPortalCard(card, callbacks));
          }
          return grid;
        }
        case 'anchor':
          return renderAnchorBlock(block);
        case 'error': {
          const box = document.createElement('div');
          box.className = 'sc-error-block';
          box.textContent = `Directive compile error (diagnostic #${block.diagnostic})`;
          return box;
        }
        case 'custom': {
          const box = document.createElement('div');
          box.className = 'sc-custom-block';
          box.textContent = `[custom:${block.renderer}]`;
          return box;
        }
      }
    }

    function renderPortalCard(card: PortalIR, callbacks: RenderCallbacks): HTMLElement {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = `sc-portal-card sc-emphasis-${card.emphasis}`;
      btn.dataset.targetPort = card.target;

      const header = document.createElement('div');
      header.className = 'sc-portal-header';

      const title = document.createElement('span');
      title.className = 'sc-portal-title';
      renderInlines(card.title, title);
      header.appendChild(title);

      const badge = document.createElement('span');
      badge.className = 'sc-portal-badge';
      badge.textContent = card.kind.type === 'child' ? 'Zoom in →' : `↗ ${card.kind.link_type}`;
      header.appendChild(badge);
      btn.appendChild(header);

      if (card.summary && card.summary.length > 0) {
        const sum = document.createElement('p');
        sum.className = 'sc-portal-summary';
        renderInlines(card.summary, sum);
        btn.appendChild(sum);
      }

      btn.addEventListener('click', () => {
        callbacks.onNavigatePort(card.target, btn);
      });

      return btn;
    }

    function renderAnchorBlock(anchor: AnchorIR): HTMLElement {
      const figure = document.createElement('figure');
      figure.className = `sc-anchor sc-drift-${anchor.drift.state}`;
      figure.id = `anchor-${anchor.name}`;

      const bar = document.createElement('figcaption');
      bar.className = 'sc-anchor-header';

      const left = document.createElement('span');
      left.className = 'sc-anchor-meta';

      const nameEl = document.createElement('strong');
      nameEl.className = 'sc-anchor-name';
      nameEl.textContent = anchor.name;
      left.appendChild(nameEl);

      if (anchor.slice) {
        const loc = document.createElement('span');
        loc.className = 'sc-anchor-loc';
        loc.textContent = ` · ${anchor.slice.file}:${anchor.slice.start_line}–${anchor.slice.end_line}`;
        left.appendChild(loc);
      }
      bar.appendChild(left);

      const pill = document.createElement('span');
      pill.className = `sc-drift-pill sc-drift-${anchor.drift.state}`;
      pill.textContent = anchor.drift.state;
      bar.appendChild(pill);
      figure.appendChild(bar);

      if (anchor.slice) {
        const pre = document.createElement('pre');
        pre.className = 'sc-code-block';
        const code = document.createElement('code');
        anchor.slice.lines.forEach((hlLine, idx) => {
          const lineSpan = document.createElement('span');
          lineSpan.className = 'sc-code-line';

          const numSpan = document.createElement('span');
          numSpan.className = 'sc-line-num';
          numSpan.textContent = String((anchor.slice?.start_line ?? 1) + idx);
          lineSpan.appendChild(numSpan);

          const textSpan = document.createElement('span');
          textSpan.className = 'sc-line-text';
          for (const [, text] of hlLine) {
            textSpan.appendChild(document.createTextNode(text));
          }
          lineSpan.appendChild(textSpan);
          code.appendChild(lineSpan);
        });
        pre.appendChild(code);
        figure.appendChild(pre);
      } else {
        const missing = document.createElement('div');
        missing.className = 'sc-anchor-missing';
        missing.textContent = `Unresolved anchor target (${anchor.target.type})`;
        figure.appendChild(missing);
      }

      if (anchor.caption && anchor.caption.length > 0) {
        const cap = document.createElement('div');
        cap.className = 'sc-anchor-caption';
        renderInlines(anchor.caption, cap);
        figure.appendChild(cap);
      }

      return figure;
    }
    