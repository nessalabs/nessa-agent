const view = "desktop-workspace-artifact-view"
const newer = 'Newer(m) == m.part = "gone" \\/ m.s.seq > PartSeq(m.part)'

export const probes = [
  {
    document: view,
    name: "Order a comments answer against the version part's number",
    expectedRules: ["EachPartKeepsItsOwnOrder"],
    mutate: (spec) =>
      spec.replace(
        'PartSeq(part) == IF part = "version" THEN shown.vseq ELSE shown.cseq',
        "PartSeq(part) == shown.vseq",
      ),
  },
  {
    document: view,
    name: "Keep one change number for both parts",
    expectedRules: ["EachPartKeepsItsOwnOrder"],
    mutate: (spec) =>
      spec.replace(
        'PartSeq(part) == IF part = "version" THEN shown.vseq ELSE shown.cseq',
        "PartSeq(part) == IF shown.vseq > shown.cseq THEN shown.vseq ELSE shown.cseq",
      ),
  },
  {
    document: view,
    name: "Apply a read answer as it arrives, comparing only the stream's news",
    expectedRules: ["OldAnswerNeverOverwrites"],
    mutate: (spec) => spec.replace(newer, "Newer(m) == TRUE"),
  },
  {
    document: view,
    name: "Order versions by version number, not by the artifact's change number",
    expectedRules: ["NeverShowsOlderVersion"],
    mutate: (spec) =>
      spec.replace(
        newer,
        'Newer(m) == m.part = "gone" \\/ (m.part = "version" /\\ m.s.ver >= shown.ver) \\/ (m.part = "comments")',
      ),
  },
  {
    document: view,
    name: "Let a late version answer apply after the view showed the artifact gone",
    expectedRules: ["NeverShowsOlderVersion"],
    mutate: (spec) =>
      spec.replace(
        "Applies(m) == ~shown.gone /\\ Newer(m)",
        'Applies(m) == (~shown.gone \\/ m.part = "version") /\\ Newer(m)',
      ),
  },
  {
    document: view,
    name: "Take an artifact that left one chat for deleted",
    expectedRules: ["GoneIsDeleted"],
    mutate: (spec) => spec.replace("TakenForGone == FALSE", "TakenForGone == TRUE"),
  },
]
