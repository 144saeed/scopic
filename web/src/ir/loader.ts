    import type { MapIR, PortIR } from './generated';

export type PortId = string;

    export interface EmbeddedBundle {
      manifest: MapIR;
      ports: Record<PortId, PortIR>;
    }

    declare global {
      interface Window {
        __SCOPIC_BUNDLE__?: EmbeddedBundle;
      }
    }

    export interface MapDataSource {
      loadManifest(): Promise<MapIR>;
      loadPort(id: PortId): Promise<PortIR>;
    }

    export function createDataSource(): MapDataSource {
      const embedded = typeof window !== 'undefined' ? window.__SCOPIC_BUNDLE__ : undefined;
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
        };
      }

      const cache = new Map<PortId, PortIR>();
      return {
        async loadManifest(): Promise<MapIR> {
          const res = await fetch('./manifest.json', { cache: 'no-store' });
          if (!res.ok) {
            throw new Error(`Failed to fetch manifest.json (${res.status})`);
          }
          return (await res.json()) as MapIR;
        },
        async loadPort(id: PortId): Promise<PortIR> {
          const hit = cache.get(id);
          if (hit) return hit;
          const res = await fetch(`./ports/${encodeURIComponent(id)}.json`, { cache: 'no-store' });
          if (!res.ok) {
            throw new Error(`Failed to fetch port '${id}' (${res.status})`);
          }
          const shard = (await res.json()) as PortIR;
          cache.set(id, shard);
          return shard;
        },
      };
    }
    