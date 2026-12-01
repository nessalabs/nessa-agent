export const probes = [
  {
    document: "gateway-harness-agent-choice",
    name: "Mark the session ready when Kiro does not offer the recorded agent",
    expectedRules: ["NeverRunsUnchosen", "RecordFollowsKiro"],
    mutate: (spec) =>
      spec.replace(
        '                  ELSE session\' = "refused"',
        '                  ELSE session\' = "ready"',
      ),
  },
  {
    document: "gateway-harness-agent-choice",
    name: "Accept any offered mode update once the session is ready",
    expectedRules: ["NeverRunsUnchosen"],
    mutate: (spec) =>
      spec.replace(
        'IF session = "ready" THEN m \\in {recordPick, pending} ELSE m \\in reported',
        "m \\in reported",
      ),
  },
  {
    document: "gateway-harness-agent-choice",
    name: "Keep a draft pick the refreshed list no longer offers",
    expectedRules: ["DraftOffered"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ draftPick' = IF draftPick \\in o THEN draftPick ELSE None",
        "    /\\ draftPick' = draftPick",
      ),
  },
  {
    document: "gateway-harness-agent-choice",
    name: "Keep the Kiro pick when the draft moves to another agent",
    expectedRules: ["DraftOffered"],
    mutate: (spec) =>
      spec.replace(
        '    /\\ draftPick\' = IF a = "kiro" THEN draftPick ELSE None',
        "    /\\ draftPick' = draftPick",
      ),
  },
  {
    document: "gateway-harness-agent-choice",
    name: "Record no Kiro agent when none was picked",
    expectedRules: ["KiroAlwaysNamed"],
    mutate: (spec) =>
      spec.replace("IF draftPick = None THEN Default ELSE draftPick", "draftPick"),
  },
  {
    document: "gateway-harness-agent-choice",
    name: "Record a mid-chat change Kiro acknowledged without moving the session onto it",
    expectedRules: ["NeverRunsUnchosen"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ recordPick' = pending\n    /\\ current' = pending\n",
        "    /\\ recordPick' = pending\n    /\\ current' = current\n",
      ),
  },
]
