import {
  Activity,
  Award,
  BarChart3,
  BookOpen,
  CheckSquare,
  ChevronLeft,
  ChevronRight,
  Cpu,
  Filter,
  Grid3x3,
  HardDrive,
  KeyRound,
  ListChecks,
  Lock,
  Plug,
  ReceiptIndianRupee,
  Shield,
  Terminal,
  TrendingUp,
  type LucideIcon,
} from "lucide-react";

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

const NAV_ICONS: Record<string, LucideIcon> = {
  security: Lock,
  overview: Activity,
  "option-chain": Grid3x3,
  approvals: CheckSquare,
  risk: Shield,
  tasks: ListChecks,
  "strategy-lab": TrendingUp,
  journal: BookOpen,
  ml: Cpu,
  promotions: Award,
  tax: ReceiptIndianRupee,
  screener: Filter,
  analytics: BarChart3,
  machine: HardDrive,
  brokers: Plug,
  vault: KeyRound,
  monitor: Terminal,
};

export interface SidebarNavProps {
  activeView: string;
  onSelect: (id: string) => void;
  compact?: boolean;
  /** Fires when the operator toggles the collapse control or presses `[`. */
  onToggleCompact?: () => void;
  /** When true, fills the mobile/tablet slide-over drawer instead of docking sticky. */
  inDrawer?: boolean;
}

const NAV_GROUPS = ["Access", "Live Operations", "Research & AI", "Tax & Universe", "Control Plane"];

/** Full-height docked Paper sidebar: 220 px expanded / 64 px collapsed, grouped, with icons and blue active bar. */
export function SidebarNav({
  activeView,
  onSelect,
  compact = false,
  onToggleCompact,
  inDrawer = false,
}: SidebarNavProps) {
  return (
    <nav
      aria-label="TrueFill 17-View Command Navigation"
      data-testid="sidebar-nav"
      data-collapsed={compact ? "true" : "false"}
      className={
        inDrawer
          ? "flex h-full w-full flex-col overflow-y-auto bg-[#0E1014] px-2.5 py-3 text-[#F3F5F8]"
          : `sticky top-[84px] box-border flex h-[calc(100vh-84px)] shrink-0 flex-col overflow-y-auto border-r border-[#232730] bg-[#0E1014] text-[#F3F5F8] transition-[width] motion-reduce:transition-none ${
              compact ? "w-16 min-w-16 max-w-16 px-2 py-3" : "w-[220px] min-w-[220px] px-2.5 py-3"
            }`
      }
    >
      <div
        className={`mb-2.5 flex items-center border-b border-[#1C2029] pb-2 ${
          compact ? "justify-center" : "justify-between px-1.5"
        }`}
      >
        {!compact && (
          <span className="text-[10px] font-bold uppercase tracking-[0.08em] text-[#6E7788]">
            Navigation
          </span>
        )}
        {onToggleCompact && (
          <button
            type="button"
            onClick={onToggleCompact}
            aria-label={compact ? "Expand navigation" : "Collapse navigation"}
            aria-expanded={!compact}
            title={compact ? "Expand navigation ( [ )" : "Collapse navigation ( [ )"}
            className="flex h-6 w-6 items-center justify-center rounded-md border border-[#232730] bg-[#181B22] text-[#A0A8B8] transition-colors hover:border-[#323846] hover:bg-[#1F242E] hover:text-white"
          >
            {compact ? <ChevronRight className="h-3.5 w-3.5" /> : <ChevronLeft className="h-3.5 w-3.5" />}
          </button>
        )}
      </div>

      <div className="flex-1 space-y-3">
        {NAV_GROUPS.map((group) => {
          const items = SEVENTEEN_VIEW_NAV.filter((n) => n.group === group);
          if (items.length === 0) return null;
          return (
            <div key={group} role="group" aria-label={group}>
              {!compact && (
                <p className="px-2 pb-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-[#6E7788]">
                  {group}
                </p>
              )}
              <ul className="space-y-0.5">
                {items.map((item) => {
                  const active = item.id === activeView;
                  const Icon = NAV_ICONS[item.id] ?? Activity;
                  return (
                    <li key={item.id}>
                      <button
                        type="button"
                        onClick={() => onSelect(item.id)}
                        aria-current={active ? "page" : undefined}
                        title={`${item.label} (${item.shortcut})`}
                        className={`flex min-h-[34px] w-full items-center rounded-md border text-left text-xs transition-colors ${
                          compact ? "justify-center px-0 py-1.5" : "justify-between gap-2 px-2 py-1.5"
                        } ${
                          active
                            ? "border-[#3B82F6]/45 border-l-[3px] border-l-[#3B82F6] bg-[#1D4ED8]/15 font-semibold text-white"
                            : "border-transparent text-[#A0A8B8] hover:border-[#323846]/60 hover:bg-[#1F242E] hover:text-[#F3F5F8]"
                        }`}
                      >
                        <span className={`flex min-w-0 items-center ${compact ? "" : "gap-2"}`}>
                          <Icon
                            className={`h-3.5 w-3.5 shrink-0 ${
                              active ? "text-[#93C5FD]" : "text-[#6E7788]"
                            }`}
                          />
                          {!compact && <span className="truncate">{item.label}</span>}
                        </span>
                        {!compact && (
                          <span className="shrink-0 font-mono text-[10px] text-[#6E7788]">
                            {item.shortcut}
                          </span>
                        )}
                      </button>
                    </li>
                  );
                })}
              </ul>
            </div>
          );
        })}
      </div>
    </nav>
  );
}
