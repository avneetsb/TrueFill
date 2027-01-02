import { describe, expect, it, vi } from "vitest";
import {
  BACKOFF_MAX_MS,
  BACKOFF_MIN_MS,
  ConflatedStreamClient,
  STREAM_STALE_MS,
  backoffDelayMs,
} from "./ConflatedStreamClient";

describe("ConflatedStreamClient", () => {
  it("keeps jittered backoff inside 500..15000 ms", () => {
    for (let attempt = 0; attempt < 30; attempt++) {
      for (const r of [0, 0.5, 0.999999]) {
        const d = backoffDelayMs(attempt, () => r);
        expect(d).toBeGreaterThanOrEqual(BACKOFF_MIN_MS);
        expect(d).toBeLessThanOrEqual(BACKOFF_MAX_MS);
      }
    }
  });

  it("passes snapshots through and detects sequence gaps", () => {
    const onSnapshot = vi.fn();
    const onResync = vi.fn();
    const onFrame = vi.fn();
    const c = new ConflatedStreamClient({ onSnapshot, onResync, onFrame });
    c.handleMessage(JSON.stringify({ type: "Snapshot", seq: 0, payload: { a: 1 } }));
    expect(onSnapshot).toHaveBeenCalledWith({ a: 1 });
    c.handleMessage(JSON.stringify({ seq: 1, topic: "x", payload: 1 }));
    c.handleMessage(JSON.stringify({ seq: 2, topic: "x", payload: 2 }));
    expect(onResync).not.toHaveBeenCalled();
    c.handleMessage(JSON.stringify({ seq: 5, topic: "x", payload: 5 }));
    expect(onResync).toHaveBeenCalledTimes(1);
    expect(onFrame).toHaveBeenCalledTimes(3);
  });

  it("dispatches kill latch frames immediately", () => {
    const onKill = vi.fn();
    const c = new ConflatedStreamClient({ onKill });
    c.handleMessage(JSON.stringify({ seq: 1, priority: true, topic: "tf.kill.latch", payload: { killed: true } }));
    expect(onKill).toHaveBeenCalledWith({ killed: true });
  });

  it("ignores malformed frames and heartbeats", () => {
    const onFrame = vi.fn();
    const c = new ConflatedStreamClient({ onFrame });
    c.handleMessage("not json");
    c.handleMessage(JSON.stringify({ type: "Heartbeat", server_ts_ms: 1 }));
    expect(onFrame).not.toHaveBeenCalled();
  });

  it("flags the feed stale after 3000 ms of silence", () => {
    const statuses: string[] = [];
    class FakeSocket {
      onopen: (() => void) | null = null;
      onmessage: ((e: MessageEvent<string>) => void) | null = null;
      onclose: (() => void) | null = null;
      onerror: (() => void) | null = null;
      send = vi.fn();
      close = vi.fn();
    }
    const sock = new FakeSocket();
    const c = new ConflatedStreamClient({
      webSocketFactory: () => sock as unknown as WebSocket,
      onStatus: (s) => statuses.push(s),
    });
    vi.useFakeTimers();
    c.start();
    sock.onopen?.();
    c.checkStale(Date.now() + STREAM_STALE_MS + 1);
    c.stop();
    vi.useRealTimers();
    expect(statuses).toContain("open");
    expect(statuses).toContain("stale");
  });
});
