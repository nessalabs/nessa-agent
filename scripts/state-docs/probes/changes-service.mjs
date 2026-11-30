const listing = "gateway-change-listing"

export const probes = [
  {
    document: listing,
    name: "Join the listing already running when the guide takes the lock",
    expectedRules: ["NeverOlderThanArrival"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ req\' = [req EXCEPT ![r].state = "waiting"]\n',
        '  /\\ req\' = [req EXCEPT ![r].state = IF run.active THEN "joined" ELSE "waiting", ![r].seq = run.seq]\n',
      ),
  },
  {
    document: listing,
    name: "End a listing without answering the read that joined it",
    expectedRules: ["NoOrphanJoined"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ reader\' = IF reader = "joined" THEN "idle" ELSE reader\n',
        "  /\\ reader' = reader\n",
      ),
  },
  {
    document: listing,
    name: "Check and store guides without the root's guide lock",
    expectedRules: ["StoredNeverRegresses"],
    mutate: (spec) =>
      spec
        .replace(
          '/\\ req[r].state = "locking" /\\ lock = None\n  /\\ lock\' = r',
          '/\\ req[r].state = "locking"\n  /\\ lock\' = None',
        )
        .replace(
          '/\\ req[r].state = "checked" /\\ lock = r',
          '/\\ req[r].state = "checked"',
        )
        .replace("\\/ Edit \\/ Read \\/ Start", "\\/ Edit \\/ Start"),
  },
]
