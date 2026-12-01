// Finite safety weakenings for the project tabs of the Tasks layout.
// The harness resolves each document through the catalog and never edits its model.
const document = "desktop-workspace-project-tabs"

export const probes = [
  {
    document,
    name: "Hand the front to the left tab first when the front tab closes",
    expectedRules: ["CloseToNeighbour"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ LET fr == IF front = k THEN Neighbour(tabs, k) ELSE front IN\n       /\\ tabs' = Remove(tabs, k)`,
        `  /\\ LET fr == IF front = k /\\ Index(tabs, k) > 1 THEN tabs[Index(tabs, k) - 1] ELSE IF front = k THEN Neighbour(tabs, k) ELSE front IN\n       /\\ tabs' = Remove(tabs, k)`,
      ),
  },
  {
    document,
    name: "Close the front tab without moving the front",
    expectedRules: ["FrontIsOpen"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ LET fr == IF front = k THEN Neighbour(tabs, k) ELSE front IN\n       /\\ tabs' = Remove(tabs, k)`,
        `  /\\ LET fr == front IN\n       /\\ tabs' = Remove(tabs, k)`,
      ),
  },
  {
    document,
    name: "Open a task tab a second time instead of finding it",
    expectedRules: ["NoTwice"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ tabs' = Ensure(tabs, "task") /\\ ev' = "taskTab"`,
        `  /\\ tabs' = (IF tabs = <<"task">> THEN Append(tabs, "task") ELSE Ensure(tabs, "task")) /\\ ev' = "taskTab"`,
      ),
  },
  {
    document,
    name: "Bring a Command-clicked task to the front",
    expectedRules: ["TaskTabBehind"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ tabs' = Ensure(tabs, "task") /\\ ev' = "taskTab"\n  /\\ UNCHANGED <<shown, front, page, inFront>>`,
        `  /\\ tabs' = Ensure(tabs, "task") /\\ ev' = "taskTab" /\\ front' = "task"\n  /\\ UNCHANGED <<shown, page, inFront>>`,
      ),
  },
  {
    document,
    name: "Select a chat tab without opening its conversation",
    expectedRules: ["DrawnIsInFront"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ front' = k /\\ ev' = "other"\n  /\\ inFront' = Pane("p1", k, inFront)`,
        `  /\\ front' = k /\\ ev' = "other"\n  /\\ inFront' = inFront`,
      ),
  },
  {
    document,
    name: "Let a single click open the lead like a double click",
    expectedRules: ["ClickKeeps"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ shown' = p /\\ ev' = "click"\n  /\\ inFront' = Pane(p, front, inFront)\n  /\\ UNCHANGED <<tabs, front, page>>`,
        `  /\\ shown' = p /\\ ev' = "click"\n  /\\ front' = IF p = "p1" THEN "lead" ELSE front\n  /\\ inFront' = IF p = "p1" THEN "c1" ELSE "c2"\n  /\\ UNCHANGED <<tabs, page>>`,
      ),
  },
  {
    document,
    name: "Let a double click keep the tab that was in front",
    expectedRules: ["DoubleClickLead"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ front' = IF p = "p1" THEN "lead" ELSE front\n  /\\ inFront' = IF p = "p1" THEN "c1" ELSE "c2"\n  /\\ UNCHANGED <<tabs, page>>`,
        `  /\\ inFront' = Pane(p, front, inFront)\n  /\\ UNCHANGED <<tabs, front, page>>`,
      ),
  },
  {
    document,
    name: "Leave a deleted thread's chat tab open",
    expectedRules: ["NoDeletedDrawn"],
    mutate: (spec) =>
      spec.replace(
        `       /\\ tabs' = Remove(tabs, "chat")\n       /\\ front' = fr\n       /\\ inFront' = IF inFront = "t"`,
        `       /\\ tabs' = tabs\n       /\\ front' = front\n       /\\ inFront' = IF inFront = "t"`,
      ),
  },
  {
    document,
    name: "Close Tasks but keep its task page held",
    expectedRules: ["PageInTasks"],
    mutate: (spec) =>
      spec.replace(
        `       /\\ page' = IF k = "tasks" THEN "none" ELSE page`,
        `       /\\ page' = page`,
      ),
  },
  {
    document,
    name: "Back in a task tab without opening the list",
    expectedRules: ["BackShowsList"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ tabs' = Ensure(tabs, "tasks") /\\ front' = "tasks" /\\ page' = "none" /\\ ev' = "back"`,
        `  /\\ tabs' = Ensure(tabs, "tasks") /\\ front' = "tasks" /\\ page' = page /\\ ev' = "back"`,
      ),
  },
  {
    document,
    name: "Follow a conversation into the tabs while another project shows",
    expectedRules: ["OtherProjectKept"],
    mutate: (spec) =>
      spec.replace(
        `       [] s = "c2" -> shown' = "p2" /\\ tabs' = tabs /\\ front' = front`,
        `       [] s = "c2" -> shown' = "p2" /\\ tabs' = tabs /\\ front' = "lead"`,
      ),
  },
]
