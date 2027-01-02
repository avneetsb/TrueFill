export interface NavItemSpec {
  id: string;
  label: string;
  shortcut: string;
  group: string;
}

export const SEVENTEEN_VIEW_NAV: NavItemSpec[] = [
  { id: "security", label: "Login, Auth & Security", shortcut: "g k", group: "Access" },
  { id: "overview", label: "Home", shortcut: "g h", group: "Live Operations" },
  { id: "option-chain", label: "Option Chain", shortcut: "g c", group: "Live Operations" },
  { id: "approvals", label: "Approvals & Alerts", shortcut: "g a", group: "Live Operations" },
  { id: "risk", label: "Risk & Rules", shortcut: "g r", group: "Live Operations" },
  { id: "tasks", label: "Daily Tasks & Storage", shortcut: "g d", group: "Live Operations" },
  { id: "strategy-lab", label: "Strategy Discovery", shortcut: "g 6", group: "Research & AI" },
  { id: "journal", label: "Trade Journal", shortcut: "g 7", group: "Research & AI" },
  { id: "ml", label: "AI & Market Mood", shortcut: "g 8", group: "Research & AI" },
  { id: "promotions", label: "Live Promotions", shortcut: "g p", group: "Research & AI" },
  { id: "tax", label: "Tax & ITR", shortcut: "g 0", group: "Tax & Universe" },
  { id: "screener", label: "Symbol Picker", shortcut: "g s", group: "Tax & Universe" },
  { id: "analytics", label: "Data Analytics & Readiness", shortcut: "g n", group: "Tax & Universe" },
  { id: "machine", label: "This Machine & Backup", shortcut: "g m", group: "Tax & Universe" },
  { id: "brokers", label: "Broker Hub", shortcut: "g b", group: "Control Plane" },
  { id: "vault", label: "Secret Vault", shortcut: "g v", group: "Control Plane" },
  { id: "monitor", label: "Logs & Monitor", shortcut: "g l", group: "Control Plane" },
];

export interface SidebarNavProps {
  activeView: string;
  onSelect: (id: string) => void;
  compact?: boolean;
  /** Fires when the operator toggles the collapse control or presses `[`. */
  onToggleCompact?: () => void;
}

const NAV_GROUPS = ["Access", "Live Operations", "Research & AI", "Tax & Universe", "Control Plane"];

/** Sidebar: 220 px expanded / 64 px collapsed, grouped, with `aria-current` on the active view. */
export function SidebarNav({ activeView, onSelect, compact = false, onToggleCompact }: SidebarNavProps) {
  return (
    <nav
      aria-label="TrueFill 17-View Command Navigation"
      data-testid="sidebar-nav"
      data-collapsed={compact ? "true" : "false"}
      className={`rounded-xl border border-[#232730] bg-[#0E1014] p-2 text-[#F3F5F8] transition-[width] motion-reduce:transition-none ${compact ? "w-16" : "w-[220px]"}`}
    >
      {onToggleCompact && (
        <button
          type="button"
          onClick={onToggleCompact}
          aria-label={compact ? "Expand navigation" : "Collapse navigation"}
          aria-expanded={!compact}
          className="mb-2 flex min-h-[44px] w-full items-center justify-center rounded-lg border border-[#232730] text-xs text-[#A0A8B8] hover:text-white"
        >
          {compact ? "»" : "« Collapse ( [ )"}
        </button>
      )}
      {NAV_GROUPS.map((group) => {
        const items = SEVENTEEN_VIEW_NAV.filter((n) => n.group === group);
        if (items.length === 0) return null;
        return (
          <div key={group} role="group" aria-label={group} className="mb-2">
            {!compact && (
              <p className="px-2.5 pb-1 pt-2 text-[10px] font-semibold uppercase tracking-wider text-[#6E7788]">
                {group}
              </p>
            )}
            <ul className="space-y-1">
              {items.map((item) => {
                const active = item.id === activeView;
                return (
                  <li key={item.id}>
                    <button
                      type="button"
                      onClick={() => onSelect(item.id)}
                      aria-current={active ? "page" : undefined}
                      title={item.label}
                      className={`flex min-h-[36px] w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-left text-xs transition ${
                        active
                          ? "bg-[#262C38] font-semibold text-white"
                          : "text-[#A0A8B8] hover:bg-[#181B22] hover:text-[#F3F5F8]"
                      }`}
                    >
                      <span className="truncate">{compact ? item.label.slice(0, 2) : item.label}</span>
                      {!compact && (
                        <span className="font-mono text-[10px] text-[#6E7788]">{item.shortcut}</span>
                      )}
                    </button>
                  </li>
                );
              })}
            </ul>
          </div>
        );
      })}
    </nav>
  );
}
