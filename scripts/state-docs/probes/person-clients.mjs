function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique person-clients text was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

export const probes = [
  {
    document: "tooling-person-clients",
    name: "A connect that lands after a gateway exit is handed out",
    expectedRules: ["NoStaleHandout"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'IF phase = "running" /\\ conn[i].inc = inc',
        'IF phase = "running"',
      ),
  },
  {
    document: "tooling-person-clients",
    name: "A gateway exit leaves the old clients open",
    expectedRules: ["OldClientsClosed"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ inc\' = inc + 1\n  /\\ conn\' = [i \\in Ids |-> IF conn[i].st = "open" THEN [conn[i] EXCEPT !.st = "closed"] ELSE conn[i]]',
        "/\\ inc' = inc + 1\n  /\\ UNCHANGED conn",
      ),
  },
  {
    document: "tooling-person-clients",
    name: "A second ask starts a second connect",
    expectedRules: ["OneClientPerPerson"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "running"\n  /\\ ~Current(p)\n',
        '/\\ phase = "running"\n',
      ),
  },
  {
    document: "tooling-person-clients",
    name: "A connect that lands during the stop is kept",
    expectedRules: ["OpenOnlyWhileRunning"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'IF phase = "running" /\\ conn[i].inc = inc',
        "IF conn[i].inc = inc",
      ),
  },
  {
    document: "tooling-person-clients",
    name: "The stop leaves the open clients open",
    expectedRules: ["OpenOnlyWhileRunning"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase\' = "stopping"\n  /\\ conn\' = [i \\in Ids |-> IF conn[i].st = "open" THEN [conn[i] EXCEPT !.st = "closed"] ELSE conn[i]]',
        '/\\ phase\' = "stopping"\n  /\\ UNCHANGED conn',
      ),
  },
  {
    document: "tooling-person-clients",
    name: "The stop finishes with a connect in flight",
    expectedRules: ["NothingOpenAtDone"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "stopping"\n  /\\ \\A i \\in Ids : ~Live(i)\n',
        '/\\ phase = "stopping"\n  /\\ \\A i \\in Ids : conn[i].st # "open"\n',
      ),
  },
]
