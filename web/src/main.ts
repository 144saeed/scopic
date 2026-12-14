import type { PortId } from './ir/loader';
    import type { MapIR } from './ir/generated';
    import { createDataSource, type MapDataSource } from './ir/loader';
    import { animateFlipTransition } from './nav/flip';
    import { buildBreadcrumbChain, parseHashRoute } from './nav/router';
    import { renderBlocks } from './render/blocks';
    import { renderInlines } from './render/inlines';

    export class ScopicApp {
      private manifest!: MapIR;
      private pendingFlipRect: DOMRect | null = null;

      constructor(
        private readonly rootEl: HTMLElement,
        private readonly dataSource: MapDataSource,
      ) {}

      async mount(): Promise<void> {
        this.manifest = await this.dataSource.loadManifest();
        window.addEventListener('hashchange', () => {
          void this.renderCurrentRoute();
        });
        await this.renderCurrentRoute();
      }

      navigateTo(portId: PortId, sourceEl?: HTMLElement): void {
        this.pendingFlipRect = sourceEl ? sourceEl.getBoundingClientRect() : null;
        const nextHash = `#/port/${encodeURIComponent(portId)}`;
        if (window.location.hash === nextHash) {
          void this.renderCurrentRoute();
        } else {
          window.location.hash = nextHash;
        }
      }

      async renderCurrentRoute(): Promise<void> {
        const route = parseHashRoute(window.location.hash, this.manifest);
        const port = await this.dataSource.loadPort(route.portId);
        const chain = buildBreadcrumbChain(this.manifest, route.portId);

        this.rootEl.innerHTML = '';

        // Top navigation & breadcrumb bar
        const nav = document.createElement('header');
        nav.className = 'sc-topbar';

        const mapTitle = document.createElement('span');
        mapTitle.className = 'sc-map-title';
        mapTitle.textContent = this.manifest.map.title;
        nav.appendChild(mapTitle);

        const crumbs = document.createElement('nav');
        crumbs.className = 'sc-breadcrumbs';
        crumbs.setAttribute('aria-label', 'Breadcrumb');
        chain.forEach((item, idx) => {
          if (idx > 0) {
            const sep = document.createElement('span');
            sep.className = 'sc-crumb-sep';
            sep.textContent = '/';
            crumbs.appendChild(sep);
          }
          const btn = document.createElement('button');
          btn.type = 'button';
          btn.className =
            item.id === route.portId ? 'sc-crumb sc-crumb-active' : 'sc-crumb';
          btn.textContent = item.title;
          btn.addEventListener('click', () => this.navigateTo(item.id));
          crumbs.appendChild(btn);
        });
        nav.appendChild(crumbs);
        this.rootEl.appendChild(nav);

        // Main Port article stage
        const article = document.createElement('main');
        article.className = 'sc-port-stage';

        const header = document.createElement('div');
        header.className = 'sc-port-header';
        const h1 = document.createElement('h1');
        h1.className = 'sc-port-title';
        renderInlines(port.title, h1);
        header.appendChild(h1);
        article.appendChild(header);

        const body = document.createElement('div');
        body.className = 'sc-port-body';
        renderBlocks(port.blocks, body, {
          onNavigatePort: (targetId, cardEl) => this.navigateTo(targetId, cardEl),
        });
        article.appendChild(body);
        this.rootEl.appendChild(article);

        const flipRect = this.pendingFlipRect;
        this.pendingFlipRect = null;
        animateFlipTransition(flipRect, article);

        if (route.focus) {
          const focusEl = document.getElementById(`anchor-${route.focus}`);
          focusEl?.scrollIntoView({ behavior: 'smooth', block: 'center' });
        }
      }
    }

    if (typeof document !== 'undefined') {
      const mountNode = document.getElementById('scopic-app');
      if (mountNode) {
        const app = new ScopicApp(mountNode, createDataSource());
        void app.mount();
      }
    }
    