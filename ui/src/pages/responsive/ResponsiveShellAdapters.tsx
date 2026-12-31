import React from "react";
import { SEVENTEEN_VIEW_NAV, SidebarNav } from "@/shell/SidebarNav";

export interface ResponsiveShellAdaptersProps {
  viewport: "desktop" | "tablet" | "mobile";
  activeView: string;
  colorblindPalette?: boolean;
  mobileDrawerOpen?: boolean;
  onSelectView: (id: string) => void;
  onEmergencyStop?: () => void;
  children?: React.ReactNode;
}

export function ResponsiveShellAdapters({
  viewport,
  activeView,
  colorblindPalette = false,
  mobileDrawerOpen = false,
  onSelectView,
  onEmergencyStop,
  children,
}: ResponsiveShellAdaptersProps) {
  return (
    <div
      data-viewport={viewport}
      data-colorblind={colorblindPalette ? "okabe-ito" : "standard"}
      className="min-w-0 rounded-xl border border-[#232730] bg-[#0B0D11] text-[#F3F5F8]"
    >
      {/* 390px Mobile Sticky Emergency Bar & 17-View Menu Drawer (19.4 / 19.9) */}
      {viewport === "mobile" && (
        <div className="space-y-3 p-3" data-testid="mobile-shell-390">
          <div className="flex items-center justify-between gap-2 rounded-lg border border-rose-500/40 bg-rose-950/30 px-3 py-2 text-xs">
            <span className="font-semibold">Mobile Guard · 390px</span>
            <button
              type="button"
              onClick={onEmergencyStop}
              className="rounded-md bg-rose-700 px-3 py-1 font-bold text-white"
            >
              EMERGENCY STOP
            </button>
          </div>
          {mobileDrawerOpen && (
            <nav
              aria-label="Mobile Complete 17-View Menu Drawer"
              className="grid grid-cols-2 gap-1.5 rounded-lg border border-[#232730] bg-[#12151C] p-2.5 text-xs"
            >
              {SEVENTEEN_VIEW_NAV.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onSelectView(item.id)}
                  className={`rounded-md px-2 py-1.5 text-left ${
                    item.id === activeView
                      ? "bg-[#262C38] font-semibold text-white"
                      : "text-[#A0A8B8]"
                  }`}
                >
                  {item.label}
                </button>
              ))}
            </nav>
          )}
          <div className="space-y-3">{children}</div>
        </div>
      )}

      {/* 768px Tablet 64px Compact Rail + Split Detail View (19.5 / 19.10) */}
      {viewport === "tablet" && (
        <div className="flex gap-3 p-3" data-testid="tablet-shell-768">
          <SidebarNav activeView={activeView} onSelect={onSelectView} compact={true} />
          <div className="min-w-0 flex-1 space-y-3">{children}</div>
        </div>
      )}

      {/* 1440px Desktop Full Sidebar + Main Stage */}
      {viewport === "desktop" && (
        <div className="flex gap-4 p-4" data-testid="desktop-shell-1440">
          <SidebarNav activeView={activeView} onSelect={onSelectView} compact={false} />
          <div className="min-w-0 flex-1 space-y-4">{children}</div>
        </div>
      )}
    </div>
  );
}
