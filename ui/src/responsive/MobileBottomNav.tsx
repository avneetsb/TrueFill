import { useState } from "react";
import { Activity, Bell, Menu, ShieldAlert } from "lucide-react";
import { SEVENTEEN_VIEW_NAV } from "@/shell/SidebarNav";

export interface MobileBottomNavProps {
  activeTab: string;
  onSelectTab: (tab: string) => void;
  /** Unacknowledged alert count shown as a badge on the Alerts tab. */
  alertCount?: number;
}

const PRIMARY_TABS = [
  { id: "overview", label: "Home", icon: Activity },
  { id: "action-center", label: "Approvals", icon: ShieldAlert },
  { id: "alerts", label: "Alerts", icon: Bell },
] as const;

/**
 * 4-tab thumb-friendly Mobile & Tablet navigation bar (`390px` / `768px`): Home, Approvals,
 * Alerts, More. "More" opens a drawer listing all 17 views.
 */
export function MobileBottomNav({ activeTab, onSelectTab, alertCount = 0 }: MobileBottomNavProps) {
  const [moreOpen, setMoreOpen] = useState(false);
  return (
    <>
      {moreOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="All 17 views"
          data-testid="mobile-more-drawer"
          className="fixed inset-0 z-50 flex flex-col justify-end bg-black/60 lg:hidden"
        >
          <div className="max-h-[75vh] overflow-y-auto rounded-t-2xl border-t border-[#232730] bg-[#0E1014] p-4 pb-20">
            <div className="mb-2 flex items-center justify-between">
              <h2 className="text-sm font-semibold text-white">All views</h2>
              <button
                type="button"
                onClick={() => setMoreOpen(false)}
                className="min-h-[44px] min-w-[44px] rounded border border-[#323846] px-3 text-xs text-[#A0A8B8]"
              >
                Close
              </button>
            </div>
            <ul className="grid grid-cols-2 gap-2">
              {SEVENTEEN_VIEW_NAV.map((item) => (
                <li key={item.id}>
                  <button
                    type="button"
                    onClick={() => {
                      onSelectTab(item.id);
                      setMoreOpen(false);
                    }}
                    className="min-h-[44px] w-full rounded-lg border border-[#232730] px-3 text-left text-xs text-[#F3F5F8]"
                  >
                    {item.label}
                  </button>
                </li>
              ))}
            </ul>
          </div>
        </div>
      )}
      <nav
        aria-label="Mobile quick navigation"
        data-testid="mobile-bottom-nav"
        className="fixed inset-x-0 bottom-0 z-40 flex items-center justify-around border-t bg-background/95 py-1.5 backdrop-blur lg:hidden"
      >
        {PRIMARY_TABS.map(({ id, label, icon: Icon }) => {
          const isActive = activeTab === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => onSelectTab(id)}
              aria-current={isActive ? "page" : undefined}
              className={`relative flex min-h-[44px] min-w-[64px] flex-col items-center justify-center gap-0.5 rounded px-2 text-[11px] font-medium ${
                isActive ? "text-primary" : "text-muted-foreground"
              }`}
            >
              <Icon className="h-4 w-4" />
              <span>{label}</span>
              {id === "alerts" && alertCount > 0 && (
                <span className="absolute right-2 top-0.5 rounded-full bg-rose-600 px-1.5 text-[9px] font-bold text-white">
                  {alertCount}
                </span>
              )}
            </button>
          );
        })}
        <button
          type="button"
          onClick={() => setMoreOpen(true)}
          className="flex min-h-[44px] min-w-[64px] flex-col items-center justify-center gap-0.5 rounded px-2 text-[11px] font-medium text-muted-foreground"
        >
          <Menu className="h-4 w-4" />
          <span>More</span>
        </button>
      </nav>
    </>
  );
}
