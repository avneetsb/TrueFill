import React, { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import {
  api,
  ApiProblemError,
  type AuthMeResponse,
  type UiPreferencesDto,
} from "@/lib/api";

export type AuthScreenState =
  | "checking"
  | "setup_required"
  | "signed_out"
  | "authenticated"
  | "idle_locked";

export interface AuthContextValue {
  screenState: AuthScreenState;
  username: string;
  me: AuthMeResponse | null;
  vaultSealed: boolean;
  colorblindPalette: boolean;
  lockoutSeconds: number;
  sessionExpiredModalOpen: boolean;
  setSessionExpiredModalOpen: (open: boolean) => void;
  setScreenState: (next: AuthScreenState) => void;
  setVaultSealed: (sealed: boolean) => void;
  toggleColorblindPalette: () => void;
  setLockoutSeconds: (secs: number) => void;
  refreshAuth: () => Promise<void>;
  lockNow: () => Promise<void>;
  signOut: () => Promise<void>;
  emergencyStopTriggered: boolean;
  triggerEmergencyStop: () => Promise<void>;
}

const AuthContext = createContext<AuthContextValue | null>(null);

const AUTH_GATE_PATHS = new Set(["/setup", "/login", "/locked"]);

function syncAuthPathname(state: AuthScreenState, skip: boolean): void {
  if (skip || typeof window === "undefined") return;
  const current = window.location.pathname;
  let desired: string | null = null;
  if (state === "setup_required") desired = "/setup";
  else if (state === "signed_out") desired = "/login";
  else if (state === "idle_locked") desired = "/locked";
  else if (state === "authenticated" && AUTH_GATE_PATHS.has(current)) desired = "/";
  if (desired && desired !== current) {
    window.history.replaceState(null, "", desired);
  }
}

export function AuthProvider({
  initialState = "authenticated",
  initialVaultSealed = false,
  skipBootProbe = false,
  children,
}: {
  initialState?: AuthScreenState;
  initialVaultSealed?: boolean;
  skipBootProbe?: boolean;
  children: React.ReactNode;
}) {
  const [screenState, setScreenState] = useState<AuthScreenState>(
    skipBootProbe ? initialState : "checking",
  );
  const [me, setMe] = useState<AuthMeResponse | null>(null);
  const [vaultSealed, setVaultSealed] = useState<boolean>(initialVaultSealed);
  const [colorblindPalette, setColorblindPalette] = useState<boolean>(() => {
    try {
      return localStorage.getItem("colorblind") === "okabe-ito";
    } catch {
      return false;
    }
  });
  const [prefs, setPrefs] = useState<UiPreferencesDto | null>(null);
  const [lockoutSeconds, setLockoutSeconds] = useState<number>(0);
  const [sessionExpiredModalOpen, setSessionExpiredModalOpen] = useState<boolean>(false);
  const [emergencyStopTriggered, setEmergencyStopTriggered] = useState<boolean>(false);
  const lastActivityRef = useRef<number>(Date.now());
  const wsRef = useRef<WebSocket | null>(null);

  // Countdown tick for progressive sign-in lockouts
  useEffect(() => {
    if (lockoutSeconds <= 0) return;
    const t = window.setInterval(() => {
      setLockoutSeconds((s) => (s > 0 ? s - 1 : 0));
    }, 1000);
    return () => window.clearInterval(t);
  }, [lockoutSeconds]);

  // Apply colorblind attribute to root html element for modals/portals
  useEffect(() => {
    if (typeof document !== "undefined") {
      document.documentElement.setAttribute(
        "data-colorblind",
        colorblindPalette ? "okabe-ito" : "default",
      );
    }
    try {
      localStorage.setItem("colorblind", colorblindPalette ? "okabe-ito" : "standard");
    } catch {
      // Ignore storage restrictions
    }
  }, [colorblindPalette]);

  const loadPreferences = useCallback(async () => {
    try {
      const p = await api.getUiPreferences();
      setPrefs(p);
      setColorblindPalette(Boolean(p.colorblind_palette));
    } catch {
      // Ignore when unauthenticated or locked
    }
  }, []);

  const refreshAuth = useCallback(async () => {
    if (skipBootProbe) return;
    try {
      const boot = await api.bootstrapState();
      setVaultSealed(boot.vault_sealed);
      if (boot.setup_required) {
        setMe(null);
        setScreenState("setup_required");
        return;
      }
      try {
        const profile = await api.me();
        setMe(profile);
        setVaultSealed(Boolean(profile.vault_sealed ?? boot.vault_sealed));
        setSessionExpiredModalOpen(false);
        if (profile.is_locked) {
          setScreenState("idle_locked");
        } else {
          setScreenState("authenticated");
          lastActivityRef.current = Date.now();
          void loadPreferences();
        }
      } catch (err) {
        if (err instanceof ApiProblemError && err.status === 423) {
          setScreenState("idle_locked");
          return;
        }
        if (err instanceof ApiProblemError && err.status === 401) {
          try {
            await api.refreshSession();
            const profile = await api.me();
            setMe(profile);
            setVaultSealed(Boolean(profile.vault_sealed ?? boot.vault_sealed));
            setScreenState(profile.is_locked ? "idle_locked" : "authenticated");
            if (!profile.is_locked) {
              lastActivityRef.current = Date.now();
              void loadPreferences();
            }
            return;
          } catch {
            // Fall through to signed_out
          }
        }
        setMe(null);
        setScreenState("signed_out");
      }
    } catch {
      setScreenState("signed_out");
    }
  }, [loadPreferences, skipBootProbe]);

  useEffect(() => {
    void refreshAuth();
  }, [refreshAuth]);

  useEffect(() => {
    if (screenState !== "checking") {
      syncAuthPathname(screenState, skipBootProbe);
    }
  }, [screenState, skipBootProbe]);

  // Listen to global 401 / 423 events emitted by api.ts
  useEffect(() => {
    if (skipBootProbe) return;
    const onUnauthorized = () => {
      if (screenState === "authenticated") {
        setSessionExpiredModalOpen(true);
      } else {
        setMe(null);
        setScreenState("signed_out");
      }
    };
    const onLocked = () => {
      setScreenState("idle_locked");
    };
    window.addEventListener("app:unauthorized", onUnauthorized);
    window.addEventListener("app:session-locked", onLocked);
    return () => {
      window.removeEventListener("app:unauthorized", onUnauthorized);
      window.removeEventListener("app:session-locked", onLocked);
    };
  }, [screenState, skipBootProbe]);

  // Proactive 12-minute silent refresh while signed in (keeps active 15m access cookie fresh)
  useEffect(() => {
    if (skipBootProbe || screenState !== "authenticated") return;
    const t = window.setInterval(() => {
      void api.refreshSession().catch(() => {
        setSessionExpiredModalOpen(true);
      });
    }, 12 * 60 * 1000);
    return () => window.clearInterval(t);
  }, [screenState, skipBootProbe]);

  // Client-side inactivity auto-lock timer
  useEffect(() => {
    if (skipBootProbe || screenState !== "authenticated") return;
    const idleMins = Math.max(1, me?.idle_lock_minutes ?? 15);
    const bump = () => {
      lastActivityRef.current = Date.now();
    };
    const events: Array<keyof WindowEventMap> = ["mousemove", "keydown", "click", "touchstart"];
    for (const ev of events) {
      window.addEventListener(ev, bump, { passive: true });
    }
    const check = window.setInterval(() => {
      if (Date.now() - lastActivityRef.current >= idleMins * 60 * 1000) {
        void api
          .lockSession()
          .catch(() => undefined)
          .finally(() => setScreenState("idle_locked"));
      }
    }, 15_000);
    return () => {
      for (const ev of events) {
        window.removeEventListener(ev, bump);
      }
      window.clearInterval(check);
    };
  }, [me?.idle_lock_minutes, screenState, skipBootProbe]);

  // Real-time WebSocket session-events listener (instant cross-tab lock/revoke sync)
  useEffect(() => {
    if (
      skipBootProbe ||
      typeof WebSocket === "undefined" ||
      (screenState !== "authenticated" && screenState !== "idle_locked")
    ) {
      return;
    }
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    const wsUrl = `${proto}//${window.location.host}/ws/v1/auth/session-events`;
    let closed = false;
    try {
      const ws = new WebSocket(wsUrl);
      wsRef.current = ws;
      ws.onmessage = (msg) => {
        if (closed) return;
        try {
          const ev = JSON.parse(String(msg.data)) as {
            event_type?: string;
            session_id?: string | null;
          };
          const mySid = me?.session_id ?? null;
          if (ev.event_type === "SESSION_LOCKED" && (!ev.session_id || ev.session_id === mySid)) {
            setScreenState("idle_locked");
          } else if (
            ev.event_type === "SESSION_UNLOCKED" &&
            (!ev.session_id || ev.session_id === mySid)
          ) {
            lastActivityRef.current = Date.now();
            setScreenState("authenticated");
          } else if (
            ev.event_type === "FAMILY_REVOKED" ||
            (ev.event_type === "SESSION_REVOKED" && (!ev.session_id || ev.session_id === mySid)) ||
            (ev.event_type === "SESSIONS_REVOKED_OTHERS" && ev.session_id !== mySid)
          ) {
            setMe(null);
            setScreenState("signed_out");
          }
        } catch {
          // Ignore malformed event frames
        }
      };
      ws.onerror = () => {
        // Non-fatal; REST polling & silent refresh remain active
      };
    } catch {
      // Ignore WS unavailable in restricted test environments
    }
    return () => {
      closed = true;
      wsRef.current?.close();
      wsRef.current = null;
    };
  }, [me?.session_id, screenState, skipBootProbe]);

  const toggleColorblindPalette = useCallback(() => {
    setColorblindPalette((prev) => {
      const next = !prev;
      if (!skipBootProbe && screenState === "authenticated") {
        const payload: UiPreferencesDto = {
          default_mode: prefs?.default_mode ?? "PAPER",
          ws_conflation_ms: prefs?.ws_conflation_ms ?? 150,
          p0_audio_siren_enabled: prefs?.p0_audio_siren_enabled ?? true,
          colorblind_palette: next,
          pinned_underlyings: prefs?.pinned_underlyings ?? ["NIFTY", "BANKNIFTY", "FINNIFTY"],
        };
        setPrefs(payload);
        void api.putUiPreferences(payload).catch(() => undefined);
      }
      return next;
    });
  }, [prefs, screenState, skipBootProbe]);

  const lockNow = useCallback(async () => {
    try {
      await api.lockSession();
    } catch {
      // Fail-closed: still lock UI screen immediately
    }
    setScreenState("idle_locked");
  }, []);

  const signOut = useCallback(async () => {
    try {
      await api.logout();
    } catch {
      // Clear client state regardless
    }
    setMe(null);
    setSessionExpiredModalOpen(false);
    setScreenState("signed_out");
  }, []);

  const triggerEmergencyStop = useCallback(async () => {
    setEmergencyStopTriggered(true);
    try {
      const csrfMatch =
        typeof document !== "undefined" ? document.cookie.match(/(?:^|;\s*)tf_csrf=([^;]+)/) : null;
      const headers: Record<string, string> = { "content-type": "application/json" };
      if (csrfMatch?.[1]) headers["x-csrf-token"] = decodeURIComponent(csrfMatch[1]);
      await fetch("/oob-kill/trip", {
        method: "POST",
        credentials: "include",
        headers,
        body: JSON.stringify({
          scope: "GLOBAL",
          mode: "flatten",
          channel: "UI_LOCK_SCREEN",
          reason: "operator_emergency_stop_button",
        }),
      });
    } catch {
      // Fail-safe latch still reflected in UI banner
    }
  }, []);

  return (
    <AuthContext.Provider
      value={{
        screenState,
        username: me?.username ?? me?.subject ?? "owner",
        me,
        vaultSealed,
        colorblindPalette,
        lockoutSeconds,
        sessionExpiredModalOpen,
        setSessionExpiredModalOpen,
        setScreenState,
        setVaultSealed,
        toggleColorblindPalette,
        setLockoutSeconds,
        refreshAuth,
        lockNow,
        signOut,
        emergencyStopTriggered,
        triggerEmergencyStop,
      }}
    >
      <div data-colorblind={colorblindPalette ? "okabe-ito" : "default"}>{children}</div>
    </AuthContext.Provider>
  );
}

export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) {
    throw new Error("useAuth must be used within AuthProvider");
  }
  return ctx;
}
