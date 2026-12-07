# Step 2 — the plan view in the app

Plan, alive while the step is open: [`etape-2-plan-view.md`](../etape-2-plan-view.md).

## Done

| Lot | Change | Content |
|---|---|---|
| 2a — plan geometry and drawing | its own change | D-007 adopted: plan geometry derived in `h3d-core` as a drawing of primitives (fills with their triangles, lines, arcs, text) tagged by layer and element; wall joins derived per node; `i_overlay` and `i_triangle`, after a spike (four walls merged, a door cut, the result triangulated, wasm32 build; errors below 10 nm); room labels at the pole of inaccessibility; egui's painter in the app; `image` for underlays; files through the `Platform` trait with `rfd` and drag and drop; glossary terms added. **Review** (a fresh Claude Code subagent, `docs/plan/review.md`): no blocking finding; fixed: sizes defined as output points (1/72 inch, on paper or screen) and why they belong to the drawing, the arc's sign convention, the north arrow left to the front end, the selection tolerance in metres, "mitre"; kept: the spike's figures in the ADR, as the reason for the crates |

## Measured

* The user's underlays are PNG pictures of about 3300 × 2300 px: within a 4096 px texture limit, without
  downscaling.
