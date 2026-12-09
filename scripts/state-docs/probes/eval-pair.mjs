function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique eval-pair text was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const edits = (spec, pairs) =>
  pairs.reduce((text, [before, after]) => replaceExactlyOnce(text, before, after), spec)

export const probes = [
  {
    document: "tooling-eval-pair",
    name: "A cut leader keeps the lead",
    expectedRules: ["PartitionDropsTheLead", "LeaderSeesTheStore"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ role\' = [role EXCEPT ![r] = IF role[r] = "leader" THEN "standby" ELSE role[r]]\n',
        "/\\ role' = role\n",
      ),
  },
  {
    document: "tooling-eval-pair",
    name: "Two replicas can lead",
    expectedRules: ["OneLeader"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "starting"\n  /\\ up[r]\n  /\\ link[r] = "open"\n  /\\ role[r] = "standby"\n  /\\ Leaders = {}\n',
        '/\\ phase = "starting"\n  /\\ up[r]\n  /\\ link[r] = "open"\n  /\\ role[r] = "standby"\n',
      ),
  },
  {
    document: "tooling-eval-pair",
    name: "A check starts on one replica",
    expectedRules: ["CheckOnlyOnAWholePair"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ \\A r \\in R : up[r]\n  /\\ Cardinality(Leaders) = 1\n  /\\ phase\' = "checking"\n',
        '/\\ phase\' = "checking"\n',
      ),
  },
  {
    document: "tooling-eval-pair",
    name: "A death during start is a crash",
    expectedRules: ["StartDeathIsCouldNotStart"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ verdict\' = "couldNotStart"\n  /\\ UNCHANGED <<link, crashed, deposed>>\n',
        "/\\ verdict' = \"fail\"\n  /\\ crashed' = TRUE\n  /\\ UNCHANGED <<link, deposed>>\n",
      ),
  },
  {
    document: "tooling-eval-pair",
    name: "A deposed replica's stop is a crash",
    expectedRules: ["DeposedStopIsPlanned"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "/\\ crashed' = (crashed \\/ r \\notin starved)\n",
        "/\\ crashed' = TRUE\n",
      ),
  },
  {
    document: "tooling-eval-pair",
    name: "An unplanned crash still passes",
    expectedRules: ["UnplannedCrashFails"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ verdict\' = IF crashed THEN "fail" ELSE IF verdict = "none" THEN "pass" ELSE verdict\n',
        '/\\ verdict\' = IF verdict = "none" THEN "pass" ELSE verdict\n',
      ),
  },
  {
    document: "tooling-eval-pair",
    name: "A world that has stopped starting never finishes",
    expectedRules: ["NoDeadEnd"],
    mutate: (spec) =>
      edits(spec, [
        ["  \\/ Finish\n", ""],
        ["  /\\ WF_vars(Finish)\n", ""],
      ]),
  },
  {
    document: "tooling-eval-pair",
    name: "A paused replica is not starved of its lease",
    expectedRules: ["DeposedStopIsPlanned"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "/\\ starved' = starved \\cup {r}\n  /\\ UNCHANGED <<phase, up, link, crashed, deposed, verdict>>\n",
        "/\\ UNCHANGED <<phase, up, link, crashed, deposed, verdict, starved>>\n",
      ),
  },
  {
    document: "tooling-eval-pair",
    name: "A paused replica takes the lead",
    expectedRules: ["PausedNeverLeads"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ up[r]\n  /\\ ~paused[r]\n  /\\ link[r] = "open"\n  /\\ role[r] = "standby"\n',
        '/\\ up[r]\n  /\\ link[r] = "open"\n  /\\ role[r] = "standby"\n',
      ),
  },
  {
    document: "tooling-eval-pair",
    name: "A world ends with a replica still paused",
    expectedRules: ["NothingLeftPaused"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "/\\ paused' = [paused EXCEPT ![r] = FALSE]\n  /\\ UNCHANGED <<phase, link, crashed, deposed, verdict, stalled, starved>>\n",
        "/\\ UNCHANGED <<phase, link, crashed, deposed, verdict, paused, stalled, starved>>\n",
      ),
  },
  {
    document: "tooling-eval-pair",
    name: "A paused leader keeps the lead",
    expectedRules: ["PausedNeverLeads"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ role\' = [role EXCEPT ![r] = IF @ = "leader" THEN "standby" ELSE @]\n',
        "/\\ role' = role\n",
      ),
  },
]
