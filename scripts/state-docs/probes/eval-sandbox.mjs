function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique eval-sandbox text was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const edits = (spec, pairs) =>
  pairs.reduce((text, [before, after]) => replaceExactlyOnce(text, before, after), spec)

export const probes = [
  {
    document: "tooling-eval-sandbox",
    name: "Gateway starts before the host forward bridge is up",
    expectedRules: ["GatewayNeedsBridge"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "starting"\n  /\\ bridge = "up"\n  /\\ gateway = "down"\n',
        '/\\ phase = "preparing"\n  /\\ gateway = "down"\n',
      ),
  },
  {
    document: "tooling-eval-sandbox",
    name: "Bridge closes while sandbox runners are still running",
    expectedRules: ["RunnersNeedBridge", "BridgeClosesLast"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "ending"\n  /\\ gateway = "down"\n  /\\ runners = {}\n  /\\ bridge = "up"\n',
        '/\\ phase = "ending"\n  /\\ gateway = "down"\n  /\\ bridge = "up"\n',
      ),
  },
  {
    document: "tooling-eval-sandbox",
    name: "Check starts before the sandbox gateway is up",
    expectedRules: ["CheckOnlyWhenReady"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ gateway\' = "up"\n  /\\ phase\' = "checking"\n',
        '/\\ gateway\' = "down"\n  /\\ phase\' = "checking"\n',
      ),
  },
  {
    document: "tooling-eval-sandbox",
    name: "The world finishes while the forward bridge is still up",
    expectedRules: ["NothingLeftUpAtDone"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "ending"\n  /\\ gateway = "down"\n  /\\ runners = {}\n  /\\ bridge = "down"\n  /\\ phase\' = "done"\n',
        '/\\ phase = "ending"\n  /\\ gateway = "down"\n  /\\ runners = {}\n  /\\ phase\' = "done"\n',
      ),
  },
  {
    document: "tooling-eval-sandbox",
    name: "A sandbox world that is ending never finishes",
    expectedRules: ["NoDeadEnd"],
    mutate: (spec) =>
      edits(spec, [
        ["  \\/ Finish\n", ""],
        ["  /\\ WF_vars(Finish)\n", ""],
      ]),
  },
]
