/**
 * Dev transport (§4.7, §10.7): one WebSocket to `scopic serve`. Reconnects with
 * backoff; on (re)connect it says hello and re-subscribes the current Ports.
 */
import type { ClientMsg, DiagnosticIR, MapIR, PortIR, ServerMsg } from "./generated";

export interface DevConfig {
  /** Path + session query, e.g. `/__scop/ws?session=…` (inlined by the server). */
  ws: string;
}

declare global {
  interface Window {
    __SCOPIC_DEV__?: DevConfig;
  }
}

export interface DevHooks {
  onMap(manifest: MapIR, changed: string[], removed: string[]): void;
  onPort(port: PortIR): void;
  onCompiling(): void;
  onFatal(diagnostic: DiagnosticIR): void;
  onReload(): void;
  onAckResult(keys: string[], ok: boolean, message: string | null): void;
}

type SocketCtor = new (url: string) => WebSocket;

const MAX_BACKOFF_MS = 5000;

export class DevChannel {
  private socket: WebSocket | null = null;
  private subscribed: string[] = [];
  private backoff = 250;
  private closed = false;

  constructor(
    private readonly url: string,
    private readonly irVersion: string,
    private readonly hooks: DevHooks,
    private readonly Socket: SocketCtor = WebSocket,
  ) {}

  connect(): void {
    const ws = new this.Socket(this.url);
    this.socket = ws;
    ws.onopen = () => {
      this.backoff = 250;
      this.send({ type: "hello", shell_ir_version: this.irVersion, have_manifest: null });
      if (this.subscribed.length > 0) {
        this.send({ type: "subscribe", ports: this.subscribed });
      }
    };
    ws.onmessage = (ev: MessageEvent) => {
      if (typeof ev.data !== "string") return;
      let msg: ServerMsg;
      try {
        msg = JSON.parse(ev.data) as ServerMsg;
      } catch {
        return;
      }
      this.dispatch(msg);
    };
    ws.onclose = () => {
      if (this.closed) return;
      setTimeout(() => this.connect(), this.backoff);
      this.backoff = Math.min(MAX_BACKOFF_MS, this.backoff * 2);
    };
  }

  /** Replace the subscription (current + prefetched Ports). */
  subscribe(ports: string[]): void {
    this.subscribed = [...new Set(ports)].sort();
    this.send({ type: "subscribe", ports: this.subscribed });
  }

  /** "Mark reviewed" (§7.7). */
  ack(keys: string[]): void {
    this.send({ type: "ack", keys });
  }

  /** Open a source location in the configured editor (§10.8). */
  openInEditor(origin: "map" | "target", file: string, line: number): void {
    this.send({ type: "open_in_editor", origin, file, line });
  }

  close(): void {
    this.closed = true;
    this.socket?.close();
  }

  private dispatch(msg: ServerMsg): void {
    switch (msg.type) {
      case "map_updated":
        this.hooks.onMap(msg.manifest, msg.changed, msg.removed);
        break;
      case "port_updated":
        this.hooks.onPort(msg.port);
        break;
      case "compiling":
        this.hooks.onCompiling();
        break;
      case "fatal":
        this.hooks.onFatal(msg.diagnostic);
        break;
      case "shell_reload":
        this.hooks.onReload();
        break;
      case "ack_result":
        this.hooks.onAckResult(msg.keys, msg.ok, msg.message);
        break;
      default:
        break; // hello
    }
  }

  private send(msg: ClientMsg): void {
    if (this.socket?.readyState === 1) {
      this.socket.send(JSON.stringify(msg));
    }
  }
}
