import type { PortId } from '../ir/loader';
    import type { MapIR, PortSummaryIR } from '../ir/generated';

    export interface RouteState {
      portId: PortId;
      focus?: string;
    }

    export function parseHashRoute(hash: string, manifest: MapIR): RouteState {
      const clean = hash.replace(/^#\/?/, '');
      const parts = clean.split('/').filter(Boolean);
      if (parts[0] === 'port' && parts[1]) {
        const candidate = decodeURIComponent(parts[1]);
        const valid = manifest.ports.some((p) => p.id === candidate);
        const aliasHit = manifest.aliases.find((a) => a.alias === candidate);
        const resolved = valid ? candidate : aliasHit ? aliasHit.port : manifest.map.root;
        return {
          portId: resolved,
          focus: parts[2] ? decodeURIComponent(parts[2]) : undefined,
        };
      }
      return { portId: manifest.map.root };
    }

    export function buildBreadcrumbChain(manifest: MapIR, portId: PortId): PortSummaryIR[] {
      const byId = new Map<PortId, PortSummaryIR>(manifest.ports.map((p) => [p.id, p]));
      const chain: PortSummaryIR[] = [];
      let curr: PortSummaryIR | undefined = byId.get(portId);
      const guard = new Set<PortId>();
      while (curr && !guard.has(curr.id)) {
        guard.add(curr.id);
        chain.push(curr);
        curr = curr.parent ? byId.get(curr.parent) : undefined;
      }
      return chain.reverse();
    }
    