import { afterEach, describe, expect, it, vi } from "vitest";
import { base64ToBytes, bytesToBase64, encodeBlobKeyPath, formatBytes } from "./encoding";
import {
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

  it("dispatches app:unauthorized event on 401 outside auth endpoints", async () => {
    const mockFetch = vi.fn().mockResolvedValueOnce(
      new Response(JSON.stringify({ message: "expired" }), {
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
});
