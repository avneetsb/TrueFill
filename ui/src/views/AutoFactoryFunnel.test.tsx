import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { MlRegimeAutoFactory } from "./MlRegimeAutoFactory";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-7])\b/;

describe("AutoFactoryFunnel", () => {
  it("renders 7-stage discovery funnel, nightly budget usage, 1..10 slot bar, independent Pause Discovery toggle, and bounds alert", () => {
    const html = renderToStaticMarkup(
      <MlRegimeAutoFactory
        disableLiveFetch
        initialAutonomyEnabled
        initialBoundsError="Nightly trial budget must stay between 100 and 100,000."
      />,
    );

    expect(html).toContain("Overnight Discovery Funnel &amp; Practice Slots");
    expect(html).toContain("1 · Market Gap Scoring");
    expect(html).toContain("7 · Ready for Human Review");
    expect(html).toContain("Nightly Budget Usage");
    expect(html).toContain("Practice Slot Capacity (Max 10)");
    expect(html).toContain("Pause Discovery");
    expect(html).toContain("Budget Limit Rejected");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
