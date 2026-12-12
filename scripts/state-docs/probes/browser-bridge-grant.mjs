const document = "desktop-workspace-browser-bridge-grant"

function replaceOnce(spec, oldText, newText) {
  const count = spec.split(oldText).length - 1
  if (count !== 1) {
    throw new Error(
      `${document}: expected one match, found ${count} for ${JSON.stringify(oldText)}`,
    )
  }
  return spec.replace(oldText, newText)
}

function replaceAll(spec, pairs) {
  return pairs.reduce(
    (current, [oldText, newText]) => replaceOnce(current, oldText, newText),
    spec,
  )
}

function pinSite(spec) {
  return replaceAll(spec, [
    ["/\\ site \\in Sites /\\ by = None", "/\\ site = a /\\ by = None"],
    [
      "\\/ \\E k \\in Kinds, s \\in Sites : Ask(k, s)",
      "\\/ \\E k \\in Kinds : Ask(k, a)",
    ],
  ])
}

export const probes = [
  {
    document,
    name: "always-allow offered for actions",
    expectedRules: ["ActsAlwaysAsked"],
    mutate: (spec) =>
      pinSite(
        replaceOnce(
          spec,
          '  /\\ st = "review" /\\ kind = "read"\n',
          '  /\\ st = "review"\n',
        ),
      ),
  },
  {
    document,
    name: "Full access covers actions",
    expectedRules: ["ActsAlwaysAsked"],
    mutate: (spec) =>
      pinSite(
        replaceOnce(
          spec,
          'ELSE IF kind = "read" /\\ mode = "full"',
          'ELSE IF mode = "full"',
        ),
      ),
  },
  {
    document,
    name: "a rule covers every site (whole-tool rule)",
    expectedRules: ["RulesScopedToSite"],
    mutate: (spec) =>
      replaceOnce(spec, "RuleCovers(s) == s \\in rules", "RuleCovers(s) == rules # {}"),
  },
  {
    document,
    name: "send skips the rule recheck",
    expectedRules: ["RulesScopedToSite"],
    mutate: (spec) =>
      pinSite(replaceOnce(spec, ' /\\ (by = "rule" => RuleCovers(site))', "")),
  },
  {
    document,
    name: "send skips the revision recheck",
    expectedRules: ["HostFollowsPolicy"],
    mutate: (spec) => pinSite(replaceOnce(spec, "IF gRev = rev /\\ ", "IF ")),
  },
  {
    document,
    name: "approval restamps the revision and the host skips its revision check",
    expectedRules: ["HostFollowsPolicy"],
    mutate: (spec) =>
      replaceAll(spec, [
        [
          '  /\\ st\' = "granted" /\\ by\' = "person"\n  /\\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, kind, site, gRev, bad, late>>',
          '  /\\ st\' = "granted" /\\ by\' = "person" /\\ gRev\' = rev\n  /\\ UNCHANGED <<mode, rules, allowed, rev, hostAllowed, hostRev, kind, site, bad, late>>',
        ],
        ["IF gRev = hostRev /\\ site \\in hostAllowed", "IF site \\in hostAllowed"],
      ]),
  },
  {
    document,
    name: "send skips the access-mode recheck",
    expectedRules: ["ModeStillFull"],
    mutate: (spec) =>
      pinSite(replaceOnce(spec, ' /\\ (by = "mode" => mode = "full")', "")),
  },
]
