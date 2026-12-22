const outputs = "gateway-attachments-publish-a-file-to-outputs"
const again = "gateway-attachments-publish-the-same-file-again"

export const probes = [
  {
    document: outputs,
    name: "Record when any lease is live, not the call's own",
    expectedRules: ["RecordedUnderItsLease"],
    mutate: (spec) =>
      spec.replace(
        "Recordable(c) == lease.live /\\ lease.id = call[c].lease",
        "Recordable(c) == lease.live",
      ),
  },
  {
    document: outputs,
    name: "Let two calls read and record at once",
    expectedRules: ["ShowsNewestRead"],
    mutate: (spec) =>
      spec.replace(
        '/\\ call[c].st = "admitted" /\\ slot = None',
        '/\\ call[c].st = "admitted"',
      ),
  },
  {
    document: again,
    name: "Treat the same bytes as recorded when any earlier record has them",
    expectedRules: ["ShowsLastAnswered"],
    mutate: (spec) =>
      spec.replace(
        "Same(c) == records # <<>> /\\ Newest.v = call[c].v /\\ Newest.lease = call[c].lease",
        "Same(c) == \\E i \\in 1..Len(records): records[i].v = call[c].v /\\ records[i].lease = call[c].lease",
      ),
  },
]
