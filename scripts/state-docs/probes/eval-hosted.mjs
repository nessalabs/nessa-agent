function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique eval-hosted text was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const edits = (spec, pairs) =>
  pairs.reduce((text, [before, after]) => replaceExactlyOnce(text, before, after), spec)

export const probes = [
  {
    document: "tooling-eval-hosted",
    name: "Gateway starts before the identity provider is up",
    expectedRules: ["GatewayNeedsIdp"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "starting"\n  /\\ idp = "up"\n  /\\ gateway = "down"\n',
        '/\\ phase = "preparing"\n  /\\ gateway = "down"\n',
      ),
  },
  {
    document: "tooling-eval-hosted",
    name: "Identity provider closes while the gateway is still up",
    expectedRules: ["GatewayNeedsIdp"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "ending"\n  /\\ windows = {}\n  /\\ gateway = "down"\n  /\\ idp = "up"\n',
        '/\\ phase = "ending"\n  /\\ windows = {}\n  /\\ idp = "up"\n',
      ),
  },
  {
    document: "tooling-eval-hosted",
    name: "A hosted person is issued before directory sync",
    expectedRules: ["IssuedSyncedInDirectory"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "provisioning"\n  /\\ p \\in synced\n  /\\ p \\notin issued\n',
        '/\\ phase = "provisioning"\n  /\\ p \\notin issued\n',
      ),
  },
  {
    document: "tooling-eval-hosted",
    name: "A check starts before every person is issued",
    expectedRules: ["CheckOnlyOnceProvisioned"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "provisioning"\n  /\\ issued = P\n  /\\ phase\' = "checking"\n',
        '/\\ phase = "provisioning"\n  /\\ phase\' = "checking"\n',
      ),
  },
  {
    document: "tooling-eval-hosted",
    name: "A window opens for a person who was not issued",
    expectedRules: ["WindowOpensOnlyForIssued"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "checking"\n  /\\ gateway = "up"\n  /\\ p \\in issued\n  /\\ p \\notin windows\n',
        '/\\ phase = "provisioning"\n  /\\ p \\notin windows\n',
      ),
  },
  {
    document: "tooling-eval-hosted",
    name: "The gateway stops while a window is still open",
    expectedRules: ["WindowsCloseBeforeGateway"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "ending"\n  /\\ windows = {}\n  /\\ gateway = "up"\n',
        '/\\ phase = "ending"\n  /\\ gateway = "up"\n',
      ),
  },
  {
    document: "tooling-eval-hosted",
    name: "The world finishes while the identity provider is still up",
    expectedRules: ["NothingLeftUpAtDone"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        '/\\ phase = "ending"\n  /\\ windows = {}\n  /\\ gateway = "down"\n  /\\ idp = "down"\n  /\\ phase\' = "done"\n',
        '/\\ phase = "ending"\n  /\\ windows = {}\n  /\\ gateway = "down"\n  /\\ phase\' = "done"\n',
      ),
  },
  {
    document: "tooling-eval-hosted",
    name: "A world that is ending never finishes",
    expectedRules: ["NoDeadEnd"],
    mutate: (spec) =>
      edits(spec, [
        ["  \\/ Finish\n", ""],
        ["  /\\ WF_vars(Finish)\n", ""],
      ]),
  },
]
