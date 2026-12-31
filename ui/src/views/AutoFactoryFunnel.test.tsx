import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { MlRegimeAutoFactory } from "./MlRegimeAutoFactory";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("AutoFactoryFunnel", () => {
  it("renders 7-stage discovery funnel, budget burn bars, <= 10 Paper Shadow slots, independent PAUSE AUTONOMY toggle, and bounds violation surface cleanly", () => {
    const html = renderToStaticMarkup(
      <MlRegimeAutoFactory
        initialAutonomyEnabled
        initialBoundsError="ERR_BOUNDS_VIOLATION: Nightly trial budget must stay between 100 and 100,000."
      />,
    );

    expect(html).toContain("7-Stage Automated Discovery Funnel");
    expect(html).toContain("1 · Market Gap Scoring");
    expect(html).toContain("7 · Operator Review Dossier");
    expect(html).toContain("Nightly Trial Budget Burn");
    expect(html).toContain("Ranked Paper Shadow Slots (Max 10)");
    expect(html).toContain("PAUSE AUTONOMY");
    expect(html).toContain("ERR_BOUNDS_VIOLATION");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
