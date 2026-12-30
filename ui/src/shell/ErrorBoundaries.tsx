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
      const res = await fetch("/oob-kill/trip", {
        method: "POST",
        headers: { "content-type": "application/json" },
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
