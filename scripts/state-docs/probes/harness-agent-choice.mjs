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
    name: "Trust the set_mode acknowledgement over what Kiro reported since the request",
    expectedRules: ["NeverRunsUnchosen"],
    mutate: (spec) =>
      spec.replace(
        "HeardSince(target) == seen \\in {None, target}",
        "HeardSince(target) == TRUE",
      ),
  },
  {
    document: "gateway-harness-agent-choice",
    name: "Keep a settled session ready when Kiro moves it to another agent",
    expectedRules: ["NeverRunsUnchosen"],
    mutate: (spec) =>
      spec.replace("          ELSE IF m = recordPick", "          ELSE IF TRUE"),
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
    name: "Record a mid-chat change before Kiro has applied it",
    expectedRules: ["NeverRunsUnchosen"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ pending # None\n    /\\ applied\n    /\\ IF HeardSince(pending)",
        "    /\\ pending # None\n    /\\ IF HeardSince(pending)",
      ),
  },
]
