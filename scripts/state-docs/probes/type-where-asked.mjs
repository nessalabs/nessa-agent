const page = "host-type-where-asked"

const safetyOnly = (spec) =>
  spec.replace(
    /^EveryCommandIsAnswered ==[^]*?\n\n/m,
    "EveryCommandIsAnswered == []TypeOK\n\n",
  )

const press = '  /\\ step = "selected"\n  /\\ MayType(typing)\n  /\\ clip = "nessa"\n'

const pressWhen = (field) => (spec) =>
  spec.replace(
    press,
    `  /\\ step = "selected"\n  /\\ field \\in {"asRead", "${field}"}\n  /\\ clip = "nessa"\n`,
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
    mutate: (spec) =>
      spec.replace('  /\\ ~stuck\n  /\\ field = "asRead"\n', '  /\\ field = "asRead"\n'),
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
        press.replace('step = "selected"', 'step \\in {"selected", "pressed"}'),
      ),
  },
  {
    name: "Say nothing was typed when the field shows something else",
    expectedRules: ["RefusedTypedNothing"],
    mutate: (spec) =>
      spec.replace(
        'IF field = "edited" THEN "unsure" ELSE "typed"',
        'IF field = "edited" THEN "refused" ELSE "typed"',
      ),
  },
  {
    name: "Say it was typed when the paste was given up",
    expectedRules: ["TypedIsTrue"],
    mutate: (spec) => spec.replace('"unsure" ELSE "refused"', '"unsure" ELSE "typed"'),
  },
  {
    name: "Leave the words on the clipboard when the paste is given up",
    expectedRules: ["ClipboardComesBack"],
    mutate: (spec) =>
      spec.replace(
        `ELSE "refused")\n  /\\ clip' = Settled(PutBack)`,
        `ELSE "refused")\n  /\\ clip' = Settled(clip)`,
      ),
  },
  {
    name: "Put the old clipboard back over what the person just copied",
    expectedRules: ["WhatWasCopiedIsKept"],
    mutate: (spec) =>
      spec.replace('PutBack == IF clip = "nessa" THEN back ELSE clip', "PutBack == back"),
  },
  {
    name: "Remember a stuck app only until the next ask",
    expectedRules: ["NothingBehindAStuckPaste"],
    mutate: (spec) =>
      spec
        .replace('  /\\ ~stuck\n  /\\ field = "asRead"\n', '  /\\ field = "asRead"\n')
        .replace(`  /\\ stuck' = TRUE\n`, `  /\\ stuck' = TRUE\n  /\\ field' = "over"\n`)
        .replace("UNCHANGED <<field, basis, pastes>>", "UNCHANGED <<basis, pastes>>"),
  },
  {
    name: "Put the clipboard back as soon as the field shows something else",
    expectedRules: ["OnlyNessasWords"],
    mutate: (spec) =>
      spec
        .replace(
          "PersonCopies ==",
          `BackEarly ==\n  /\\ step = "pressed"\n  /\\ field = "edited"\n  /\\ clip' = Settled(PutBack)\n  /\\ UNCHANGED <<field, knows, basis, typing, step, pastes, wrong, answer, back, stuck>>\n\nPersonCopies ==`,
        )
        .replace("  \\/ PersonCopies\n", "  \\/ PersonCopies\n  \\/ BackEarly\n"),
  },
  {
    name: "Borrow the clipboard while another paste is still out",
    expectedRules: ["ClipboardComesBack"],
    mutate: (spec) =>
      spec.replace(
        "Waits(c) ==\n  /\\ typing = Nobody\n",
        'Waits(c) ==\n  /\\ step \\in {"idle", "pressed"}\n',
      ),
  },
  {
    name: "Paste although the app did not select the text to replace",
    expectedRules: ["OnlyOverTheWantedText"],
    mutate: (spec) =>
      spec.replace(
        press,
        press.replace('step = "selected"', 'step \\in {"selected", "missed"}'),
      ),
  },
  {
    name: "Say nothing was typed when the person wrote over the selected text",
    expectedRules: ["RefusedTypedNothing"],
    mutate: (spec) => spec.replace('"unsure" ELSE "refused"', '"refused" ELSE "refused"'),
  },
  {
    name: "Wait for the field to settle before giving up",
    expectedRules: ["TypingCanFinish"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ step = "missed" \\/ ~(MayType(typing) /\\ clip = "nessa")\n',
        "  /\\ FALSE\n",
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
