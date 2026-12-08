function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique swarm-delivery text was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const edits = (spec, pairs) =>
  pairs.reduce((text, [before, after]) => replaceExactlyOnce(text, before, after), spec)

export const probes = [
  {
    document: "gateway-swarm-delivery",
    name: "A thread takes its newest message first",
    expectedRules: ["FifoPerPair"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "Pick(t) == 1", "Pick(t) == Len(queue[t])"),
  },
  {
    document: "gateway-swarm-delivery",
    name: "A passive note is queued like a message",
    expectedRules: ["PassiveNeverStartsATurn"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, '  /\\ IF k = "passive"', "  /\\ IF FALSE"),
  },
  {
    document: "gateway-swarm-delivery",
    name: "A restart drops queued messages",
    expectedRules: ["NoLostMessage"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "     /\\ queue' = [t \\in Threads |-> queue[t] \\o",
        "     /\\ queue' = [t \\in Threads |-> <<>> \\o",
      ),
  },
  {
    document: "gateway-swarm-delivery",
    name: "The report outbox writes a report twice",
    expectedRules: ["AtMostOneLiveDelivery"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, '  /\\ owed[i] /\\ rep[i] = "none"\n', "  /\\ owed[i]\n"),
  },
  {
    document: "gateway-swarm-delivery",
    name: "An idle thread is not woken after a restart",
    expectedRules: ["NoDeadEnd"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '  /\\ turn[t] \\in {"idle", "closed"} /\\ ~continued[t] /\\ queue[t] # <<>>',
        '  /\\ turn[t] \\in {"idle", "closed"} /\\ ~continued[t] /\\ queue[t] # <<>> /\\ ~restarted',
      ),
  },
  {
    document: "gateway-swarm-delivery",
    name: "A turn an agent started sends",
    expectedRules: ["OnlyOwnerTurnsSend"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '  /\\ turn[f] = "running" /\\ init[f] = "owner"\n',
        '  /\\ turn[f] = "running"\n',
      ),
  },
  {
    document: "gateway-swarm-delivery",
    name: "A subscribe call keeps its claim after its turn ends",
    expectedRules: ["ClaimedOnlyByAWaitingCall"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "  /\\ awaiting' = Release(t)\n  /\\ UNCHANGED <<stops, init, queue,",
        "  /\\ awaiting' = awaiting\n  /\\ UNCHANGED <<stops, init, queue,",
      ),
  },
  {
    document: "gateway-swarm-delivery",
    name: "Stop drops the report delivery it cancelled",
    expectedRules: ["NoLostReport"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "          /\\ queue' = Requeue(repTurn[t])\n",
        "          /\\ UNCHANGED queue\n",
      ),
  },
]
