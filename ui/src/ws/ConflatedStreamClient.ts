/**
 * Conflated UI stream client for `GET /ws/v1/stream`.
 *
 * - 3 000 ms stale watchdog (no frame / heartbeat => `stale`)
 * - 1 000 ms server heartbeat understanding
 * - 0 ms kill-latch dispatch (priority frames bypass any UI batching)
 * - monotonic `seq` gap detection => `onResync` so callers refetch REST snapshots
 * - jittered exponential reconnect backoff (500 ms .. 15 000 ms)
 * - cross-tab fan-out via `BroadcastChannel("truefill_safety_state")`
 *
 * No money math lives here: payloads are passed through as integer-only JSON.
 */

export const STREAM_STALE_MS = 3_000;
export const BACKOFF_MIN_MS = 500;
export const BACKOFF_MAX_MS = 15_000;
export const SAFETY_CHANNEL = "truefill_safety_state";
export const TOPIC_KILL_LATCH = "tf.kill.latch";

export type StreamStatus = "connecting" | "open" | "stale" | "closed";

export interface StreamFrameEnvelope {
  type?: string;
  seq?: number;
  priority?: boolean;
  topic?: string;
  key?: string;
  payload?: unknown;
  ts_ms?: number;
  server_ts_ms?: number;
}

export interface ConflatedStreamOptions {
  url?: string;
  topics?: string[];
  onFrame?: (frame: StreamFrameEnvelope) => void;
  onSnapshot?: (payload: unknown) => void;
  onKill?: (payload: unknown) => void;
  onStatus?: (status: StreamStatus) => void;
  onResync?: () => void;
  /** Injectable for tests. */
  webSocketFactory?: (url: string) => WebSocket;
  random?: () => number;
}

/** Full-jitter exponential backoff bounded to `[500, 15000]` ms. */
export function backoffDelayMs(attempt: number, random: () => number = Math.random): number {
  const cap = Math.min(BACKOFF_MAX_MS, BACKOFF_MIN_MS * 2 ** Math.min(attempt, 10));
  const jitter = Math.floor(random() * (cap - BACKOFF_MIN_MS + 1));
  return Math.min(BACKOFF_MAX_MS, BACKOFF_MIN_MS + jitter);
}

function defaultUrl(): string {
  if (typeof window === "undefined") return "/ws/v1/stream";
  const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
  return `${proto}//${window.location.host}/ws/v1/stream`;
}

export class ConflatedStreamClient {
  private readonly opts: ConflatedStreamOptions;
  private socket: WebSocket | null = null;
  private status: StreamStatus = "closed";
  private lastSeq = 0;
  private attempt = 0;
  private stopped = true;
  private watchdog: ReturnType<typeof setInterval> | null = null;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private lastFrameAt = 0;
  private channel: BroadcastChannel | null = null;

  constructor(opts: ConflatedStreamOptions = {}) {
    this.opts = opts;
  }

  getStatus(): StreamStatus {
    return this.status;
  }

  start(): void {
    if (!this.stopped) return;
    this.stopped = false;
    if (typeof BroadcastChannel !== "undefined") {
      this.channel = new BroadcastChannel(SAFETY_CHANNEL);
      this.channel.onmessage = (ev: MessageEvent<{ type?: string; payload?: unknown }>) => {
        if (ev.data?.type === "KILL_LATCH") this.opts.onKill?.(ev.data.payload);
      };
    }
    this.connect();
    this.watchdog = setInterval(() => this.checkStale(), 500);
  }

  stop(): void {
    this.stopped = true;
    if (this.watchdog) clearInterval(this.watchdog);
    if (this.reconnectTimer) clearTimeout(this.reconnectTimer);
    this.watchdog = null;
    this.reconnectTimer = null;
    this.socket?.close();
    this.socket = null;
    this.channel?.close();
    this.channel = null;
    this.setStatus("closed");
  }

  private setStatus(next: StreamStatus): void {
    if (this.status === next) return;
    this.status = next;
    this.opts.onStatus?.(next);
  }

  private connect(): void {
    this.setStatus("connecting");
    const url = this.opts.url ?? defaultUrl();
    const sock = this.opts.webSocketFactory ? this.opts.webSocketFactory(url) : new WebSocket(url);
    this.socket = sock;
    sock.onopen = () => {
      this.attempt = 0;
      this.lastFrameAt = Date.now();
      this.setStatus("open");
      const topics = this.opts.topics ?? [];
      if (topics.length > 0) {
        sock.send(JSON.stringify({ type: "Subscribe", topics }));
      }
    };
    sock.onmessage = (ev: MessageEvent<string>) => this.handleMessage(ev.data);
    sock.onclose = () => this.scheduleReconnect();
    sock.onerror = () => sock.close();
  }

  /** Exposed for unit tests. */
  handleMessage(raw: string): void {
    let frame: StreamFrameEnvelope;
    try {
      frame = JSON.parse(raw) as StreamFrameEnvelope;
    } catch {
      return;
    }
    this.lastFrameAt = Date.now();
    if (this.status === "stale") this.setStatus("open");
    if (frame.type === "Heartbeat") return;
    if (frame.type === "Snapshot") {
      this.lastSeq = frame.seq ?? 0;
      this.opts.onSnapshot?.(frame.payload);
      return;
    }
    if (frame.type === "Error") return;
    if (typeof frame.seq === "number") {
      if (this.lastSeq > 0 && frame.seq > this.lastSeq + 1) {
        this.opts.onResync?.();
      }
      if (frame.seq > this.lastSeq) this.lastSeq = frame.seq;
    }
    if (frame.topic === TOPIC_KILL_LATCH) {
      // 0 ms: dispatch before any other handler, then fan out to other tabs.
      this.opts.onKill?.(frame.payload);
      this.channel?.postMessage({ type: "KILL_LATCH", payload: frame.payload });
    }
    this.opts.onFrame?.(frame);
  }

  /** Exposed for unit tests. */
  checkStale(now: number = Date.now()): void {
    if (this.status === "open" && now - this.lastFrameAt > STREAM_STALE_MS) {
      this.setStatus("stale");
    }
  }

  private scheduleReconnect(): void {
    if (this.stopped) return;
    this.setStatus("closed");
    const delay = backoffDelayMs(this.attempt++, this.opts.random);
    this.reconnectTimer = setTimeout(() => {
      if (!this.stopped) {
        this.opts.onResync?.();
        this.connect();
      }
    }, delay);
  }
}
