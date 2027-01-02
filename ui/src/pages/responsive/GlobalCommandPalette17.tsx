import { useState } from "react";
import { api, type GlobalSearchHitDto } from "@/lib/api";
import { SEVENTEEN_VIEW_NAV } from "@/shell/SidebarNav";

export interface GlobalCommandPalette17Props {
  open: boolean;
  colorblindPalette: boolean;
  initialHits?: GlobalSearchHitDto[];
  onSelectView: (viewId: string) => void;
  onToggleColorblind: () => void;
  onClose: () => void;
}

export function GlobalCommandPalette17({
  open,
  colorblindPalette,
  initialHits = [],
  onSelectView,
  onToggleColorblind,
  onClose,
}: GlobalCommandPalette17Props) {
  const [query, setQuery] = useState("");
  const [remoteHits, setRemoteHits] = useState<GlobalSearchHitDto[]>(initialHits);

  if (!open) return null;

  const q = query.trim().toLowerCase();
  const matchingViews = SEVENTEEN_VIEW_NAV.filter(
    (item) =>
      !q ||
      item.label.toLowerCase().includes(q) ||
      item.group.toLowerCase().includes(q) ||
      item.shortcut.toLowerCase().includes(q),
  );

  const handleQueryChange = async (next: string) => {
    setQuery(next);
    if (next.trim().length >= 2) {
      try {
        const hits = await api.globalSearch(next.trim(), 12);
        setRemoteHits(hits);
      } catch {
        // Keep local 17-view matches available even offline
      }
    } else {
      setRemoteHits(initialHits);
    }
  };

  return (
    <div
      role="dialog"
      aria-label="Global 17-View Command Palette"
      data-testid="command-palette-17"
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/70 p-4 pt-16 backdrop-blur-xs"
    >
      <div className="w-full max-w-xl rounded-xl border border-[#323846] bg-[#12151C] p-4 text-[#F3F5F8] shadow-2xl">
        <div className="mb-3 flex items-center justify-between gap-2 border-b border-[#232730] pb-2.5">
          <div className="flex-1">
            <label htmlFor="cmd-k-search-input" className="sr-only">
              Jump across all 17 views and operator entities
            </label>
            <input
              id="cmd-k-search-input"
              value={query}
              onChange={(e) => void handleQueryChange(e.target.value)}
              placeholder="Jump to any of 17 views, brokers, vault items, or alerts..."
              className="w-full rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-2 text-sm text-[#F3F5F8] outline-none focus:border-blue-500"
            />
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-[#323846] px-2.5 py-2 text-xs text-[#A0A8B8] hover:text-white"
          >
            Esc
          </button>
        </div>

        <div className="mb-3 flex flex-wrap gap-2" data-testid="palette-safety-actions">
          <button
            type="button"
            onClick={() => {
              onClose();
              window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", shiftKey: true }));
            }}
            className="min-h-[44px] rounded-lg border border-rose-500/60 bg-rose-950/40 px-3 text-xs font-semibold text-rose-100"
          >
            Emergency stop…
          </button>
          <button
            type="button"
            onClick={() => {
              onSelectView("approvals");
              onClose();
            }}
            className="min-h-[44px] rounded-lg border border-[#323846] px-3 text-xs text-[#F3F5F8]"
          >
            Review pending approvals
          </button>
        </div>

        <div className="mb-3 flex items-center justify-between rounded-lg border border-[#232730] bg-[#0E1014] px-3 py-2 text-xs">
          <span>Accessibility Palette (Okabe-Ito Blue / Vermilion)</span>
          <button
            type="button"
            onClick={onToggleColorblind}
            className="rounded-md border border-blue-500/40 bg-blue-950/40 px-2.5 py-1 font-semibold text-blue-200 hover:bg-blue-900/50"
          >
            {colorblindPalette ? "Colorblind Palette: On" : "Colorblind Palette: Off"}
          </button>
        </div>

        <div className="max-h-[65vh] space-y-3 overflow-y-auto pr-1 text-xs">
          <div>
            <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-wide text-[#6E7788]">
              17 Hierarchical Operator Views ({matchingViews.length})
            </div>
            <div className="grid gap-1 sm:grid-cols-2">
              {matchingViews.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => {
                    onSelectView(item.id);
                    onClose();
                  }}
                  className="flex items-center justify-between rounded-lg border border-[#232730] bg-[#0E1014] px-2.5 py-2 text-left hover:bg-[#1F242E]"
                >
                  <span>{item.label}</span>
                  <span className="font-mono text-[10px] text-[#6E7788]">{item.shortcut}</span>
                </button>
              ))}
            </div>
          </div>

          {remoteHits.length > 0 && (
            <div>
              <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-wide text-[#6E7788]">
                Live Search Results ({remoteHits.length})
              </div>
              <ul className="space-y-1">
                {remoteHits.map((hit, idx) => (
                  <li key={`${hit.view_id}-${hit.title}-${idx}`}>
                    <button
                      type="button"
                      onClick={() => {
                        onSelectView(hit.view_id);
                        onClose();
                      }}
                      className="flex w-full items-center justify-between rounded-lg border border-[#232730] bg-[#0E1014] px-3 py-2 text-left hover:bg-[#1F242E]"
                    >
                      <div>
                        <div className="font-medium text-[#F3F5F8]">{hit.title}</div>
                        <div className="text-[11px] text-[#A0A8B8]">{hit.subtitle}</div>
                      </div>
                      <span className="rounded bg-[#181B22] px-2 py-0.5 font-mono text-[10px] text-blue-300">
                        {hit.category}
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
