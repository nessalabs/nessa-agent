// Finite safety weakenings for a project's tabs beside a split.
// The harness resolves each document through the catalog and never edits its model.
const document = "desktop-workspace-project-tabs-split"

export const probes = [
  {
    document,
    name: "Follow the focused chat even while the drawn one is in a pane",
    expectedRules: ["StillBeside"],
    mutate: (spec) =>
      spec.replace(
        `  IF Drawn(shown, front) \\in Visible(ff, bb)
    THEN UNCHANGED <<shown, front>>`,
        `  IF FALSE
    THEN UNCHANGED <<shown, front>>`,
      ),
  },
  {
    document,
    name: "Keep the tabs still after the drawn chat left every pane",
    expectedRules: ["DrawnVisible"],
    mutate: (spec) =>
      spec.replace(
        `  IF Drawn(shown, front) \\in Visible(ff, bb)
    THEN UNCHANGED <<shown, front>>`,
        `  IF TRUE
    THEN UNCHANGED <<shown, front>>`,
      ),
  },
  {
    document,
    name: "Choose a tab without bringing its chat into the focused pane",
    expectedRules: ["TabFocuses"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ f' = OpenF(c) /\\ b' = OpenB(c) /\\ ev' = "tab"`,
        `  /\\ f' = f /\\ b' = b /\\ ev' = "tab"`,
      ),
  },
]
