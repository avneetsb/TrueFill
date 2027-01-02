import { afterEach, describe, expect, it, vi } from "vitest";
import { base64ToBytes, bytesToBase64, encodeBlobKeyPath, formatBytes } from "./encoding";
import {
  api,
  ApiProblemError,
  formatBpsPct,
  formatPaiseInr,
  formatPrice1e4,
  formatStorageBytes,
  onApiVersionMismatch,
  requestJson,
  resetApiClientStateForTests,
  setCsrfToken,
} from "./api";

afterEach(() => {
  vi.unstubAllGlobals();
  resetApiClientStateForTests();
});

describe("encoding helpers", () => {
  it("encodes nested blob keys safely while removing traversal segments", () => {
    expect(encodeBlobKeyPath("docs/my report (1).pdf")).toBe("docs/my%20report%20(1).pdf");
    expect(encodeBlobKeyPath("../secret//notes.txt")).toBe("secret/notes.txt");
    expect(encodeBlobKeyPath("plain.txt")).toBe("plain.txt");
  });

  it("round-trips bytes through base64 losslessly", () => {
    const sample = new Uint8Array([0, 1, 65, 127, 128, 254, 255]);
    const encoded = bytesToBase64(sample);
    const decoded = base64ToBytes(encoded);
    expect(Array.from(decoded)).toEqual(Array.from(sample));
  });

  it("formats byte sizes cleanly", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(2048)).toBe("2.0 KB");
    expect(formatBytes(2 * 1024 * 1024)).toBe("2.0 MB");
  });
});

describe("pure integer fixed-point formatters (zero float math)", () => {
  it("formats exact paise into Indian INR notation", () => {
    expect(formatPaiseInr(0)).toBe("₹0.00");
    expect(formatPaiseInr(12_345_678)).toBe("₹1,23,456.78");
    expect(formatPaiseInr(125_000_000)).toBe("₹12,50,000.00");
    expect(formatPaiseInr(-505)).toBe("−₹5.05");
    expect(formatPaiseInr(9_876_543_210n)).toBe("₹9,87,65,432.10");
  });

  it("formats exact 1e-4 price integers without float division", () => {
    expect(formatPrice1e4(245_005_000)).toBe("24,500.50");
    expect(formatPrice1e4(1_234_567)).toBe("123.4567");
    expect(formatPrice1e4(-15_000)).toBe("−1.50");
  });

  it("formats integer basis points and storage bytes cleanly", () => {
    expect(formatBpsPct(9_960)).toBe("99.60%");
    expect(formatBpsPct(10_000)).toBe("100.00%");
    expect(formatStorageBytes(14_500_000_000)).toBe("14.50 GB");
    expect(formatStorageBytes(48_000_000)).toBe("48.0 MB");
  });
});

describe("requestJson", () => {
  it("returns parsed JSON on 200 and surfaces RFC 7807 ApiProblemError on error", async () => {
    const mockFetch = vi
      .fn()
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ ok: true }), {
          status: 200,
          headers: {
            "Content-Type": "application/json",
            "x-truefill-api-version": "2026-12-01",
          },
        }),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            code: "ERR_VALIDATION_FAILED",
            message: "Validation failed",
            detail: "Override reason too short",
            status: 400,
            title: "Bad Request",
            type: "https://truefill.local/problems/err-validation-failed",
            retryable: false,
            fields: { reason: "minimum 12 chars" },
          }),
          {
            status: 400,
            headers: {
              "Content-Type": "application/problem+json",
              "x-truefill-api-version": "2026-12-01",
            },
          },
        ),
      )
      .mockResolvedValueOnce(new Response(null, { status: 204 }));

    vi.stubGlobal("fetch", mockFetch);
    await expect(requestJson<{ ok: boolean }>("/api/v1/test")).resolves.toEqual({ ok: true });
    const getCallHeaders = (mockFetch.mock.calls[0]?.[1]?.headers ?? {}) as Record<string, string>;
    expect(getCallHeaders["Content-Type"]).toBeUndefined();

    await expect(requestJson("/api/v1/bad")).rejects.toMatchObject({
      name: "ApiProblemError",
      code: "ERR_VALIDATION_FAILED",
      status: 400,
      detail: "Override reason too short",
    } satisfies Partial<ApiProblemError>);

    await expect(requestJson<void>("/api/v1/del", { method: "DELETE" })).resolves.toBeUndefined();
  });

  it("injects X-CSRF-Token and UUIDv4 X-Idempotency-Key on mutations and detects API version drift", async () => {
    setCsrfToken("csrf-bound-token-abc");
    const mismatches: Array<[string, string]> = [];
    const unsubscribe = onApiVersionMismatch((prev, next) => {
      mismatches.push([prev, next]);
    });

    const mockFetch = vi
      .fn()
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ ok: true }), {
          status: 200,
          headers: {
            "Content-Type": "application/json",
            "x-truefill-api-version": "2026-12-01",
          },
        }),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ ok: true }), {
          status: 200,
          headers: {
            "Content-Type": "application/json",
            "x-truefill-api-version": "2027-01-01",
          },
        }),
      );

    vi.stubGlobal("fetch", mockFetch);
    await requestJson("/api/v1/screener/runs", { method: "POST" });
    const postHeaders = (mockFetch.mock.calls[0]?.[1]?.headers ?? {}) as Record<string, string>;
    expect(postHeaders["x-csrf-token"]).toBe("csrf-bound-token-abc");
    expect(postHeaders["x-idempotency-key"]).toMatch(
      /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i,
    );

    await requestJson("/api/v1/screener/universe");
    expect(mismatches).toEqual([["2026-12-01", "2027-01-01"]]);
    unsubscribe();
  });

  it("dispatches app:unauthorized event on 401 outside auth endpoints after single-flight refresh fails", async () => {
    const mockFetch = vi
      .fn()
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ message: "expired" }), {
          status: 401,
          headers: { "Content-Type": "application/json" },
        }),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ message: "refresh failed" }), {
          status: 401,
          headers: { "Content-Type": "application/json" },
        }),
      );
    const events: Event[] = [];
    const handler = (e: Event) => events.push(e);
    const prevWindow = (globalThis as { window?: unknown }).window;
    const target = new EventTarget();
    (globalThis as { window?: unknown }).window = target;
    target.addEventListener("app:unauthorized", handler);
    vi.stubGlobal("fetch", mockFetch);
    try {
      await expect(requestJson("/api/v1/items")).rejects.toThrow("expired");
      expect(events).toHaveLength(1);
    } finally {
      target.removeEventListener("app:unauthorized", handler);
      (globalThis as { window?: unknown }).window = prevWindow;
    }
  });

  it("performs single-flight silent refresh on 401 and retries original request transparently", async () => {
    const mockFetch = vi
      .fn()
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ message: "expired" }), { status: 401 }),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ refreshed: true }), {
          status: 200,
          headers: { "x-csrf-token": "fresh-csrf-123" },
        }),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ items: [1, 2] }), { status: 200 }),
      );
    vi.stubGlobal("fetch", mockFetch);
    const res = await requestJson<{ items: number[] }>("/api/v1/items");
    expect(res).toEqual({ items: [1, 2] });
    expect(mockFetch).toHaveBeenCalledTimes(3);
    expect(mockFetch.mock.calls[1]?.[0]).toBe("/api/v1/auth/refresh");
  });

  it("dispatches app:session-locked on 423 and parses Retry-After header on 429", async () => {
    const mockFetch = vi
      .fn()
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ detail: "locked" }), { status: 423 }),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ detail: "wait" }), {
          status: 429,
          headers: { "Retry-After": "900" },
        }),
      );
    const lockedEvents: Event[] = [];
    const prevWindow = (globalThis as { window?: unknown }).window;
    const target = new EventTarget();
    (globalThis as { window?: unknown }).window = target;
    target.addEventListener("app:session-locked", (e) => lockedEvents.push(e));
    vi.stubGlobal("fetch", mockFetch);
    try {
      await expect(requestJson("/api/v1/portfolio")).rejects.toMatchObject({ status: 423 });
      expect(lockedEvents).toHaveLength(1);
      await expect(requestJson("/api/v1/auth/login", { method: "POST" })).rejects.toMatchObject({
        status: 429,
        retryAfterSecs: 900,
      });
    } finally {
      (globalThis as { window?: unknown }).window = prevWindow;
    }
  });

  it("calls AI & Market Mood endpoints with expected paths and x-totp-code header", async () => {
    const { api } = await import("./api");
    const mockFetch = vi.fn().mockImplementation(() =>
      Promise.resolve(new Response(JSON.stringify({ ok: true }), { status: 200 })),
    );
    vi.stubGlobal("fetch", mockFetch);

    await api.listAllMlModels();
    await api.getRegimeCurrent();
    await api.getRegimeAffinityMatrix();
    await api.getRegimeAllocations();
    await api.getComputeStatus();
    await api.clearMlFallback("abcd", "123456", "retraining verified");
    await api.toggleAutoFactory(false, "weekend pause");
    await api.getRlOpeEvaluations({ algorithm: "CQL", passed_only: true });

    expect(mockFetch.mock.calls[0]?.[0]).toBe("/api/v1/ml/models");
    expect(mockFetch.mock.calls[1]?.[0]).toBe("/api/v1/regime/current");
    expect(mockFetch.mock.calls[2]?.[0]).toBe("/api/v1/regime/affinity-matrix");
    expect(mockFetch.mock.calls[3]?.[0]).toBe("/api/v1/regime/allocations");
    expect(mockFetch.mock.calls[4]?.[0]).toBe("/api/v1/system/compute/status");
    expect(mockFetch.mock.calls[5]?.[0]).toBe("/api/v1/ml/models/abcd/clear-fallback");
    const headers = mockFetch.mock.calls[5]?.[1]?.headers as Headers | Record<string, string>;
    const totpVal =
      headers instanceof Headers ? headers.get("x-totp-code") : headers?.["x-totp-code"];
    expect(totpVal).toBe("123456");
    expect(mockFetch.mock.calls[6]?.[0]).toBe("/api/v1/autofactory/toggle");
    expect(mockFetch.mock.calls[7]?.[0]).toBe(
      "/api/v1/rl/ope-evaluations?algorithm=CQL&passed_only=true",
    );
  });

  it("wires monitor REST endpoints, unwraps globalSearch hits, and reads X-Bundle-Blake3 on exportMonitorBundle", async () => {
    const mockFetch = vi.fn().mockImplementation((url: string) => {
      if (url === "/api/v1/monitor/export-bundle") {
        return Promise.resolve(
          new Response(JSON.stringify({ ok: true }), {
            status: 200,
            headers: {
              "content-type": "application/json",
              "x-bundle-blake3": "deadbeef1234",
              "content-disposition": 'attachment; filename="truefill-support-bundle.json"',
            },
          }),
        );
      }
      if (url.startsWith("/api/v1/search")) {
        return Promise.resolve(
          new Response(
            JSON.stringify({
              hits: [{ kind: "bookmark", id: "bm-1", title: "Spike", route: "/monitor" }],
            }),
            { status: 200, headers: { "content-type": "application/json" } },
          ),
        );
      }
      return Promise.resolve(
        new Response(JSON.stringify({ entries: [], dropped_total: 0, limit: 50 }), {
          status: 200,
          headers: { "content-type": "application/json" },
        }),
      );
    });
    vi.stubGlobal("fetch", mockFetch);

    await api.monitorHealth();
    await api.monitorLogs({ service: "api-gateway", level: "WARN", limit: 50 });
    const hits = await api.globalSearch("Spike", 10);
    const bundle = await api.exportMonitorBundle({ window_mins: 30, services: ["api-gateway"] });

    expect(mockFetch.mock.calls[0]?.[0]).toBe("/api/v1/monitor/health");
    expect(mockFetch.mock.calls[1]?.[0]).toBe(
      "/api/v1/monitor/logs?service=api-gateway&level=WARN&limit=50",
    );
    expect(hits).toHaveLength(1);
    expect(bundle.blake3).toBe("deadbeef1234");
    expect(bundle.filename).toBe("truefill-support-bundle.json");
    expect(bundle.sizeBytes).toBeGreaterThan(0);
  });
});
