import { Activity, BookOpen, ShieldAlert, SlidersHorizontal } from "lucide-react";

export interface MobileBottomNavProps {
  activeTab: string;
  onSelectTab: (tab: string) => void;
}

const MOBILE_TABS = [
  { id: "overview", label: "Home", icon: Activity },
  { id: "action-center", label: "Approvals", icon: ShieldAlert },
  { id: "risk-top20", label: "Risk & Top-20", icon: SlidersHorizontal },
  { id: "journal", label: "Journal", icon: BookOpen },
] as const;

/**
 * 4-tab thumb-friendly Mobile & Tablet navigation bar (`390px` / `768px`, `tf-p4-f11-t6`)
 * covering the 8-screen responsive suite cleanly with zero clipped overflow.
 */
export function MobileBottomNav({ activeTab, onSelectTab }: MobileBottomNavProps) {
  return (
    <nav
      aria-label="Mobile quick navigation"
      data-testid="mobile-bottom-nav"
      className="fixed inset-x-0 bottom-0 z-40 flex items-center justify-around border-t bg-background/95 py-1.5 backdrop-blur md:hidden"
    >
      {MOBILE_TABS.map(({ id, label, icon: Icon }) => {
        const isActive = activeTab === id;
        return (
          <button
            key={id}
            type="button"
            onClick={() => onSelectTab(id)}
            className={`flex min-h-[44px] min-w-[64px] flex-col items-center justify-center gap-0.5 rounded px-2 text-[11px] font-medium ${
              isActive ? "text-primary" : "text-muted-foreground"
            }`}
          >
            <Icon className="h-4 w-4" />
            <span>{label}</span>
          </button>
        );
      })}
    </nav>
  );
}
