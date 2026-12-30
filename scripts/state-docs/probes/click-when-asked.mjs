const page = "host-click-when-asked"

const safetyOnly = (spec) =>
  spec.replace(/^EveryClickEnds ==[^]*?\n\n/m, "EveryClickEnds == []TypeOK\n\n")

const press = `Press ==\n  /\\ phase = "agreed"\n  /\\ world = "same"\n`

const pressWhen = (world) => (spec) =>
  spec.replace(press, press.replace('world = "same"', `world \\in {"same", "${world}"}`))

const breaks = [
  {
    name: "Click what has come to that place meanwhile",
    expectedRules: ["OnlyWhatWasShown"],
    mutate: pressWhen("moved"),
  },
  {
    name: "Click while the person holds keys or is in another app",
    expectedRules: ["NotWhileThePersonIsBusy"],
    mutate: pressWhen("busy"),
  },
  {
    name: "Click after the turn is over",
    expectedRules: ["NotOnceItIsOver"],
    mutate: pressWhen("over"),
  },
  {
    name: "Let the time decide although the host calls it a change",
    expectedRules: ["ChangesNeedAYes"],
    mutate: (spec) =>
      spec.replace(
        'Kind(now) = "unsure"',
        '(Kind(now) = "unsure" \\/ (risky /\\ now = 1 /\\ said[1] = "asked"))',
      ),
  },
  {
    name: "Take the agent's word for how risky it is",
    expectedRules: ["ChangesNeedAYes"],
    mutate: (spec) => spec.replace('IF risky \\/ "changes"', 'IF "changes"'),
  },
  {
    name: "Forget what the agent said of an earlier click",
    expectedRules: ["NeverLooserThanBefore"],
    mutate: (spec) =>
      spec.replace("{said[each] : each \\in 1..c}", "{said[each] : each \\in c..c}"),
  },
  {
    name: "Click an unsure one at once",
    expectedRules: ["UnsureIsSeenFirst", "NeverLooserThanBefore"],
    mutate: (spec) => spec.replaceAll('IF Kind(c) = "asked"', 'IF Kind(c) # "changes"'),
  },
  {
    name: "Allow another click after a plain one was made",
    expectedRules: ["OneClickAnAsk"],
    mutate: (spec) =>
      spec.replace(
        "({world} \\cap Off)\n  /\\ shut' = TRUE",
        '({world} \\cap Off)\n  /\\ shut\' = (yes[now] # "free")',
      ),
  },
  {
    name: "Try again when the app did not say whether it was clicked",
    expectedRules: ["OneClickAnAsk"],
    mutate: (spec) =>
      spec.replace(
        /({world} \\cap Off\)\n) {2}\/\\ shut' = TRUE\n {2}\/\\ \\E told \\in {"clicked", "unsure"} : End\(told\)/,
        '$1  /\\ \\E told \\in {"clicked", "unsure"} : End(told) /\\ shut\' = (told = "clicked" \\/ yes[now] # "free")',
      ),
  },
  {
    name: "Allow another click after the person said no",
    expectedRules: ["NothingAfterAStop"],
    mutate: (spec) =>
      spec.replace(
        'End("stopped")\n  /\\ shut\' = TRUE',
        'End("stopped")\n  /\\ shut\' = FALSE',
      ),
  },
  {
    name: "Keep Tab and Escape after the answer",
    expectedRules: ["KeysGoBack"],
    mutate: (spec) =>
      spec.replace(
        "phase' = \"idle\"\n  /\\ keys' = FALSE",
        "phase' = \"idle\"\n  /\\ keys' = (keys /\\ now = Last)",
      ),
  },
  {
    name: "Give Escape back at the yes, before the click is made",
    expectedRules: ["EscapeWorksUntilTheClick"],
    mutate: (spec) =>
      spec
        .replace(
          "phase' = \"agreed\"\n  /\\ yes'",
          "phase' = \"agreed\"\n  /\\ keys' = FALSE\n  /\\ yes'",
        )
        .replace(
          "<<said, risky, now, world, shut, keys, presses, wrong, answer>>\n\nPersonSaysYes",
          "<<said, risky, now, world, shut, presses, wrong, answer>>\n\nPersonSaysYes",
        ),
  },
  {
    name: "Say it was refused when the app did not answer the click",
    expectedRules: ["AnswerIsTrue"],
    mutate: (spec) =>
      spec.replace('{"clicked", "unsure"} : End', '{"clicked", "refused"} : End'),
  },
]

export const probes = breaks.map((probe) => ({
  ...probe,
  document: page,
  mutate: (spec) => {
    const broken = probe.mutate(spec)
    return broken === spec ? spec : safetyOnly(broken)
  },
}))
