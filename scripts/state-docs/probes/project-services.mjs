function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique project-services action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const document = "gateway-project-services"

export const probes = [
  {
    document,
    name: "A report of an older run ends the one that runs",
    expectedRules: ["OverIsOver"],
    mutate: (spec) => replaceExactlyOnce(spec, "IF r = run\n", "IF TRUE\n"),
  },
  {
    document,
    name: "The next gateway starts what it should take back",
    expectedRules: ["OverIsOver"],
    mutate: (spec) => replaceExactlyOnce(spec, "IF run \\in alive\n", "IF FALSE\n"),
  },
  {
    document,
    name: "The next gateway goes by what it read before it had the program",
    expectedRules: ["StopIsKept"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "THEN held' = run /\\ known' = saved /\\ UNCHANGED <<saved, ended>>",
        "THEN held' = run /\\ saved' = known /\\ UNCHANGED <<known, ended>>",
      ),
  },
  {
    document,
    name: "A stop is saved over what the old gateway saved meanwhile",
    expectedRules: ["EndedStaysEnded"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "/\\ IF IsOver(saved)\n              THEN known' = saved",
        "/\\ IF FALSE\n              THEN known' = saved",
      ),
  },
  {
    document,
    name: "The old gateway writes an end late over the next run",
    expectedRules: ["OverIsOver"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "IF owes = run /\\ ~IsOver(saved) THEN", "IF TRUE THEN"),
  },
  {
    document,
    name: "A stop is answered before its end is written down",
    expectedRules: ["StoppedIsWritten"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'run \\in asked /\\ known = "Over" /\\ saved = "Over"',
        'run \\in asked /\\ known = "Over"',
      ),
  },
  {
    document,
    name: "A service starts while its last program still runs",
    expectedRules: ["OneProgram"],
    mutate: (spec) => replaceExactlyOnce(spec, "IsOver(known) /\\ run < 2", "run < 2"),
  },
  {
    document,
    name: "A chat goes while its service still runs",
    expectedRules: ["NoneAfterTheChat"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'chat = "Deleting" /\\ IsOver(known) /\\ IsOver(saved)',
        'chat = "Deleting"',
      ),
  },
]
