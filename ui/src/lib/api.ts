import type { components as ApiComponents, paths as ApiPaths } from "@/api/schema";
import type { components as MlComponents } from "@/generated/ml-service";
import type { components as StudioComponents } from "@/generated/factory-control";
import { encodeBlobKeyPath } from "@/lib/encoding";

export type { ApiPaths };

export type ErrorBody = ApiComponents["schemas"]["ErrorBody"];
export type DependencyStatus = ApiComponents["schemas"]["DependencyStatus"];
export type HealthStatus = ApiComponents["schemas"]["HealthStatus"];
export type ServiceNames = ApiComponents["schemas"]["ServiceNamesDto"];
export type PlatformMeta = ApiComponents["schemas"]["PlatformMetaDto"];
export type ItemDto = ApiComponents["schemas"]["ItemDto"];
export type ItemPageDto = ApiComponents["schemas"]["ItemPageDto"];
export type CreateItemRequest = ApiComponents["schemas"]["CreateItemRequest"];
export type AuthStatus = ApiComponents["schemas"]["AuthStatusDto"];
export type AuditEntryDto = ApiComponents["schemas"]["AuditEntryDto"];
export type TrashRecordDto = ApiComponents["schemas"]["TrashRecordDto"];
export type RestoreTrashResponse = ApiComponents["schemas"]["RestoreTrashResponse"];
export type JobDto = ApiComponents["schemas"]["JobDto"];
export type JobRunDto = ApiComponents["schemas"]["JobRunDto"];
export type CreateJobRequest = ApiComponents["schemas"]["CreateJobRequest"];
export type JobCancelResponse = ApiComponents["schemas"]["JobCancelResponse"];
export type BlobListDto = ApiComponents["schemas"]["BlobListDto"];
export type BlobObjectDto = ApiComponents["schemas"]["BlobObjectDto"];
export type PutBlobRequest = ApiComponents["schemas"]["PutBlobRequest"];

// Phase 1 TrueFill domain schemas
export type CircularImpactReportDto = ApiComponents["schemas"]["CircularImpactReportDto"];
export type ScreenerFactorsDto = ApiComponents["schemas"]["ScreenerFactorsDto"];
export type ScreenerMemberDto = ApiComponents["schemas"]["ScreenerMemberDto"];
export type ScreenerUniverseDto = ApiComponents["schemas"]["ScreenerUniverseDto"];
export type ScreenerScoreRowDto = ApiComponents["schemas"]["ScreenerScoreRowDto"];
export type ScreenerScoresDto = ApiComponents["schemas"]["ScreenerScoresDto"];
export type ScreenerRunAckDto = ApiComponents["schemas"]["ScreenerRunAckDto"];
export type ScreenerPinAckDto = ApiComponents["schemas"]["ScreenerPinAckDto"];
export type CoverageDayCellDto = ApiComponents["schemas"]["CoverageDayCellDto"];
export type CoverageSummaryDto = ApiComponents["schemas"]["CoverageSummaryDto"];
export type SymbolCoverageDto = ApiComponents["schemas"]["SymbolCoverageDto"];
export type AnalyticsGapDto = ApiComponents["schemas"]["AnalyticsGapDto"];
export type GapBackfillAckDto = ApiComponents["schemas"]["GapBackfillAckDto"];
export type OptionChainHealthDto = ApiComponents["schemas"]["OptionChainHealthDto"];
export type ReadinessStageDto = ApiComponents["schemas"]["ReadinessStageDto"];
export type ReadinessGatesResponseDto = ApiComponents["schemas"]["ReadinessGatesResponseDto"];
export type FeedQualityDto = ApiComponents["schemas"]["FeedQualityDto"];
export type StorageHealthDto = ApiComponents["schemas"]["StorageHealthDto"];
export type AnalyticsExportReportDto = ApiComponents["schemas"]["AnalyticsExportReportDto"];
export type WsLaneHealthRowDto = ApiComponents["schemas"]["WsLaneHealthRowDto"];
export type WsLaneShardSummaryDto = ApiComponents["schemas"]["WsLaneShardSummaryDto"];
export type WsLanesStatusDto = ApiComponents["schemas"]["WsLanesStatusDto"];
export type RebalanceWsLanesAckDto = ApiComponents["schemas"]["RebalanceWsLanesAckDto"];
export type StorageTierBucketDto = ApiComponents["schemas"]["StorageTierBucketDto"];
export type StorageTieringBreakdownDto = ApiComponents["schemas"]["StorageTieringBreakdownDto"];
export type BrokerHealthDto = ApiComponents["schemas"]["BrokerHealthDto"];
export type ReconciliationDiffDto = ApiComponents["schemas"]["ReconciliationDiffDto"];
export type ManualAuthAckDto = ApiComponents["schemas"]["ManualAuthAckDto"];
export type ChainDepthLevelDto = ApiComponents["schemas"]["ChainDepthLevelDto"];
export type OptionLegDto = ApiComponents["schemas"]["OptionLegDto"];
export type OptionChainRowDto = ApiComponents["schemas"]["OptionChainRowDto"];
export type OptionChainResponseDto = ApiComponents["schemas"]["OptionChainResponseDto"];
export type JobDlqItemDto = ApiComponents["schemas"]["JobDlqItemDto"];
export type JobDlqReplayAckDto = ApiComponents["schemas"]["JobDlqReplayAckDto"];
export type HostStorageStatusDto = ApiComponents["schemas"]["HostStorageStatusDto"];

export type EmbedResponse = MlComponents["schemas"]["EmbedResponse"];
export type SimilarityResponse = MlComponents["schemas"]["SimilarityResponse"];
export type ModelsResponse = MlComponents["schemas"]["ModelsResponse"];

export type StudioStatus = StudioComponents["schemas"]["StudioStatusDto"];
export type DoctorCheckDto = StudioComponents["schemas"]["DoctorCheckDto"];
export type StudioDoctorDto = StudioComponents["schemas"]["StudioDoctorDto"];
export type BlueprintDto = StudioComponents["schemas"]["BlueprintDto"];
export type SpecDraftResponse = StudioComponents["schemas"]["SpecDraftResponse"];
export type SpecFilePreviewDto = StudioComponents["schemas"]["SpecFilePreviewDto"];
export type SpecPreviewResponse = StudioComponents["schemas"]["SpecPreviewResponse"];
export type SpecApplyResponse = StudioComponents["schemas"]["SpecApplyResponse"];
export type TimeMachineDto = StudioComponents["schemas"]["TimeMachineDto"];
export type IncidentsResponse = StudioComponents["schemas"]["IncidentsResponse"];
export type SelfHealResponse = StudioComponents["schemas"]["SelfHealResponse"];
export type IntegrationsDto = StudioComponents["schemas"]["IntegrationsDto"];

// Phase 5 Control Plane (C24 Broker Hub, C26 Logs & Monitor, Search & Webhooks)
export type GlobalSearchHitDto = ApiComponents["schemas"]["GlobalSearchHitDto"];
export type InboundWebhookReceiptDto = ApiComponents["schemas"]["InboundWebhookReceiptDto"];
export type SavedMonitorViewDto = ApiComponents["schemas"]["SavedMonitorViewDto"];
export type IncidentBookmarkDto = ApiComponents["schemas"]["IncidentBookmarkDto"];

export interface BrokerHubCardDto {
  broker_account_id: string;
  provider_slug: "dhan" | "zerodha" | "fyers" | string;
  display_name: string;
  role_badge: string;
  execution_mode: "PAPER" | "LIVE_DISABLED" | "LIVE_ARMED" | string;
  vault_kv_version: number;
  credentials_masked: Record<string, string>;
  client_id_masked: string;
  auth_state: string;
  token_issued_at?: string | null;
  token_expires_at?: string | null;
  last_probe_status: string;
  last_probe_at?: string | null;
  static_ip_verified: boolean;
  available_cash_paise: number;
  collateral_margin_paise: number;
}

export interface BrokerFieldSpecDto {
  key: string;
  label: string;
  is_secret: boolean;
  regex_hint: string;
  optional_on_rotate: boolean;
}

export interface BrokerDescriptorDto {
  slug: string;
  display_name: string;
  role_badge: string;
  segments: string[];
  portal_setup_url: string;
  redirect_uri_template: string;
  required_fields: BrokerFieldSpecDto[];
  oauth_flow_kind: string;
  token_ttl_hours: number;
  daily_cutoff_ist: string;
  sebi_static_ip_required: boolean;
}

export interface BrokerCatalogResponseDto {
  providers: BrokerDescriptorDto[];
}

export interface EgressIpCheckResponseDto {
  check_id: string;
  observed_ipv4: string;
  expected_sebi_ipv4: string;
  source_a_ip: string;
  source_b_ip: string;
  is_match: boolean;
  checked_at: string;
}

export interface BrokerProbeCheckItemDto {
  name: string;
  passed: boolean;
  detail: string;
  latency_ms?: number;
}

export interface BrokerProbeReportResponseDto {
  probe_id: string;
  broker_account_id: string;
  overall_status: string;
  checks: BrokerProbeCheckItemDto[];
  latency_ms: number;
  available_cash_paise: number;
  collateral_margin_paise: number;
  created_at: string;
}

export interface BrokerAuditEventItemDto {
  event_id: number;
  broker_account_id: string;
  action: string;
  result_code: string;
  detail_redacted: string;
  created_at: string;
}

export interface TotpPreviewResponseDto {
  code: string;
  remaining_secs: number;
}

export interface MonitorServiceHealthDto {
  service: string;
  status: string;
  latency_ms: number;
  detail: string;
}

export interface MonitorLogEntryDto {
  ts: string;
  service: string;
  level: string;
  message: string;
  trace_id?: string | null;
  fields?: Record<string, unknown>;
}

export interface MonitorMetricPointDto {
  ts: number;
  value: number;
}

export interface MonitorMetricRangeResponseDto {
  query_id: string;
  window: string;
  degraded: boolean;
  source: string;
  points: MonitorMetricPointDto[];
}

export interface MonitorTraceSpanRowDto {
  span_id: string;
  parent_span_id?: string | null;
  service: string;
  operation: string;
  offset_pct: number;
  width_pct: number;
  duration_us: number;
  status: string;
  attributes: Record<string, string>;
}

export interface MonitorTraceSummaryDto {
  trace_id: string;
  root_service: string;
  root_operation: string;
  duration_ms: number;
  status: string;
  started_at: string;
}

export interface MonitorAlertItemDto {
  alert_id: string;
  severity: "P0" | "P1" | "P2" | string;
  title: string;
  service: string;
  state: string;
  summary: string;
  started_at: string;
  silenced_until?: string | null;
}

export interface MonitorStorageBudgetDto {
  prometheus_bytes: number;
  nats_tf_logs_bytes: number;
  zstd_archive_bytes: number;
  tempo_bytes: number;
  total_bytes: number;
  cap_bytes: number;
  utilization_pct: number;
  within_cap: boolean;
  auto_trim_recommended: boolean;
  audited_at: string;
}

export interface MonitorGrafanaStatusDto {
  enabled: boolean;
  sso_ready: boolean;
  deep_link_path: string;
  note: string;
}

// FACTORY_ANCHOR:api_types

const API_VERSION_HEADER = "x-truefill-api-version";
const CSRF_HEADER = "x-csrf-token";
const CSRF_COOKIE_NAME = "tf_csrf";
const IDEMPOTENCY_KEY_HEADER = "x-idempotency-key";

export type ApiVersionMismatchListener = (previousVersion: string, currentVersion: string) => void;

let cachedCsrfToken: string | null = null;
let observedApiVersion: string | null = null;
const versionMismatchListeners = new Set<ApiVersionMismatchListener>();

/** Subscribe to mid-session `X-TrueFill-Api-Version` drift alerts (`EC-UI-15`). */
export function onApiVersionMismatch(listener: ApiVersionMismatchListener): () => void {
  versionMismatchListeners.add(listener);
  return () => {
    versionMismatchListeners.delete(listener);
  };
}

/** Explicitly update the in-memory CSRF token (never stored in localStorage/sessionStorage). */
export function setCsrfToken(token: string | null): void {
  cachedCsrfToken = token;
}

/** Reset module-level client state between unit tests. */
export function resetApiClientStateForTests(): void {
  cachedCsrfToken = null;
  observedApiVersion = null;
  versionMismatchListeners.clear();
}

function readCsrfFromCookie(): string | null {
  if (typeof document === "undefined" || !document.cookie) return null;
  for (const part of document.cookie.split(";")) {
    const trimmed = part.trim();
    if (trimmed.startsWith(`${CSRF_COOKIE_NAME}=`)) {
      return decodeURIComponent(trimmed.slice(CSRF_COOKIE_NAME.length + 1));
    }
  }
  return null;
}

function resolveCsrfToken(): string | null {
  return cachedCsrfToken ?? readCsrfFromCookie();
}

function generateIdempotencyKey(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  const nowHex = BigInt(Date.now()).toString(16).padStart(12, "0");
  return `00000000-0000-4000-8000-${nowHex}`;
}

function isMutatingMethod(method: string | undefined): boolean {
  const m = (method ?? "GET").toUpperCase();
  return m === "POST" || m === "PUT" || m === "PATCH" || m === "DELETE";
}

function isIdempotentEligible(method: string | undefined): boolean {
  const m = (method ?? "GET").toUpperCase();
  return m === "POST" || m === "PUT" || m === "PATCH";
}

/** Typed RFC 7807 `application/problem+json` error surfaced by `api.ts`. */
export class ApiProblemError extends Error {
  readonly status: number;
  readonly code: string;
  readonly title: string;
  readonly detail: string;
  readonly type: string;
  readonly instance?: string | null;
  readonly requestId?: string | null;
  readonly retryable: boolean;
  readonly fields: Record<string, string>;

  constructor(problem: Partial<ErrorBody>, fallbackStatus: number) {
    const detail = problem.detail ?? problem.message ?? `Request failed (${fallbackStatus})`;
    super(detail);
    this.name = "ApiProblemError";
    this.status = problem.status ?? fallbackStatus;
    this.code = problem.code ?? "ERR_UNKNOWN";
    this.title = problem.title ?? "Request Error";
    this.detail = detail;
    this.type = problem.type ?? "about:blank";
    this.instance = problem.instance;
    this.requestId = problem.request_id ?? problem.correlation_id;
    this.retryable = Boolean(problem.retryable);
    this.fields = problem.fields ?? {};
  }
}

/** Group non-negative integer digits using the Indian numbering system (`12,34,567`). */
function groupIndianDigits(rawDigits: string): string {
  if (rawDigits.length <= 3) return rawDigits;
  const lastThree = rawDigits.slice(-3);
  let rest = rawDigits.slice(0, -3);
  const parts: string[] = [];
  while (rest.length > 2) {
    parts.unshift(rest.slice(-2));
    rest = rest.slice(0, -2);
  }
  if (rest.length > 0) parts.unshift(rest);
  parts.push(lastThree);
  return parts.join(",");
}

/**
 * Pure integer fixed-point formatter for exact paise (`i64`) -> INR (`₹1,23,456.78`).
 * Uses `BigInt` strictly — zero floating-point division or rounding.
 */
export function formatPaiseInr(paise: number | bigint | string): string {
  const val = typeof paise === "bigint" ? paise : BigInt(Math.trunc(Number(paise)));
  const neg = val < 0n;
  const abs = neg ? -val : val;
  const rupees = abs / 100n;
  const rem = (abs % 100n).toString().padStart(2, "0");
  const grouped = groupIndianDigits(rupees.toString());
  return `${neg ? "−" : ""}₹${grouped}.${rem}`;
}

/**
 * Pure integer fixed-point formatter for `Price(i64)` (`1e-4` INR) -> display string.
 * Uses `BigInt` strictly — zero floating-point math.
 */
export function formatPrice1e4(price1e4: number | bigint | string): string {
  const val = typeof price1e4 === "bigint" ? price1e4 : BigInt(Math.trunc(Number(price1e4)));
  const neg = val < 0n;
  const abs = neg ? -val : val;
  const whole = abs / 10_000n;
  const frac4 = (abs % 10_000n).toString().padStart(4, "0");
  const frac = frac4.endsWith("00") ? frac4.slice(0, 2) : frac4;
  return `${neg ? "−" : ""}${groupIndianDigits(whole.toString())}.${frac}`;
}

/** Pure integer basis-point formatter (`9960` -> `"99.60%"`, zero float math). */
export function formatBpsPct(bps: number | bigint): string {
  const val = typeof bps === "bigint" ? bps : BigInt(Math.trunc(bps));
  const neg = val < 0n;
  const abs = neg ? -val : val;
  const whole = abs / 100n;
  const frac = (abs % 100n).toString().padStart(2, "0");
  return `${neg ? "−" : ""}${whole.toString()}.${frac}%`;
}

/** Pure integer byte-size formatter (`BigInt` scaled to GB/MB/KB with zero float math). */
export function formatStorageBytes(bytes: number | bigint): string {
  const val = typeof bytes === "bigint" ? bytes : BigInt(Math.max(0, Math.trunc(bytes)));
  const gbScaled = (val * 100n) / 1_000_000_000n;
  if (gbScaled >= 100n) {
    const whole = gbScaled / 100n;
    const frac = (gbScaled % 100n).toString().padStart(2, "0");
    return `${whole.toString()}.${frac} GB`;
  }
  const mbScaled = (val * 10n) / 1_000_000n;
  if (mbScaled >= 10n) {
    const whole = mbScaled / 10n;
    const frac = (mbScaled % 10n).toString();
    return `${whole.toString()}.${frac} MB`;
  }
  const kbScaled = val / 1_000n;
  if (kbScaled >= 1n) return `${kbScaled.toString()} KB`;
  return `${val.toString()} B`;
}

function trackResponseHeaders(res: Response): void {
  const nextCsrf = res.headers.get(CSRF_HEADER);
  if (nextCsrf) {
    cachedCsrfToken = nextCsrf;
  }
  const apiVer = res.headers.get(API_VERSION_HEADER);
  if (apiVer) {
    if (observedApiVersion !== null && observedApiVersion !== apiVer) {
      const prev = observedApiVersion;
      observedApiVersion = apiVer;
      versionMismatchListeners.forEach((cb) => cb(prev, apiVer));
      if (typeof window !== "undefined") {
        window.dispatchEvent(
          new CustomEvent("app:version-mismatch", {
            detail: { previous: prev, current: apiVer },
          }),
        );
      }
    } else if (observedApiVersion === null) {
      observedApiVersion = apiVer;
    }
  }
}

export async function requestJson<T>(
  url: string,
  init?: RequestInit & { timeoutMs?: number },
): Promise<T> {
  const { timeoutMs = 30_000, headers: customHeaders, body, signal, method, ...rest } = init ?? {};
  const headers: Record<string, string> = {};
  if (body !== undefined && body !== null) {
    headers["Content-Type"] = "application/json";
  }
  if (isMutatingMethod(method)) {
    const csrf = resolveCsrfToken();
    if (csrf) {
      headers[CSRF_HEADER] = csrf;
    }
  }
  if (isIdempotentEligible(method)) {
    headers[IDEMPOTENCY_KEY_HEADER] = generateIdempotencyKey();
  }
  if (customHeaders) {
    new Headers(customHeaders).forEach((value, key) => {
      headers[key] = value;
    });
  }
  const effectiveSignal =
    signal ??
    (typeof AbortSignal !== "undefined" && "timeout" in AbortSignal
      ? AbortSignal.timeout(timeoutMs)
      : undefined);

  const res = await fetch(url, {
    credentials: "include",
    method,
    headers,
    body,
    signal: effectiveSignal,
    ...rest,
  });
  trackResponseHeaders(res);

  if (!res.ok) {
    if (
      res.status === 401 &&
      typeof window !== "undefined" &&
      !url.startsWith("/api/v1/auth/me") &&
      !url.startsWith("/api/v1/auth/login")
    ) {
      window.dispatchEvent(new CustomEvent("app:unauthorized"));
    }
    try {
      const errBody = (await res.json()) as Partial<ErrorBody>;
      throw new ApiProblemError(errBody, res.status);
    } catch (parseErr) {
      if (parseErr instanceof ApiProblemError) throw parseErr;
      throw new ApiProblemError({ message: `Request failed (${res.status})` }, res.status);
    }
  }
  if (res.status === 204) return undefined as T;
  return (await res.json()) as T;
}

/** OpenAPI-typed client helper over `ApiPaths` generated from `services/api-gateway`. */
export function createApiClient(baseUrl = "") {
  return {
    get: <P extends keyof ApiPaths & string, T = unknown>(path: P, query?: string): Promise<T> =>
      requestJson<T>(`${baseUrl}${path}${query ? `?${query}` : ""}`),
    post: <P extends keyof ApiPaths & string, T = unknown>(
      path: P,
      body?: unknown,
      extraHeaders?: Record<string, string>,
    ): Promise<T> =>
      requestJson<T>(`${baseUrl}${path}`, {
        method: "POST",
        body: body !== undefined ? JSON.stringify(body) : undefined,
        headers: extraHeaders,
      }),
    del: <P extends keyof ApiPaths & string, T = unknown>(
      path: P,
      extraHeaders?: Record<string, string>,
    ): Promise<T> =>
      requestJson<T>(`${baseUrl}${path}`, {
        method: "DELETE",
        headers: extraHeaders,
      }),
  };
}

export const apiClient = createApiClient();

export const api = {
  login: (username: string, password: string) =>
    requestJson<AuthStatus>("/api/v1/auth/login", {
      method: "POST",
      body: JSON.stringify({ username, password }),
    }),
  logout: () => requestJson<void>("/api/v1/auth/logout", { method: "POST" }),
  me: () => requestJson<AuthStatus>("/api/v1/auth/me"),
  meta: () => requestJson<PlatformMeta>("/api/v1/meta"),
  readyz: async (): Promise<HealthStatus> => {
    const res = await fetch("/readyz", { credentials: "include" });
    trackResponseHeaders(res);
    try {
      const body = (await res.json()) as HealthStatus;
      if (body && typeof body.status === "string" && Array.isArray(body.checks)) {
        return body;
      }
    } catch {
      // fall through to status error
    }
    if (!res.ok) {
      throw new Error(`Readiness check failed (${res.status})`);
    }
    throw new Error("Invalid readiness response payload");
  },

  // Phase 1 Broker Feed Health, Option Chain, Circular Radar, Jobs DLQ & Host Storage
  brokersHealth: () => requestJson<BrokerHealthDto[]>("/api/v1/brokers/health"),
  brokerReconciliationDiffs: () =>
    requestJson<ReconciliationDiffDto[]>("/api/v1/brokers/reconciliation/diffs"),
  completeBrokerManualAuth: (brokerId: number, requestToken: string, phoneCode: string) =>
    requestJson<ManualAuthAckDto>(`/api/v1/brokers/${brokerId}/manual-auth`, {
      method: "POST",
      headers: { "x-totp-code": phoneCode },
      body: JSON.stringify({ request_token: requestToken }),
    }),
  optionChain: (params: {
    exchange?: string;
    underlying?: string;
    expiry?: string;
    strikesAroundAtm?: number;
  }) => {
    const q = new URLSearchParams();
    if (params.exchange) q.set("exchange", params.exchange);
    if (params.underlying) q.set("underlying", params.underlying);
    if (params.expiry) q.set("expiry", params.expiry);
    if (params.strikesAroundAtm !== undefined) {
      q.set("strikes_around_atm", String(params.strikesAroundAtm));
    }
    return requestJson<OptionChainResponseDto>(`/api/v1/instruments/chain?${q.toString()}`);
  },
  rulesUpcoming: (horizonDays = 30) =>
    requestJson<CircularImpactReportDto[]>(
      `/api/v1/rules/upcoming?horizon_days=${encodeURIComponent(String(horizonDays))}`,
    ),
  listJobsDlq: () => requestJson<JobDlqItemDto[]>("/api/v1/jobs/dlq"),
  replayJobDlq: (dlqId: string) =>
    requestJson<JobDlqReplayAckDto>(`/api/v1/jobs/dlq/${encodeURIComponent(dlqId)}/replay`, {
      method: "POST",
    }),
  hostStorage: () => requestJson<HostStorageStatusDto>("/api/v1/system/host-storage"),

  // Phase 1 Symbol Picker (Screener)
  screenerUniverse: () => requestJson<ScreenerUniverseDto>("/api/v1/screener/universe"),
  screenerScores: (runId?: string) =>
    requestJson<ScreenerScoresDto>(
      runId ? `/api/v1/screener/scores?run_id=${encodeURIComponent(runId)}` : "/api/v1/screener/scores",
    ),
  triggerScreenerRun: () =>
    requestJson<ScreenerRunAckDto>("/api/v1/screener/runs", { method: "POST" }),
  pinScreenerSymbol: (canonicalId: string, note = "") =>
    requestJson<ScreenerPinAckDto>("/api/v1/screener/pins", {
      method: "POST",
      body: JSON.stringify({ canonical_id: canonicalId, note }),
    }),
  unpinScreenerSymbol: (instrumentKey: number | string) =>
    requestJson<ScreenerPinAckDto>(
      `/api/v1/screener/pins/${encodeURIComponent(String(instrumentKey))}`,
      { method: "DELETE" },
    ),

  // Phase 1 Data Analytics (View 13), WS Lanes & Storage Tiering
  analyticsCoverageSummary: () =>
    requestJson<CoverageSummaryDto>("/api/v1/analytics/coverage/summary"),
  analyticsCoverageSymbol: (instrumentKey: string | number) =>
    requestJson<SymbolCoverageDto>(
      `/api/v1/analytics/coverage/symbol/${encodeURIComponent(String(instrumentKey))}`,
    ),
  analyticsGaps: (status?: string) =>
    requestJson<AnalyticsGapDto[]>(
      status ? `/api/v1/analytics/gaps?status=${encodeURIComponent(status)}` : "/api/v1/analytics/gaps",
    ),
  triggerGapBackfill: (gapId: string) =>
    requestJson<GapBackfillAckDto>(
      `/api/v1/analytics/gaps/${encodeURIComponent(gapId)}/backfill`,
      { method: "POST" },
    ),
  analyticsOptionChainHealth: () =>
    requestJson<OptionChainHealthDto[]>("/api/v1/analytics/option-chain-health"),
  analyticsReadiness: () => requestJson<ReadinessGatesResponseDto>("/api/v1/analytics/readiness"),
  recomputeAnalyticsReadiness: () =>
    requestJson<ReadinessGatesResponseDto>("/api/v1/analytics/readiness/recompute", {
      method: "POST",
    }),
  analyticsFeedQuality: () => requestJson<FeedQualityDto[]>("/api/v1/analytics/feed-quality"),
  analyticsStorageHealth: () => requestJson<StorageHealthDto>("/api/v1/analytics/storage-health"),
  exportAnalyticsReport: (format: "json" | "csv") =>
    requestJson<AnalyticsExportReportDto>("/api/v1/analytics/export-report", {
      method: "POST",
      body: JSON.stringify({ format }),
    }),
  analyticsWsLaneHealth: () =>
    requestJson<WsLaneHealthRowDto[]>("/api/v1/analytics/ws-lane-health"),
  brokerWsLanes: () => requestJson<WsLanesStatusDto>("/api/v1/brokers/ws-lanes"),
  rebalanceBrokerWsLanes: (fyersPlanTier: "STANDARD" | "PRIME") =>
    requestJson<RebalanceWsLanesAckDto>("/api/v1/brokers/ws-lanes/rebalance", {
      method: "POST",
      body: JSON.stringify({ fyers_plan_tier: fyersPlanTier }),
    }),
  storageTieringBreakdown: () =>
    requestJson<StorageTieringBreakdownDto>("/api/v1/storage/tiering-breakdown"),

  // Core platform endpoints
  listItems: (page = 1, perPage = 20) =>
    requestJson<ItemPageDto>(`/api/v1/items?page=${page}&per_page=${perPage}`),
  createItem: (payload: CreateItemRequest) =>
    requestJson<ItemDto>("/api/v1/items", { method: "POST", body: JSON.stringify(payload) }),
  updateItem: (id: string, payload: CreateItemRequest) =>
    requestJson<ItemDto>(`/api/v1/items/${encodeURIComponent(id)}`, {
      method: "PUT",
      body: JSON.stringify(payload),
    }),
  deleteItem: (id: string) =>
    requestJson<void>(`/api/v1/items/${encodeURIComponent(id)}`, { method: "DELETE" }),
  exportItems: async (format: "csv" | "json" | "ndjson") => {
    const res = await fetch(`/api/v1/items/export?format=${format}`, { credentials: "include" });
    trackResponseHeaders(res);
    if (!res.ok) {
      throw new Error(`Export failed (${res.status})`);
    }
    const blob = await res.blob();
    const disp = res.headers.get("content-disposition") ?? "";
    const match = disp.match(/filename="?([^";]+)"?/i);
    const filename = match?.[1] ?? `items.${format}`;
    const exportedRows = Number(res.headers.get("x-exported-rows") ?? "0");
    return { blob, filename, exportedRows };
  },
  listAudit: (limit = 25) => requestJson<AuditEntryDto[]>(`/api/v1/audit?limit=${limit}`),
  listTrash: (limit = 25) => requestJson<TrashRecordDto[]>(`/api/v1/trash?limit=${limit}`),
  restoreTrash: (id: string) =>
    requestJson<RestoreTrashResponse>(`/api/v1/trash/${encodeURIComponent(id)}/restore`, {
      method: "POST",
    }),
  listJobs: () => requestJson<JobDto[]>("/api/v1/jobs"),
  createJob: (payload: CreateJobRequest) =>
    requestJson<JobDto>("/api/v1/jobs", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  cancelJob: (id: string) =>
    requestJson<JobCancelResponse>(`/api/v1/jobs/${encodeURIComponent(id)}/cancel`, {
      method: "POST",
    }),
  listJobRuns: (id: string) =>
    requestJson<JobRunDto[]>(`/api/v1/jobs/${encodeURIComponent(id)}/runs`),
  listBlobs: () => requestJson<BlobListDto>("/api/v1/blobs"),
  uploadBlob: (key: string, contentBase64: string) =>
    requestJson<BlobObjectDto>("/api/v1/blobs", {
      method: "POST",
      body: JSON.stringify({ key, content_base64: contentBase64 } satisfies PutBlobRequest),
    }),
  getBlob: (key: string) =>
    requestJson<BlobObjectDto>(`/api/v1/blobs/${encodeBlobKeyPath(key)}`),
  deleteBlob: (key: string) =>
    requestJson<void>(`/api/v1/blobs/${encodeBlobKeyPath(key)}`, { method: "DELETE" }),
  listModels: () => requestJson<ModelsResponse>("/ml/api/v1/models"),
  embed: (text: string, model?: string) =>
    requestJson<EmbedResponse>("/ml/api/v1/embed", {
      method: "POST",
      body: JSON.stringify({ text, model }),
    }),
  similarity: (a: number[], b: number[]) =>
    requestJson<SimilarityResponse>("/ml/api/v1/similarity", {
      method: "POST",
      body: JSON.stringify({ a, b }),
    }),
  openApi: (path: "/openapi.json" | "/openapi/ml.json") =>
    requestJson<Record<string, unknown>>(path),
  metricsText: async (): Promise<string> => {
    const res = await fetch("/metrics", { credentials: "include" });
    if (!res.ok) {
      throw new Error(`Failed to fetch metrics (${res.status})`);
    }
    return res.text();
  },
  studioStatus: () => requestJson<StudioStatus>("/studio-api/api/v1/studio/status"),
  studioDoctor: () => requestJson<StudioDoctorDto>("/studio-api/api/v1/studio/doctor"),
  studioBlueprints: () => requestJson<BlueprintDto[]>("/studio-api/api/v1/studio/blueprints"),
  studioDraftSpec: (prompt: string) =>
    requestJson<SpecDraftResponse>("/studio-api/api/v1/studio/specs/draft", {
      method: "POST",
      timeoutMs: 130_000,
      body: JSON.stringify({ prompt }),
    }),
  studioPreviewSpec: (yaml: string, layers: string[] = []) =>
    requestJson<SpecPreviewResponse>("/studio-api/api/v1/studio/specs/preview", {
      method: "POST",
      body: JSON.stringify({ yaml, layers }),
    }),
  studioApplySpec: (yaml: string, saveSpecFile = true, layers: string[] = []) =>
    requestJson<SpecApplyResponse>("/studio-api/api/v1/studio/specs/apply", {
      method: "POST",
      body: JSON.stringify({ yaml, save_spec_file: saveSpecFile, layers }),
    }),
  studioUncompileSpec: (yaml: string) =>
    requestJson<SpecApplyResponse>("/studio-api/api/v1/studio/specs/uncompile", {
      method: "POST",
      body: JSON.stringify({ yaml, save_spec_file: false, layers: [] }),
    }),
  studioTimeMachine: () => requestJson<TimeMachineDto>("/studio-api/api/v1/studio/timemachine"),
  studioIncidents: () =>
    requestJson<IncidentsResponse>("/studio-api/api/v1/studio/health/incidents"),
  studioSelfHeal: (action: string, targetId?: string) =>
    requestJson<SelfHealResponse>("/studio-api/api/v1/studio/self-heal", {
      method: "POST",
      body: JSON.stringify({ action, target_id: targetId }),
    }),
  studioIntegrations: () =>
    requestJson<IntegrationsDto>("/studio-api/api/v1/studio/integrations"),

  // Phase 5 Control Plane: Broker Hub
  listBrokerCards: () => requestJson<BrokerHubCardDto[]>("/api/v1/brokers"),
  brokerCatalog: () => requestJson<BrokerCatalogResponseDto>("/api/v1/brokers/catalog"),
  verifyEgressIp: () => requestJson<EgressIpCheckResponseDto>("/api/v1/brokers/egress-ip/verify"),
  brokerAuditEvents: (limit = 25) =>
    requestJson<BrokerAuditEventItemDto[]>(`/api/v1/brokers/audit-events?limit=${limit}`),
  brokerProbeHistory: (brokerId: string, limit = 10) =>
    requestJson<BrokerProbeReportResponseDto[]>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/probe-history?limit=${limit}`,
    ),
  previewBrokerTotp: (totpSeed: string) =>
    requestJson<TotpPreviewResponseDto>("/api/v1/brokers/totp-preview", {
      method: "POST",
      body: JSON.stringify({ totp_seed: totpSeed }),
    }),
  putBrokerCredentials: (
    brokerId: string,
    fields: Record<string, string>,
    isRotation: boolean,
    phoneCode: string,
  ) =>
    requestJson<BrokerHubCardDto>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/credentials`,
      {
        method: "PUT",
        headers: { "x-totp-code": phoneCode },
        body: JSON.stringify({ fields, is_rotation: isRotation }),
      },
    ),
  deleteBrokerCredentials: (brokerId: string, phoneCode: string) =>
    requestJson<void>(`/api/v1/brokers/${encodeURIComponent(brokerId)}/credentials`, {
      method: "DELETE",
      headers: { "x-totp-code": phoneCode },
    }),
  initiateBrokerSession: (brokerId: string) =>
    requestJson<{ authorize_url: string; state_nonce: string }>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/oauth/initiate`,
      { method: "POST" },
    ),
  completeManualBrokerSession: (brokerId: string, pastedRedirectOrCode: string) =>
    requestJson<BrokerHubCardDto>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/oauth/complete-manual`,
      {
        method: "POST",
        body: JSON.stringify({ pasted_redirect_or_code: pastedRedirectOrCode }),
      },
    ),
  probeBroker: (brokerId: string) =>
    requestJson<BrokerProbeReportResponseDto>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/probe`,
      { method: "POST" },
    ),
  setBrokerExecutionMode: (brokerId: string, executionMode: string, phoneCode: string) =>
    requestJson<BrokerHubCardDto>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/execution-mode`,
      {
        method: "POST",
        headers: { "x-totp-code": phoneCode },
        body: JSON.stringify({ execution_mode: executionMode }),
      },
    ),

  // Phase 5 Control Plane: Logs & Monitor
  monitorHealth: () => requestJson<MonitorServiceHealthDto[]>("/api/v1/monitor/health"),
  monitorLogs: (params: { service?: string; level?: string; q?: string; limit?: number } = {}) => {
    const q = new URLSearchParams();
    if (params.service) q.set("service", params.service);
    if (params.level) q.set("level", params.level);
    if (params.q) q.set("q", params.q);
    if (params.limit !== undefined) q.set("limit", String(params.limit));
    const qs = q.toString();
    return requestJson<MonitorLogEntryDto[]>(
      qs ? `/api/v1/monitor/logs?${qs}` : "/api/v1/monitor/logs",
    );
  },
  monitorMetricsRange: (queryId: string, window = "1h") =>
    requestJson<MonitorMetricRangeResponseDto>(
      `/api/v1/monitor/metrics/query_range?query_id=${encodeURIComponent(queryId)}&window=${encodeURIComponent(window)}`,
    ),
  monitorTraces: (limit = 25) =>
    requestJson<MonitorTraceSummaryDto[]>(`/api/v1/monitor/traces?limit=${limit}`),
  monitorTraceWaterfall: (traceId: string) =>
    requestJson<MonitorTraceSpanRowDto[]>(
      `/api/v1/monitor/traces/${encodeURIComponent(traceId)}`,
    ),
  monitorAlerts: () => requestJson<MonitorAlertItemDto[]>("/api/v1/monitor/alerts"),
  silenceMonitorAlert: (alertId: string, severity: string, durationMins: number, comment: string) =>
    requestJson<MonitorAlertItemDto>(
      `/api/v1/monitor/alerts/${encodeURIComponent(alertId)}/silence`,
      {
        method: "POST",
        body: JSON.stringify({ severity, duration_mins: durationMins, comment }),
      },
    ),
  monitorStorage: () => requestJson<MonitorStorageBudgetDto>("/api/v1/monitor/storage"),
  trimMonitorStorage: () =>
    requestJson<MonitorStorageBudgetDto>("/api/v1/monitor/storage/trim", { method: "POST" }),
  monitorGrafanaStatus: () =>
    requestJson<MonitorGrafanaStatusDto>("/api/v1/monitor/grafana-status"),
  exportMonitorBundle: (windowMins = 30) =>
    requestJson<Record<string, unknown>>("/api/v1/monitor/export-bundle", {
      method: "POST",
      body: JSON.stringify({ window_mins: windowMins }),
    }),

  // Phase 5 Search & Inbound Webhook Delivery Audit
  globalSearch: (q: string, limit = 20) =>
    requestJson<GlobalSearchHitDto[]>(
      `/api/v1/search?q=${encodeURIComponent(q)}&limit=${limit}`,
    ),
  inboundWebhookLog: (limit = 25) =>
    requestJson<InboundWebhookReceiptDto[]>(`/api/v1/webhooks/inbound-log?limit=${limit}`),
  // FACTORY_ANCHOR:api_methods
};
