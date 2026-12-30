const page = "host-type-where-asked"

const safetyOnly = (spec) =>
  spec.replace(
    /^EveryCommandIsAnswered ==[^]*?\n\n/m,
    "EveryCommandIsAnswered == []TypeOK\n\n",
  )

const press = '  /\\ step = "ready"\n  /\\ MayType(typing)\n  /\\ clip = "nessa"\n'

const pressWhen = (field) => (spec) =>
  spec.replace(
    press,
    `  /\\ step = "ready"\n  /\\ field \\in {"asRead", "${field}"}\n  /\\ clip = "nessa"\n`,
  )

const breaks = [
  {
    name: "Paste wherever the keyboard is now",
    expectedRules: ["OnlyTheAskedField"],
    mutate: pressWhen("elsewhere"),
  },
  {
    name: "Paste over text or a selection that changed after it was read",
    expectedRules: ["NotOverWhatThePersonWrote"],
    mutate: pressWhen("edited"),
  },
  {
    name: "Paste while the person holds keys",
    expectedRules: ["NotWhileKeysAreHeld"],
    mutate: pressWhen("keys"),
  },
  {
    name: "Paste after hearing that the turn is over",
    expectedRules: ["NotOnceTheTurnIsKnownOver"],
    mutate: pressWhen("over"),
  },
  {
    name: "Type for an agent that never heard what the last request did",
    expectedRules: ["OnlyFromWhatTheAgentSaw"],
    mutate: (spec) => spec.replace('  /\\ basis[c] = "latest"\n', "  /\\ TRUE\n"),
  },
  {
    name: "Type again while an app still sits on the last paste",
    expectedRules: ["NothingBehindAStuckPaste"],
    mutate: (spec) => spec.replace(`  /\\ field' = "over"\n`, `  /\\ field' = field\n`),
  },
  {
    name: "Put the clipboard back before the app took the words",
    expectedRules: ["OnlyNessasWords"],
    mutate: (spec) =>
      spec.replace(
        "typing, answer, clip, back, stuck>>\n\nAppPastes",
        "typing, answer, back, stuck>>\n  /\\ clip' = back\n\nAppPastes",
      ),
  },
  {
    name: "Paste a second time when the field does not show the words yet",
    expectedRules: ["TypedOnce"],
    mutate: (spec) =>
      spec.replace(
        press,
        press.replace('step = "ready"', 'step \\in {"ready", "pressed"}'),
      ),
  },
  {
    name: "Say nothing was typed when the field shows something else",
    expectedRules: ["RefusedTypedNothing"],
    mutate: (spec) =>
      spec.replace(
        'IF field = "edited" THEN "unsure"',
        'IF field = "edited" THEN "refused"',
      ),
  },
  {
    name: "Say it was typed when the paste was given up",
    expectedRules: ["TypedIsTrue"],
    mutate: (spec) =>
      spec.replace('Answered(typing, "refused")', 'Answered(typing, "typed")'),
  },
  {
    name: "Leave the words on the clipboard when the paste is given up",
    expectedRules: ["ClipboardComesBack"],
    mutate: (spec) =>
      spec.replace(
        `Answered(typing, "refused")\n  /\\ clip' = PutBack`,
        `Answered(typing, "refused")\n  /\\ clip' = clip`,
      ),
  },
  {
    name: "Put the old clipboard back over what the person just copied",
    expectedRules: ["WhatWasCopiedIsKept"],
    mutate: (spec) =>
      spec.replace('PutBack == IF clip = "nessa" THEN back ELSE clip', "PutBack == back"),
  },
  {
    name: "Wait for the field to settle before giving up",
    expectedRules: ["TypingCanFinish"],
    mutate: (spec) =>
      spec.replace('  /\\ ~(MayType(typing) /\\ clip = "nessa")\n', "  /\\ FALSE\n"),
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
