import { Component, type ErrorInfo, type ReactNode } from "react";

interface ErrorBoundaryProps {
  children: ReactNode;
}

interface ErrorBoundaryState {
  hasError: boolean;
  tripStatus: string | null;
}

/**
 * Zero-dependency React error boundary wrapping the persistent Safety Header (`tf-p2-f10-t1`).
 *
 * If any runtime JavaScript exception occurs inside the Safety Header, this boundary falls back
 * strictly to a bare native HTML `<button>` wired directly to `fetch('/oob-kill/trip', { method: 'POST' })`
 * so the operator can always halt trading even during a frontend crash.
 */
export class SafetyHeaderErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  constructor(props: ErrorBoundaryProps) {
    super(props);
    this.state = { hasError: false, tripStatus: null };
  }

  static getDerivedStateFromError(): ErrorBoundaryState {
    return { hasError: true, tripStatus: null };
  }

  override componentDidCatch(_error: Error, _info: ErrorInfo): void {
    // Intentionally keep fallback zero-dependency so emergency stop never throws.
  }

  private handleRawOobTrip = async (): Promise<void> => {
    try {
      const csrf =
        typeof document !== "undefined"
          ? document.cookie.match(/(?:^|;\s*)tf_csrf=([^;]+)/)?.[1]
          : undefined;
      const headers: Record<string, string> = { "content-type": "application/json" };
      if (csrf) headers["x-csrf-token"] = decodeURIComponent(csrf);
      const res = await fetch("/oob-kill/trip", {
        method: "POST",
        credentials: "include",
        headers,
        body: JSON.stringify({
          scope: "global",
          mode: "flatten",
          channel: "HTML_FALLBACK",
          reason: "Safety header error boundary emergency stop",
        }),
      });
      this.setState({
        hasError: true,
        tripStatus: res.ok ? "EMERGENCY STOP SENT" : `STOP HTTP ${res.status}`,
      });
    } catch {
      this.setState({ hasError: true, tripStatus: "STOP REQUEST FAILED — RETRY OR USE CLI" });
    }
  };

  override render(): ReactNode {
    if (this.state.hasError) {
      return (
        <div
          role="alert"
          data-testid="safety-header-raw-fallback"
          style={{
            backgroundColor: "#be123c",
            color: "#ffffff",
            padding: "10px 16px",
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            fontFamily: "system-ui, sans-serif",
            position: "sticky",
            top: 0,
            zIndex: 9999,
          }}
        >
          <strong>Safety Bar Recovery Mode — Trading Controls Paused</strong>
          <div style={{ display: "flex", alignItems: "center", gap: "12px" }}>
            {this.state.tripStatus && <span>{this.state.tripStatus}</span>}
            <button
              type="button"
              onClick={() => void this.handleRawOobTrip()}
              style={{
                backgroundColor: "#111827",
                color: "#ffffff",
                border: "2px solid #ffffff",
                padding: "10px 16px",
                minHeight: "44px",
                minWidth: "44px",
                fontWeight: 700,
                cursor: "pointer",
              }}
            >
              EMERGENCY STOP ALL (OOB)
            </button>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}


interface ScopedBoundaryProps {
  children: ReactNode;
  /** Plain-English name of the area, shown in the fallback (e.g. "Home"). */
  label: string;
  /** Changing this key resets the boundary (route change / manual retry). */
  resetKey?: string;
}

interface ScopedBoundaryState {
  hasError: boolean;
}

/** Full-page route boundary: a crashed screen never takes down the safety header or navigation. */
export class RouteErrorBoundary extends Component<ScopedBoundaryProps, ScopedBoundaryState> {
  state: ScopedBoundaryState = { hasError: false };

  static getDerivedStateFromError(): ScopedBoundaryState {
    return { hasError: true };
  }

  override componentDidUpdate(prev: ScopedBoundaryProps): void {
    if (this.state.hasError && prev.resetKey !== this.props.resetKey) {
      this.setState({ hasError: false });
    }
  }

  override render(): ReactNode {
    if (!this.state.hasError) return this.props.children;
    return (
      <div
        role="alert"
        data-testid="route-error-boundary"
        className="m-4 rounded-lg border border-rose-500/50 bg-rose-950/30 p-6 text-sm text-rose-100"
      >
        <p className="font-semibold">{this.props.label} hit a problem and was paused.</p>
        <p className="mt-1 text-rose-200/80">
          Your positions and the emergency stop are not affected. Reload this screen to try again.
        </p>
        <button
          type="button"
          className="mt-3 min-h-[44px] rounded border border-rose-300 px-4 font-semibold"
          onClick={() => this.setState({ hasError: false })}
        >
          Reload this screen
        </button>
      </div>
    );
  }
}

/** Card-level boundary: one failing widget shows a small inline notice; siblings keep working. */
export class WidgetErrorBoundary extends Component<ScopedBoundaryProps, ScopedBoundaryState> {
  state: ScopedBoundaryState = { hasError: false };

  static getDerivedStateFromError(): ScopedBoundaryState {
    return { hasError: true };
  }

  override render(): ReactNode {
    if (!this.state.hasError) return this.props.children;
    return (
      <div
        role="alert"
        data-testid="widget-error-boundary"
        className="rounded-lg border border-amber-500/40 bg-amber-950/20 p-3 text-xs text-amber-100"
      >
        {this.props.label} is temporarily unavailable.{" "}
        <button
          type="button"
          className="underline"
          onClick={() => this.setState({ hasError: false })}
        >
          Try again
        </button>
      </div>
    );
  }
}
