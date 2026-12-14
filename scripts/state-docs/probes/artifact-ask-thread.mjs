const thread = "gateway-artifact-ask-thread"

const writeGuard = '  /\\ lease = [i |-> i, a |-> a] /\\ thread = "present"\n'

export const probes = [
  {
    document: thread,
    name: "Write the agent's reply or caused edit after the store removed the thread",
    expectedRules: ["WritesFromLiveDelivery"],
    mutate: (spec) => spec.replace(writeGuard, "  /\\ lease = [i |-> i, a |-> a]\n"),
  },
  {
    document: thread,
    name: "Accept a write from any delivery of the running turn, not only its current one",
    expectedRules: ["WritesFromLiveDelivery"],
    mutate: (spec) =>
      spec.replace(writeGuard, '  /\\ lease.i = i /\\ thread = "present"\n'),
  },
  {
    document: thread,
    name: "Keep the lease when the turn restarts",
    expectedRules: ["LeaseIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ turns' = [turns EXCEPT ![i] = \"queued\"]\n  /\\ lease' = NoLease\n",
        "  /\\ turns' = [turns EXCEPT ![i] = \"queued\"]\n  /\\ lease' = lease\n",
      ),
  },
  {
    document: thread,
    name: "Keep the lease after the turn ends",
    expectedRules: ["LeaseIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        "/\\ lease' = IF lease.i = i THEN NoLease ELSE lease",
        "/\\ lease' = lease",
      ),
  },
  {
    document: thread,
    name: "Start any queued turn, not the oldest",
    expectedRules: ["OldestFirst"],
    mutate: (spec) =>
      spec.replace('  /\\ \\A j \\in 1..(i - 1) : turns[j] # "queued"\n', ""),
  },
]
