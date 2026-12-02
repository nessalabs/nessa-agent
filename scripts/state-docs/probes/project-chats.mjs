// Finite safety weakenings for the Chats tab of a project page.
// The harness resolves each document through the catalog and never edits its model.
const document = "desktop-workspace-project-chats"

export const probes = [
  {
    document,
    name: "Open a picked chat in a new tab instead of in the Chats tab's place",
    expectedRules: ["PickReplacesChats"],
    mutate: (spec) =>
      spec.replace(
        `       [] OTHER -> front' = "chat" /\\ tabs' = Swap(tabs, "chats", "chat")`,
        `       [] OTHER -> front' = "chat" /\\ tabs' = Append(tabs, "chat")`,
      ),
  },
  {
    document,
    name: "Pick a chat without opening its conversation",
    expectedRules: ["DrawnIsInFront"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ inFront' = PaneOf(front', "none", inFront) /\\ ev' = "pick"`,
        `  /\\ inFront' = inFront /\\ ev' = "pick"`,
      ),
  },
  {
    document,
    name: "Bring a Command-clicked chat to the front",
    expectedRules: ["PickTabBehind"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ ev' = "pickTab"\n  /\\ UNCHANGED <<front, peek, inFront>>`,
        `  /\\ ev' = "pickTab" /\\ front' = "chat" /\\ inFront' = "t"\n  /\\ UNCHANGED peek`,
      ),
  },
  {
    document,
    name: "Put a Command-clicked chat at the end of the row",
    expectedRules: ["PickTabBehind"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ tabs' = IF Has("chat") THEN tabs ELSE After(tabs, "chats", "chat")`,
        `  /\\ tabs' = Ensure(tabs, "chat")`,
      ),
  },
  {
    document,
    name: "Let picking the lead keep the list in front",
    expectedRules: ["PickLeavesList"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ CASE s = "c1" -> front' = "lead" /\\ tabs' = tabs\n       [] Has("chat")`,
        `  /\\ CASE s = "c1" -> front' = front /\\ tabs' = tabs\n       [] Has("chat")`,
      ),
  },
  {
    document,
    name: "Peek at a chat without drawing it",
    expectedRules: ["DrawnIsInFront"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ peek' = s /\\ inFront' = s /\\ ev' = "other"`,
        `  /\\ peek' = s /\\ ev' = "other" /\\ UNCHANGED inFront`,
      ),
  },
  {
    document,
    name: "Keep peeking at a deleted thread",
    expectedRules: ["NoDeletedDrawn"],
    mutate: (spec) =>
      spec.replace(
        `         pk == IF peek = "t" THEN "none" ELSE peek IN`,
        `         pk == peek IN`,
      ),
  },
  {
    document,
    name: "Keep the peek when the Chats tab closes",
    expectedRules: ["PeekOnChats"],
    mutate: (spec) =>
      spec.replace(
        `       /\\ peek' = IF k = "chats" THEN "none" ELSE peek\n`,
        `       /\\ peek' = peek\n`,
      ),
  },
]
