const document = "desktop-workspace-places-screen"

export const probes = [
  {
    document,
    name: "Leave a page open while work is brought in front under it",
    expectedRules: ["NothingHiddenUnderPage"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Go("front", "tasks", entryFront)`,
        `  /\\ Go("front", view, entryFront)`,
      ),
  },
  {
    document,
    name: "The chat in front deleted elsewhere turns back to Tasks",
    expectedRules: ["ColumnsKeepScreen"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Go("frontWent", view, entryFront)`,
        `  /\\ Go("frontWent", "tasks", entryFront)`,
      ),
  },
  {
    document,
    name: "A key that acts on the chats stays on the page",
    expectedRules: ["NothingHiddenUnderPage"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Go("workKey", "tasks", entryFront)`,
        `  /\\ Go("workKey", view, entryFront)`,
      ),
  },
  {
    document,
    name: "Showing or hiding the sidebar turns back to Tasks (the old rule)",
    expectedRules: ["ColumnsKeepScreen"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Go("sidebarToggle", view, entryFront)`,
        `  /\\ Go("sidebarToggle", "tasks", entryFront)`,
      ),
  },
  {
    document,
    name: "An agent opening the right panel turns back to Tasks",
    expectedRules: ["ColumnsKeepScreen"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Go("panelByAgent", view, entryFront)`,
        `  /\\ Go("panelByAgent", "tasks", entryFront)`,
      ),
  },
  {
    document,
    name: "The panel key acts on a page and turns back to Tasks",
    expectedRules: ["ColumnsKeepScreen"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Go("panelKey", view, entryFront)`,
        `  /\\ Go("panelKey", IF OnPage THEN "tasks" ELSE view, entryFront)`,
      ),
  },
  {
    document,
    name: "Draw the right panel's buttons on a page",
    expectedRules: ["NoColumnControlsOnPage"],
    mutate: (spec) => spec.replace(`ColumnControls == ~OnPage`, `ColumnControls == TRUE`),
  },
  {
    document,
    name: "A maximized panel keeps the sidebar inert on a page",
    expectedRules: ["PageOwnsTheWindow"],
    mutate: (spec) =>
      spec.replace(`SidebarInert == maxed /\\ ~OnPage`, `SidebarInert == maxed`),
  },
  {
    document,
    name: "Draw the right panel on a page",
    expectedRules: ["PageOwnsTheWindow"],
    mutate: (spec) =>
      spec.replace(`PanelDrawn == panel /\\ ~OnPage`, `PanelDrawn == panel`),
  },
  {
    document,
    name: "Escape on a page docks the hidden maximized panel",
    expectedRules: ["PanelWaitsUnderPage"],
    mutate: (spec) =>
      spec.replace(`  /\\ maxed' = (maxed /\\ OnPage)`, `  /\\ maxed' = FALSE`),
  },
  {
    document,
    name: "A key that declines on a page still docks the panel",
    expectedRules: ["PanelWaitsUnderPage"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Go("declinedWork", view, entryFront)
  /\\ UNCHANGED <<sidebar, list, panel, maxed, front>>`,
        `  /\\ maxed' = FALSE
  /\\ Go("declinedWork", view, entryFront)
  /\\ UNCHANGED <<sidebar, list, panel, front>>`,
      ),
  },
  {
    document,
    name: "Work brought in front from a page leaves the panel maximized over it",
    expectedRules: ["WorkSeen"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ maxed' = FALSE\n  /\\ Go("front", "tasks", entryFront)`,
        `  /\\ UNCHANGED maxed\n  /\\ Go("front", "tasks", entryFront)`,
      ),
  },
  {
    document,
    name: "Search with no session list leaves the page before any pick",
    expectedRules: ["ColumnsKeepScreen"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Go("ask", view, entryFront)`,
        `  /\\ Go("ask", "tasks", entryFront)`,
      ),
  },
]
