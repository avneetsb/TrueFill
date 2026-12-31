import React, { createContext, useContext, useState } from "react";

export type AuthScreenState =
  | "setup_required"
  | "signed_out"
  | "authenticated"
  | "idle_locked";

export interface AuthContextValue {
  screenState: AuthScreenState;
  username: string;
  vaultSealed: boolean;
  colorblindPalette: boolean;
  lockoutSeconds: number;
  setScreenState: (next: AuthScreenState) => void;
  setVaultSealed: (sealed: boolean) => void;
  toggleColorblindPalette: () => void;
  setLockoutSeconds: (secs: number) => void;
  emergencyStopTriggered: boolean;
  triggerEmergencyStop: () => Promise<void>;
}

const AuthContext = createContext<AuthContextValue | null>(null);

export function AuthProvider({
  initialState = "authenticated",
  initialVaultSealed = false,
  children,
}: {
  initialState?: AuthScreenState;
  initialVaultSealed?: boolean;
  children: React.ReactNode;
}) {
  const [screenState, setScreenState] = useState<AuthScreenState>(initialState);
  const [vaultSealed, setVaultSealed] = useState<boolean>(initialVaultSealed);
  const [colorblindPalette, setColorblindPalette] = useState<boolean>(false);
  const [lockoutSeconds, setLockoutSeconds] = useState<number>(0);
  const [emergencyStopTriggered, setEmergencyStopTriggered] = useState<boolean>(false);

  const toggleColorblindPalette = () => {
    setColorblindPalette((prev) => !prev);
  };

  const triggerEmergencyStop = async () => {
    setEmergencyStopTriggered(true);
    try {
      await fetch("/oob-kill/trip", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ scope: "GLOBAL", reason: "operator_ui_button" }),
      });
    } catch {
      // Fail-safe latch still reflected in UI banner
    }
  };

  return (
    <AuthContext.Provider
      value={{
        screenState,
        username: "owner",
        vaultSealed,
        colorblindPalette,
        lockoutSeconds,
        setScreenState,
        setVaultSealed,
        toggleColorblindPalette,
        setLockoutSeconds,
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
