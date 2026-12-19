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
    name: "Auto skips the card for actions",
    expectedRules: ["ActsAskBelowFull"],
    mutate: (spec) =>
      pinSite(
        replaceOnce(
          spec,
          'Skips(k, m) == m = "full" \\/ (m = "auto" /\\ k = "look")',
          'Skips(k, m) == m \\in {"full", "auto"}',
        ),
      ),
  },
  {
    document,
    name: "Ask skips the card for reading",
    expectedRules: ["AskAlwaysAsks"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'Skips(k, m) == m = "full" \\/ (m = "auto" /\\ k = "look")',
        'Skips(k, m) == m = "full" \\/ k = "look"',
      ),
  },
  {
    document,
    name: "send checks only that the mode skips reading",
    expectedRules: ["ActsAskBelowFull"],
    mutate: (spec) =>
      pinSite(
        replaceOnce(
          spec,
          ' /\\ (by = "mode" => Skips(kind, mode))',
          ' /\\ (by = "mode" => Skips("look", mode))',
        ),
      ),
  },
  {
    document,
    name: "send lets a reading grant through in any mode",
    expectedRules: ["AskAlwaysAsks"],
    mutate: (spec) =>
      pinSite(
        replaceOnce(
          spec,
          ' /\\ (by = "mode" => Skips(kind, mode))',
          ' /\\ (by = "mode" => (Skips(kind, mode) \\/ kind = "look"))',
        ),
      ),
  },
  {
    document,
    name: "a site rule covers every kind on that site",
    expectedRules: ["RulesScopedToKindAndSite"],
    mutate: (spec) =>
      pinSite(
        replaceOnce(
          spec,
          "RuleCovers(k, s) == <<k, s>> \\in rules",
          "RuleCovers(k, s) == \\E r \\in rules : r[2] = s",
        ),
      ),
  },
  {
    document,
    name: "a rule covers every site (whole-tool rule)",
    expectedRules: ["RulesScopedToKindAndSite"],
    mutate: (spec) =>
      pinSite(
        replaceAll(spec, [
          [
            "RuleCovers(k, s) == <<k, s>> \\in rules",
            "RuleCovers(k, s) == \\E r \\in rules : r[1] = k",
          ],
          [
            '/\\ mode = "ask" /\\ rules = {}',
            '/\\ mode = "ask" /\\ rules = {<<"look", b>>}',
          ],
          ['/\\ st = "review" /\\ rules = {}', '/\\ st = "review" /\\ FALSE'],
        ]),
      ),
  },
  {
    document,
    name: "send skips the rule recheck",
    expectedRules: ["RulesScopedToKindAndSite"],
    mutate: (spec) =>
      pinSite(replaceOnce(spec, ' /\\ (by = "rule" => RuleCovers(kind, site))', "")),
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
]
