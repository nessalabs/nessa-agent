const bridge = "auth-guest-bridge"

export const probes = [
  {
    document: bridge,
    name: "Apply O's answer to an older reach",
    expectedRules: ["HangUpSticks"],
    mutate: (spec) =>
      spec.replace("    /\\ IF a.gen = gen /\\ seen\n", "    /\\ IF TRUE\n"),
  },
  {
    document: bridge,
    name: "Keep the dial when an offers read no longer reaches P",
    expectedRules: ["HangUpSticks"],
    mutate: (spec) =>
      spec.replace(
        '       ELSE /\\ HangUp /\\ shown\' = "nothing"',
        '       ELSE /\\ UNCHANGED <<held, given, bridge>> /\\ shown\' = "nothing"',
      ),
  },
  {
    document: bridge,
    name: "Keep the bridge open when the dial ends",
    expectedRules: ["NoBridgeWithoutDial"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ bridge' = NoBridge\n\n\\* The owner",
        "  /\\ bridge' = bridge\n\n\\* The owner",
      ),
  },
  {
    document: bridge,
    name: "Do not refresh an open bridge with a newer statement",
    expectedRules: ["NoBridgeWithoutDial"],
    mutate: (spec) =>
      spec.replace(
        "                                       THEN [bridge EXCEPT !.n = a.n]\n",
        "                                       THEN bridge\n",
      ),
  },
  {
    document: bridge,
    name: "Let L take an older statement",
    expectedRules: ["NewestStatement"],
    mutate: (spec) =>
      spec.replace(
        "              /\\ IF held.has /\\ held.n >= a.n\n",
        "              /\\ IF FALSE\n",
      ),
  },
  {
    document: bridge,
    name: "Show away when L refuses the bridge",
    expectedRules: ["ShownHonest"],
    mutate: (spec) =>
      spec.replace(
        '                    ELSE IF ~admitted THEN "retry"\n',
        '                    ELSE IF ~admitted THEN "away"\n',
      ),
  },
  {
    document: bridge,
    name: "Open a bridge with a statement L's clock says expired",
    expectedRules: ["BridgeOpenedLive"],
    mutate: (spec) =>
      spec.replace(
        "        admitted == held.has /\\ held.live\n",
        "        admitted == held.has\n",
      ),
  },
  {
    document: bridge,
    name: "Leave the window opening when L refuses the bridge",
    expectedRules: ["NotStuck"],
    mutate: (spec) =>
      spec.replace(
        '                    ELSE IF ~admitted THEN "retry"\n',
        "                    ELSE IF ~admitted THEN shown\n",
      ),
  },
]
