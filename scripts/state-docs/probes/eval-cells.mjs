function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique eval-cells text was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const edits = (spec, pairs) =>
  pairs.reduce((text, [before, after]) => replaceExactlyOnce(text, before, after), spec)

export const probes = [
  {
    document: "tooling-eval-cells",
    name: "Stopping the cell leaves forked tenant gateways running",
    expectedRules: ["GatewaysNeedCell"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "ending"\n  /\\ cell = "up"\n  /\\ cell\' = "down"\n  /\\ gateways\' = {}\n',
        '/\\ phase = "ending"\n  /\\ cell = "up"\n  /\\ cell\' = "down"\n  /\\ gateways\' = gateways\n',
      ),
  },
  {
    document: "tooling-eval-cells",
    name: "Check starts before the cell is up",
    expectedRules: ["CheckOnlyWhenCellUp"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "starting"\n  /\\ cell = "down"\n  /\\ cell\' = "up"\n  /\\ phase\' = "checking"\n',
        '/\\ phase = "starting"\n  /\\ cell = "down"\n  /\\ cell\' = "down"\n  /\\ phase\' = "checking"\n',
      ),
  },
  {
    document: "tooling-eval-cells",
    name: "A tenant gateway spawns without a serving tenancy row",
    expectedRules: ["SpawnRequiresServingTenancy"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "checking"\n  /\\ cell = "up"\n  /\\ tenancy[d] = "serving"\n  /\\ d \\notin gateways\n',
        '/\\ phase = "checking"\n  /\\ cell = "up"\n  /\\ d \\notin gateways\n',
      ),
  },
  {
    document: "tooling-eval-cells",
    name: "The world finishes while the cell is still up",
    expectedRules: ["NothingLeftUpAtDone"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "ending"\n  /\\ cell = "down"\n  /\\ gateways = {}\n  /\\ phase\' = "done"\n',
        '/\\ phase = "ending"\n  /\\ gateways = {}\n  /\\ phase\' = "done"\n',
      ),
  },
  {
    document: "tooling-eval-cells",
    name: "A world that is ending never finishes",
    expectedRules: ["NoDeadEnd"],
    mutate: (spec) =>
      edits(spec, [
        ["  \\/ Finish\n", ""],
        ["  /\\ WF_vars(Finish)\n", ""],
      ]),
  },
]
