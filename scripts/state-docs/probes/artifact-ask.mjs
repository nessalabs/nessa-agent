const ask = "gateway-artifact-ask"

export const probes = [
  {
    document: ask,
    name: "Render the artifact once when the person sends, and give that copy to every delivery",
    expectedRules: ["RenderedWhenGiven"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ shown' = Render\n",
        "  /\\ shown' = IF deliveries = 0 THEN Render ELSE shown\n",
      ),
  },
  {
    document: ask,
    name: "Name the newest version in place of the version the person asked about",
    expectedRules: ["AskedVersionShown"],
    mutate: (spec) =>
      spec.replace(
        "Render == [asked |-> asked,",
        "Render == [asked |-> IF listed THEN newest ELSE asked,",
      ),
  },
  {
    document: ask,
    name: "Read every page at the newest version, ignoring the version the agent names",
    expectedRules: ["PagesOneVersion"],
    mutate: (spec) =>
      spec.replace(
        "PageOf(named) == IF named > 0 THEN named ELSE newest",
        "PageOf(named) == newest",
      ),
  },
  {
    document: ask,
    name: "Let the agent reply after the artifact was removed",
    expectedRules: ["RepliesAreTheAgents"],
    mutate: (spec) =>
      spec.replace(
        'Reply ==\n  /\\ turn = "running" /\\ listed\n',
        'Reply ==\n  /\\ turn = "running"\n',
      ),
  },
  {
    document: ask,
    name: "Let the agent reply after its turn ended",
    expectedRules: ["RepliesAreTheAgents"],
    mutate: (spec) =>
      spec.replace(
        'Reply ==\n  /\\ turn = "running" /\\ listed\n',
        'Reply ==\n  /\\ turn \\in {"running", "ended"} /\\ listed\n',
      ),
  },
  {
    document: ask,
    name: "Record the agent's reply as the person's",
    expectedRules: ["RepliesAreTheAgents"],
    mutate: (spec) =>
      spec.replace(
        '[author |-> "agent", for |-> "person"',
        '[author |-> "person", for |-> "person"',
      ),
  },
]
