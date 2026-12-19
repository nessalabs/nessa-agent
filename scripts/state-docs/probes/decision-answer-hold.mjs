const document = "desktop-workspace-decision-answer-hold"

export const probes = [
  {
    document,
    name: "Release a held answer without checking the list still asks it",
    expectedRules: ["NoStaleRelease"],
    mutate: (spec) => spec.replace("/\\ IF list # heldFor\n", "/\\ IF FALSE\n"),
  },
  {
    document,
    name: "Leave the hold's timer running after Undo",
    expectedRules: ["NoSendAfterUndo"],
    mutate: (spec) =>
      spec.replace(
        "/\\ undone' = undone \\cup {hold}\n  /\\ timer' = FALSE",
        "/\\ undone' = undone \\cup {hold}\n  /\\ timer' = timer",
      ),
  },
  {
    document,
    name: "Let the gateway take an answer for any waiting ask",
    expectedRules: ["AnsweredOwnAsk", "NoteGoesToItsAsk"],
    mutate: (spec) => spec.replace("/\\ IF gw # 0 /\\ gw = m[2]", "/\\ IF gw # 0"),
  },
  {
    document,
    name: "Hold a note for the ask on screen instead of the one it was typed for",
    expectedRules: ["NoteGoesToItsAsk"],
    mutate: (spec) =>
      spec.replace("heldFor' = typed /\\ hold'", "heldFor' = list /\\ hold'"),
  },
]
