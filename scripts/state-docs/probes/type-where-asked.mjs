const page = "host-type-where-asked"

const safetyOnly = (spec) =>
  spec.replace(
    /^EveryCommandIsAnswered ==[^]*?\n\n/m,
    "EveryCommandIsAnswered == []TypeOK\n\n",
  )

const paste = `  /\\ step = "ready"
  /\\ MayType
  /\\ clip = "nessa"
  /\\ step' = "pasted"
`

const pasteWhen = (guard) => (spec) =>
  spec.replace(
    paste,
    `  /\\ step = "ready"\n${guard}  /\\ clip = "nessa"\n  /\\ step' = "pasted"\n`,
  )

const breaks = [
  {
    name: "Paste wherever the keyboard is now",
    expectedRules: ["OnlyTheAskedField"],
    mutate: pasteWhen('  /\\ turn = "live" /\\ ~edited /\\ ~keys\n'),
  },
  {
    name: "Paste over text the person changed after it was read",
    expectedRules: ["NotOverWhatThePersonWrote"],
    mutate: pasteWhen('  /\\ turn = "live" /\\ at = "field" /\\ ~keys\n'),
  },
  {
    name: "Paste while the ask keys are held",
    expectedRules: ["NotWhileKeysAreHeld"],
    mutate: pasteWhen('  /\\ turn = "live" /\\ at = "field" /\\ ~edited\n'),
  },
  {
    name: "Paste for a turn that was stopped",
    expectedRules: ["NotAfterTheTurn"],
    mutate: pasteWhen('  /\\ at = "field" /\\ ~edited /\\ ~keys\n'),
  },
  {
    name: "Paste whatever is on the clipboard",
    expectedRules: ["OnlyNessasWords"],
    mutate: (spec) => spec.replace(paste, paste.replace('  /\\ clip = "nessa"\n', "")),
  },
  {
    name: "Paste a second time when the field does not show the words yet",
    expectedRules: ["TypedOnce"],
    mutate: (spec) =>
      spec.replace(
        paste,
        paste.replace(
          'step = "ready"',
          '\\/ step = "ready"\n     \\/ step = "pasted" /\\ typing = Last',
        ),
      ),
  },
  {
    name: "Say nothing was typed when the field can't be read",
    expectedRules: ["RefusedTypedNothing"],
    mutate: (spec) => spec.replace('IF edited THEN "unsure"', 'IF edited THEN "refused"'),
  },
  {
    name: "Say it was typed when the paste was given up",
    expectedRules: ["TypedIsTrue"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ answer' = [answer EXCEPT ![typing] = "refused"]`,
        `  /\\ answer' = [answer EXCEPT ![typing] = "typed"]`,
      ),
  },
  {
    name: "Leave the words on the clipboard when the paste is given up",
    expectedRules: ["ClipboardComesBack", "WhatWasCopiedIsKept"],
    mutate: (spec) =>
      spec.replace(
        `![typing] = "refused"]\n  /\\ clip' = PutBack`,
        `![typing] = "refused"]\n  /\\ clip' = clip`,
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
      spec.replace(
        '  /\\ ~(MayType /\\ clip = "nessa")\n',
        "  /\\ MayType\n  /\\ FALSE\n",
      ),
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
