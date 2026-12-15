function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique swarm-access text was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const edits = (spec, pairs) =>
  pairs.reduce((text, [before, after]) => replaceExactlyOnce(text, before, after), spec)

export const probes = [
  {
    document: "gateway-swarm-access",
    name: "A child outside a channel copies its parent's access",
    expectedRules: ["SpawnNeverRaises"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "ChildMode(p, w) == IF w # Unasked THEN w ELSE IF chan[p] THEN mode[p] ELSE Ask",
        "ChildMode(p, w) == IF w # Unasked THEN w ELSE mode[p]",
      ),
  },
  {
    document: "gateway-swarm-access",
    name: "A child takes an asked access above its parent's",
    expectedRules: ["SpawnNeverRaises"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "  /\\ (w = Unasked \\/ w <= mode[p])\n", ""),
  },
  {
    document: "gateway-swarm-access",
    name: "A turn an agent started uses the thread tools",
    expectedRules: [
      "SpawnNeedsAnOwnerTurnBelowTheLimit",
      "SendNeedsAnOwnerTurnOfTheSameOwner",
    ],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'CanUseThreadTools(p) == turn[p] = "running" /\\ init[p] = "owner"',
        'CanUseThreadTools(p) == turn[p] = "running"',
      ),
  },
  {
    document: "gateway-swarm-access",
    name: "create_thread ignores the thread limit",
    expectedRules: ["SpawnNeedsAnOwnerTurnBelowTheLimit"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "  /\\ (Limit = 0 \\/ AtWork(p) < Limit)\n",
        "  /\\ TRUE\n",
      ),
  },
  {
    document: "gateway-swarm-access",
    name: "create_thread is refused below the limit",
    expectedRules: ["RefusedOnlyAtTheLimit"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "  /\\ CanUseThreadTools(p) /\\ Limit > 0 /\\ AtWork(p) >= Limit\n",
        "  /\\ CanUseThreadTools(p) /\\ Limit > 0\n",
      ),
  },
  {
    document: "gateway-swarm-access",
    name: "An allow is taken for a review other than the open one",
    expectedRules: ["ReviewedCallsMatchTheirReview"],
    mutate: (spec) => replaceExactlyOnce(spec, "  /\\ review[t] = e\n", "  /\\ TRUE\n"),
  },
  {
    document: "gateway-swarm-access",
    name: "Stop leaves the turn running",
    expectedRules: ["NoCallOnAStoppedTurn"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '     /\\ turn\' = [x \\in Threads |-> IF x \\in hit THEN "idle" ELSE turn[x]]',
        "     /\\ turn' = turn",
      ),
  },
  {
    document: "gateway-swarm-access",
    name: "Parent stop stops only the parent",
    expectedRules: ["ParentStopReachesBusyChildren"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "         hit == (IF turn[t] \\in Busy THEN {t} ELSE {}) \\cup want IN",
        "         hit == (IF turn[t] \\in Busy THEN {t} ELSE want) IN",
      ),
  },
  {
    document: "gateway-swarm-access",
    name: "request_access raises the chat itself",
    expectedRules: ["AccessIsWhatItsOwnerCommitted"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "AgentRequestAccess(t) ==\n  /\\ CanUseThreadTools(t) /\\ mode[t] < Full\n  /\\ UNCHANGED vars",
        "AgentRequestAccess(t) ==\n  /\\ CanUseThreadTools(t) /\\ mode[t] < Full\n  /\\ mode' = [mode EXCEPT ![t] = Full]\n  /\\ UNCHANGED <<exists, owner, parent, chan, ownerMode, pending, turn, epoch, init, src, fresh, review, answered, flip, stoppedEp, captured, continued, refusedAt, closing, asked>>",
      ),
  },
  {
    document: "gateway-swarm-access",
    name: "Restart applies a mode change but forgets who committed it",
    expectedRules: ["AccessIsWhatItsOwnerCommitted"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "     /\\ ownerMode' = [t \\in Threads |-> IF t \\in applied THEN pending[t] ELSE ownerMode[t]]",
        "     /\\ ownerMode' = ownerMode",
      ),
  },
  {
    document: "gateway-swarm-access",
    name: "An agent messages another person's thread",
    expectedRules: ["SendNeedsAnOwnerTurnOfTheSameOwner"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "  /\\ p # c /\\ CanUseThreadTools(p) /\\ owner[c] = owner[p]",
        "  /\\ p # c /\\ CanUseThreadTools(p)",
      ),
  },
  {
    document: "gateway-swarm-access",
    name: "close_thread closes a thread the caller did not make",
    expectedRules: ["CloseOnlyWhatItCreated"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "  /\\ parent[target] = closer\n", "  /\\ TRUE\n"),
  },
]
