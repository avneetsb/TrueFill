import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ActionCenterView } from "./ActionCenterView";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("ActionCenterView", () => {
  it("renders pending semi-auto approvals, downward-only qty cap, HMAC log, recon diffs, alert ACK, and zero jargon", () => {
    const html = renderToStaticMarkup(
      <ActionCenterView
        initialApprovals={[
          {
            order_id: "ord-1",
            mode: "LIVE",
            strategy_name: "Nifty Iron Condor",
            symbol: "NFO:NIFTY:OPT:20261231:242000000:CE",
            side: "SELL",
            qty: 150,
            limit_price_1e4: 2_100_000,
            expires_in_secs: 38,
            status: "PENDING_APPROVAL",
          },
        ]}
        initialReconDiffs={[
          {
            id: "diff-1",
            broker: "Dhan",
            symbol: "NIFTY",
            local_qty: 75,
            broker_qty: 150,
            status: "MISMATCH",
          },
        ]}
      />,
    );

    expect(html).toContain("Approvals &amp; Alerts");
    expect(html).toContain("Nifty Iron Condor");
    expect(html).toContain("max=\"150\"");
    expect(html).toContain("38s");
    expect(html).toContain("HMAC Verified");
    expect(html).toContain("ACK Alert");
    expect(html).toContain("MISMATCH");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
