const page = "gateway-attachments-publish-a-file-to-outputs"

export const probes = [
  {
    document: page,
    name: "Record when any lease is live, not the call's own",
    expectedRules: ["RecordedUnderItsLease"],
    mutate: (spec) =>
      spec.replace(
        "Recordable(c) == lease.live /\\ lease.id = call[c].lease",
        "Recordable(c) == lease.live",
      ),
  },
  {
    document: page,
    name: "Keep the bytes when the record is refused",
    expectedRules: ["HeldOnlyIfRecorded"],
    mutate: (spec) =>
      spec.replace(
        "     ELSE /\\ holds' = holds \\ {c}\n          /\\ UNCHANGED <<records, bad>>",
        "     ELSE /\\ UNCHANGED <<records, bad, holds>>",
      ),
  },
  {
    document: page,
    name: "Let two calls read and record at once",
    expectedRules: ["ShowsNewestRead"],
    mutate: (spec) =>
      spec.replace(
        '/\\ call[c].st = "admitted" /\\ slot = None',
        '/\\ call[c].st = "admitted"',
      ),
  },
]
