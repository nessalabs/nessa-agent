const page = "gateway-card-text"

export const probes = [
  {
    document: page,
    name: "Send a text again when nobody knows whether it went out",
    expectedRules: ["TextGoesOutOnce"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ text = None\n  /\\ text' =",
        '  /\\ text # "going"\n  /\\ text\' =',
      ),
  },
  {
    document: page,
    name: "Tell the agent that a text was sent while it is still going",
    expectedRules: ["AgentHearsWhatHappened"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ text = "out"\n  /\\ told\' = "sent"\n',
        '  /\\ text \\in {"going", "out"}\n  /\\ told\' = "sent"\n',
      ),
  },
  {
    document: page,
    name: "Take another button after the text went out",
    expectedRules: ["AgentHearsWhatHappened"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ text \\in {None, "unknown"}\n  /\\ told\' = "other"\n',
        '  /\\ told\' = "other"\n',
      ),
  },
  {
    document: page,
    name: "Let the agent change a card while its text is going out",
    expectedRules: ["NoWriteOverASentText"],
    mutate: (spec) => spec.replace(/^MayBeWritten == .*$/m, "MayBeWritten == TRUE"),
  },
  {
    document: page,
    name: "Lose the way to tell the agent once a window forgot its press",
    expectedRules: ["ASentTextCanBeTold"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ text = "out"\n  /\\ told\' = "sent"\n',
        '  /\\ text = "told in the window"\n  /\\ told\' = "sent"\n',
      ),
  },
]
