const view = "desktop-workspace-artifact-view"

export const probes = [
  {
    document: view,
    name: "Order what arrives by version number, not by the artifact's change number",
    expectedRules: ["OldAnswerNeverOverwrites"],
    mutate: (spec) =>
      spec.replace(
        "Newer(m) == m.s.seq > shown.seq",
        "Newer(m) == m.s.ver >= shown.ver /\\ ~shown.gone",
      ),
  },
  {
    document: view,
    name: "Show the unpublish as an empty view, so a late read answer shows the artifact again",
    expectedRules: ["NeverShowsOlderVersion"],
    mutate: (spec) =>
      spec.replace(
        "          THEN /\\ shown' = m.s\n",
        "          THEN /\\ shown' = IF m.s.gone THEN Nothing ELSE m.s\n",
      ),
  },
  {
    document: view,
    name: "Show the version the draft owner reports as soon as it reports it",
    expectedRules: ["NeverShowsOlderVersion"],
    mutate: (spec) =>
      spec.replace("Newer(m) == m.s.seq > shown.seq", 'Newer(m) == m.from = "draft" \\/ m.s.seq > shown.seq'),
  },
  {
    document: view,
    name: "Apply a read answer as it arrives, comparing only the stream's news",
    expectedRules: ["OldAnswerNeverOverwrites"],
    mutate: (spec) =>
      spec.replace("Newer(m) == m.s.seq > shown.seq", 'Newer(m) == m.from = "read" \\/ m.s.seq > shown.seq'),
  },
]
