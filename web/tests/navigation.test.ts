    // @vitest-environment jsdom
    import { describe, expect, it } from 'vitest';
    import type { MapIR, PortIR } from '../src/ir/generated';
    import { ScopicApp } from '../src/main';

    describe('ScOpic Web Shell navigation', () => {
      it('renders root port, zooms into child portal card, and navigates back via breadcrumb', async () => {
        document.body.innerHTML = '<div id="scopic-app"></div>';
        const mountEl = document.getElementById('scopic-app')!;

        const manifest: MapIR = {
          ir_version: '1.0.0',
          content_hash: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
          generator: { name: 'scopic', version: '0.1.0' },
          map: {
            title: 'Demo Map',
            description: null,
            namespace: null,
            root: 'index',
            format_version: 1,
            numbering: 'map',
            math_macros: [],
            show_drift: true,
          },
          target: {
            mode: 'in_repo',
            remote: null,
            revision: null,
            pinned_revision: null,
            dirty: false,
            license: null,
          },
          ports: [
            {
              id: 'index',
              title: 'Overview',
              summary: null,
              parent: null,
              children: ['solver'],
              depth: 0,
              preorder: 0,
              emphasis: 'normal',
              group: null,
              tags: [],
              shard_hash: '11111111111111111111111111111111',
              shard_bytes: 100n,
              drift: { fresh: 0, moved: 0, changed: 0, broken: 0 },
              diagnostics: { error: 0, warning: 0, info: 0, hint: 0 },
              runtimes: [],
              source_path: 'index.md',
            },
            {
              id: 'solver',
              title: 'Solver Core',
              summary: [{ type: 'text', text: 'Integration loop' }],
              parent: 'index',
              children: [],
              depth: 1,
              preorder: 1,
              emphasis: 'normal',
              group: null,
              tags: [],
              shard_hash: '22222222222222222222222222222222',
              shard_bytes: 100n,
              drift: { fresh: 1, moved: 0, changed: 0, broken: 0 },
              diagnostics: { error: 0, warning: 0, info: 0, hint: 0 },
              runtimes: [],
              source_path: 'solver.md',
            },
          ],
          cross_links: [],
          trails: [],
          labels: [],
          aliases: [],
          runtimes: [],
          diagnostics: { error: 0, warning: 0, info: 0, hint: 0 },
          map_diagnostics: [],
          dev_rev: null,
          search: null,
          overlays: null,
          federation: null,
        };

        const ports: Record<string, PortIR> = {
          index: {
            ir_version: '1.0.0',
            id: 'index',
            content_hash: '11111111111111111111111111111111',
            title: [{ type: 'text', text: 'Overview' }],
            blocks: [
              {
                id: 'b-1',
                type: 'portal_grid',
                cards: [
                  {
                    target: 'solver',
                    kind: { type: 'child' },
                    title: [{ type: 'text', text: 'Solver Core' }],
                    summary: [{ type: 'text', text: 'Integration loop' }],
                    teaser: null,
                    emphasis: 'normal',
                    group: null,
                    auto: false,
                  },
                ],
              },
            ],
            bibliography: [],
            footnotes: [],
            diagnostics: [],
            source_path: 'index.md',
          },
          solver: {
            ir_version: '1.0.0',
            id: 'solver',
            content_hash: '22222222222222222222222222222222',
            title: [{ type: 'text', text: 'Solver Core' }],
            blocks: [
              {
                id: 'b-2',
                type: 'anchor',
                key: 'solver/step',
                name: 'step',
                target: { type: 'symbol', file: 'src/lib.rs', path: 'step' },
                caption: null,
                implements: [],
                collapse: 'full',
                slice: {
                  file: 'src/lib.rs',
                  lang: 'rust',
                  start_line: 1,
                  end_line: 1,
                  symbol_kind: 'function',
                  qualified_path: 'step',
                  signature_lines: 1,
                  lines: [[[0, 'pub fn step() {}']]],
                  emphasize: [],
                  stale: false,
                },
                drift: { state: 'fresh', baselined: false, relocated_to: null, candidates: [] },
              },
            ],
            bibliography: [],
            footnotes: [],
            diagnostics: [],
            source_path: 'solver.md',
          },
        };

        const app = new ScopicApp(mountEl, {
          loadManifest: async () => manifest,
          loadPort: async (id) => ports[id]!,
        });
        await app.mount();

        expect(mountEl.querySelector('h1')?.textContent).toBe('Overview');
        const card = mountEl.querySelector<HTMLButtonElement>('.sc-portal-card');
        expect(card).not.toBeNull();

        card!.click();
        await new Promise((r) => setTimeout(r, 10));

        expect(mountEl.querySelector('h1')?.textContent).toBe('Solver Core');
        expect(mountEl.querySelector('.sc-line-text')?.textContent).toBe('pub fn step() {}');

        const crumbs = mountEl.querySelectorAll<HTMLButtonElement>('.sc-crumb');
        expect(crumbs.length).toBe(2);
        crumbs[0]!.click();
        await new Promise((r) => setTimeout(r, 10));

        expect(mountEl.querySelector('h1')?.textContent).toBe('Overview');
      });
    });
    