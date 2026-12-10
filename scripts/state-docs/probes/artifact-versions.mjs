const versions = "gateway-artifact-versions"

export const probes = [
  {
    document: versions,
    name: "Number the next version from every record of the name, deleted artifacts included",
    expectedRules: ["VersionsDense"],
    mutate: (spec) =>
      spec.replace(
        'Append == [kind |-> "append", id |-> art, ver |-> Newest(art) + 1]',
        'Append == [kind |-> "append", id |-> art, ver |-> Cardinality(log) + 1]',
      ),
  },
  {
    document: versions,
    name: "Decide a retried patch again instead of answering its receipt",
    expectedRules: ["RetryNoDuplicate"],
    mutate: (spec) =>
      spec.replace(
        'known == receipt[r].kind # "none"',
        'known == r \\notin Ed /\\ receipt[r].kind # "none"',
      ),
  },
  {
    document: versions,
    name: "Look up the receipt after the stale check",
    expectedRules: ["RetryAnswersFirst"],
    mutate: (spec) =>
      spec.replace(
        "o == IF known THEN receipt[r] ELSE Decide(r)",
        'o == IF known /\\ Decide(r).kind \\notin {"stale_version", "artifact_not_found"} THEN receipt[r] ELSE Decide(r)',
      ),
  },
  {
    document: versions,
    name: "Delete the receipts with the artifact",
    expectedRules: ["RetryAnswersFirst"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ art' = 0 /\\ deletes' = deletes + 1\n  /\\ UNCHANGED <<nextId, log, others, req, receipt, answers>>",
        "  /\\ art' = 0 /\\ deletes' = deletes + 1\n  /\\ receipt' = [r \\in Reqs |-> NoOut]\n  /\\ UNCHANGED <<nextId, log, others, req, answers>>",
      ),
  },
  {
    document: versions,
    name: "Mint the next id from the artifacts listed now",
    expectedRules: ["IdNeverReused"],
    mutate: (spec) =>
      spec.replace(
        'Caps([kind |-> "mint", id |-> nextId, ver |-> 1])',
        'Caps([kind |-> "mint", id |-> 1, ver |-> 1])',
      ),
  },
  {
    document: versions,
    name: "Count only the artifact's own versions against the chat's record cap",
    expectedRules: ["ChatCapHolds"],
    mutate: (spec) =>
      spec.replace(
        'Caps(ok) == IF Newest(art) + others >= ChatCap THEN Out("outputs_full") ELSE ok',
        'Caps(ok) == IF Newest(art) >= ChatCap THEN Out("outputs_full") ELSE ok',
      ),
  },
]
