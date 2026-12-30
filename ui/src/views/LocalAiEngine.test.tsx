import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ActiveLocalAiCallout, LocalAiEnginePanel } from "./LocalAiEnginePanel";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("LocalAiEngine", () => {
  it("renders Splash/oMLX presets, shared MLX tiers, guardrailed jobs, pure-Rust fallback, active callout, zero Gemini prompts, and zero jargon", () => {
    const html = renderToStaticMarkup(<LocalAiEnginePanel />);
    const callout = renderToStaticMarkup(
      <ActiveLocalAiCallout
        preset="splash"
        model="mlx-community/Qwen3.6-35B-A3B-6bit"
        reachable
      />,
    );

    expect(html).toContain("Local AI Engine Setup");
    expect(html).toContain("Splash (M3+ Fastest)");
    expect(html).toContain("oMLX (All Macs)");
    expect(html).toContain("Custom OpenAI");
    expect(html).toContain("Off (Pure Rust)");
    expect(html).toContain("Test Connection");
    expect(html).toContain("mlx-community/Qwen3.6-35B-A3B-6bit");
    expect(html).toContain("mlx-community/Qwen3.6-35B-A3B-4bit");
    expect(html).toContain("mlx-community/Qwen3.5-9B-Instruct-4bit");
    expect(html).toContain("Pure-Rust Fallback Always Armed");
    expect(html).toContain("Off-Market Only · Zero Live Order Access");
    expect(html.toLowerCase()).not.toContain("gemini");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);

    expect(callout).toContain("Connected on Host");
    expect(callout).toContain("Splash (Host Mac · $0)");
    expect(callout).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
