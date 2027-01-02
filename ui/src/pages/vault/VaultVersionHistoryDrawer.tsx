import type { VaultCatalogItemDto, VaultVersionInfoDto } from "@/lib/api";

export interface VaultVersionHistoryDrawerProps {
  secret: VaultCatalogItemDto | null;
  versions: VaultVersionInfoDto[];
  loading: boolean;
  onClose: () => void;
  onRestoreVersion: (secretId: string, version: number) => void;
}

export function VaultVersionHistoryDrawer({
  secret,
  versions,
  loading,
  onClose,
  onRestoreVersion,
}: VaultVersionHistoryDrawerProps) {
  if (!secret) return null;
  const sorted = [...versions].sort((a, b) => b.version - a.version);

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Version History and Safe Rollback"
      className="fixed inset-0 z-50 flex items-center justify-center bg-[var(--color-bg-backdrop)] p-4"
    >
      <div className="w-full max-w-lg rounded-xl border border-[var(--color-border-strong)] bg-[var(--color-bg-surface)] p-5 text-[var(--color-text-primary)] shadow-2xl">
        <div className="flex items-start justify-between gap-2">
          <div>
            <h2 className="text-base font-semibold">
              Version History &amp; Safe Rollback — {secret.display_name}
            </h2>
            <p className="mt-0.5 text-xs text-[var(--color-text-secondary)]">
              Metadata-only timeline · Rollback activates a prior encrypted revision without exposing values.
            </p>
          </div>
          <span className="shrink-0 rounded-full border border-[var(--color-border-strong)] px-2 py-0.5 text-[10px]">
            {sorted.length} VERSIONS
          </span>
        </div>

        <div className="mt-4 max-h-80 space-y-2 overflow-y-auto">
          {loading ? (
            <p className="text-xs text-[var(--color-text-muted)]">Loading saved version metadata…</p>
          ) : sorted.length === 0 ? (
            <p className="rounded-lg bg-[var(--color-bg-elevated)] p-3 text-xs text-[var(--color-text-muted)]">
              No saved versions recorded yet.
            </p>
          ) : (
            sorted.map((v) => {
              const isActive = v.version === secret.kv_version && !v.destroyed && !v.deleted;
              return (
                <div
                  key={v.version}
                  className="flex items-center justify-between gap-3 rounded-lg border px-3 py-2.5 text-xs"
                  style={
                    isActive
                      ? {
                          background: "var(--color-profit-tint)",
                          borderColor: "var(--color-profit-border)",
                        }
                      : {
                          background: "var(--color-bg-elevated)",
                          borderColor: "var(--color-border-subtle)",
                          opacity: v.destroyed ? 0.65 : 1,
                        }
                  }
                >
                  <div>
                    <p
                      className="font-semibold"
                      style={{
                        color: isActive ? "var(--color-profit-text)" : "var(--color-text-primary)",
                      }}
                    >
                      Version {v.version}
                      {isActive ? " (Active)" : v.destroyed ? " (Destroyed)" : v.deleted ? " (Archived)" : ""}
                    </p>
                    <p className="mt-0.5 font-mono text-[11px] text-[var(--color-text-muted)]">
                      {v.created_time ? new Date(v.created_time).toISOString().replace("T", " ").slice(0, 19) : "Recorded"} UTC
                    </p>
                  </div>
                  {isActive ? (
                    <span
                      className="rounded-full border px-2 py-0.5 text-[10px] font-bold"
                      style={{
                        borderColor: "var(--color-profit-border)",
                        color: "var(--color-profit-text)",
                      }}
                    >
                      ACTIVE
                    </span>
                  ) : v.destroyed ? (
                    <span className="rounded-full border border-[var(--color-border-strong)] px-2 py-0.5 text-[10px] text-[var(--color-text-muted)]">
                      WIPED
                    </span>
                  ) : (
                    <button
                      type="button"
                      onClick={() => onRestoreVersion(secret.secret_id, v.version)}
                      className="rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-surface)] px-2.5 py-1 text-[11px] font-medium text-[var(--color-info-text)] hover:bg-[var(--color-bg-hover)]"
                    >
                      Restore Version {v.version}
                    </button>
                  )}
                </div>
              );
            })
          )}
        </div>

        <div className="mt-4 flex justify-end">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-[var(--color-border-strong)] px-3 py-1.5 text-xs text-[var(--color-text-secondary)]"
          >
            Close
          </button>
        </div>
      </div>
    </div>
  );
}
