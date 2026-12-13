const document = "desktop-workspace-browser-profile"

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

export const probes = [
  {
    document,
    name: "shrink keeps views open",
    expectedRules: ["AllowedOnly", "FetchesSafe"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "  /\\ allowed' = allowed \\ {h}\n  /\\ CloseViews\n",
        "  /\\ allowed' = allowed \\ {h}\n  /\\ UNCHANGED <<tab, host, popup, popHost>>\n",
      ),
  },
  {
    document,
    name: "open loads before installing rules",
    expectedRules: ["AllowedOnly", "FetchesSafe"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "/\\ tab' = \"live\" /\\ rules' = allowed /\\ viewCfg' = storeCfg",
        "/\\ tab' = \"live\" /\\ rules' = rules /\\ viewCfg' = storeCfg",
      ),
  },
  {
    document,
    name: "pop-up redirect skips the rules",
    expectedRules: ["AllowedOnly"],
    mutate: (spec) =>
      replaceOnce(spec, "  /\\ popup /\\ h \\in rules\n", "  /\\ popup\n"),
  },
  {
    document,
    name: "network change keeps views open",
    expectedRules: ["FetchesSafe"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "  /\\ cfg' = cfg + 1\n  /\\ CloseViews\n  /\\ UNCHANGED <<rules, storeCfg,",
        "  /\\ cfg' = cfg + 1\n  /\\ UNCHANGED <<tab, host, popup, popHost, rules, storeCfg,",
      ),
  },
  {
    document,
    name: "network applied with views open",
    expectedRules: ["FetchesSafe", "FreshNetwork"],
    mutate: (spec) =>
      replaceAll(spec, [
        ["  /\\ storeCfg # cfg /\\ ~Views\n", "  /\\ storeCfg # cfg\n"],
        [
          "  /\\ cfg' = cfg + 1\n  /\\ CloseViews\n  /\\ UNCHANGED <<rules, storeCfg,",
          "  /\\ cfg' = cfg + 1\n  /\\ UNCHANGED <<tab, host, popup, popHost, rules, storeCfg,",
        ],
      ]),
  },
  {
    document,
    name: "a tab opens before the network is applied",
    expectedRules: ["FetchesSafe"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        '  /\\ tab = "closed" /\\ clearing = "idle" /\\ storeCfg = cfg\n',
        '  /\\ tab = "closed" /\\ clearing = "idle"\n',
      ),
  },
  {
    document,
    name: "network change recreates the store",
    expectedRules: ["SignInKept"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "  /\\ storeCfg' = cfg\n  /\\ UNCHANGED <<tab, host, popup, popHost, rules, cfg, viewCfg, allowed, signedIn,",
        "  /\\ storeCfg' = cfg /\\ signedIn' = FALSE\n  /\\ UNCHANGED <<tab, host, popup, popHost, rules, cfg, viewCfg, allowed,",
      ),
  },
  {
    document,
    name: "parking keeps the pop-up",
    expectedRules: ["PopupOwned"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'Park ==\n  /\\ tab = "live"\n  /\\ CloseViews\n',
        'Park ==\n  /\\ tab = "live"\n  /\\ tab\' = "closed" /\\ host\' = Blank /\\ UNCHANGED <<popup, popHost>>\n',
      ),
  },
  {
    document,
    name: "wipe with views open",
    expectedRules: ["WipeAlone"],
    mutate: (spec) =>
      replaceAll(spec, [
        ['  /\\ clearing = "closing" /\\ ~Views\n', '  /\\ clearing = "closing"\n'],
        [
          '  /\\ clearing\' = "closing"\n  /\\ CloseViews\n  /\\ UNCHANGED <<rules,',
          '  /\\ clearing\' = "closing"\n  /\\ UNCHANGED <<tab, host, popup, popHost, rules,',
        ],
      ]),
  },
]
