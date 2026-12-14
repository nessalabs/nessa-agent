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
        "  /\\ d \\in 1..deliveries /\\ listed /\\ Admit(d)\n  /\\ Cardinality(replies) < 2\n",
        "  /\\ d \\in 1..deliveries /\\ lease = d\n  /\\ Cardinality(replies) < 2\n",
      ),
  },
  {
    document: ask,
    name: "Let the agent reply after its turn ended",
    expectedRules: ["RepliesAreTheAgents"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ d \\in 1..deliveries /\\ listed /\\ Admit(d)\n  /\\ Cardinality(replies) < 2\n",
        '  /\\ d \\in 1..deliveries /\\ listed /\\ thread = "present"\n  /\\ Cardinality(replies) < 2\n',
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
  {
    document: ask,
    name: "Write the agent's reply or caused edit after the store removed the thread",
    expectedRules: ["WritesFromLiveDelivery"],
    mutate: (spec) =>
      spec.replace(
        'Admit(d) == lease = d /\\ thread = "present"',
        "Admit(d) == lease = d",
      ),
  },
  {
    document: ask,
    name: "Accept a write from any delivery of the running turn, not only its current one",
    expectedRules: ["WritesFromLiveDelivery"],
    mutate: (spec) =>
      spec.replace(
        'Admit(d) == lease = d /\\ thread = "present"',
        'Admit(d) == lease # 0 /\\ thread = "present"',
      ),
  },
  {
    document: ask,
    name: "Keep the lease when the turn restarts",
    expectedRules: ["LeaseIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ read' = [st |-> \"none\", ver |-> 0]\n  /\\ lease' = 0\n",
        "  /\\ read' = [st |-> \"none\", ver |-> 0]\n  /\\ lease' = lease\n",
      ),
  },
  {
    document: ask,
    name: "Keep the lease after the turn ends",
    expectedRules: ["LeaseIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ turn' = \"ended\"\n  /\\ lease' = 0\n",
        "  /\\ turn' = \"ended\"\n  /\\ lease' = lease\n",
      ),
  },
]
