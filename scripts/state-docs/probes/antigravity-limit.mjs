const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const scope = (claim) => (spec) =>
  replaceOnce(spec, "\nControlScope == TRUE", `\nControlScope == ${claim}`)
const both =
  (...changes) =>
  (spec) =>
    changes.reduce((changed, change) => change(changed), spec)

const document = "sdk-runtime-antigravity-usage-limits"

export const probes = [
  {
    document,
    name: "A limit that continues at the earlier of two resets",
    expectedRules: ["ContinueAfterEveryReset"],
    mutate: off("LatestResetWins"),
  },
  {
    document,
    name: "A 1970 reset read as an instant",
    expectedRules: ["UnknownStaysUnknownRule"],
    mutate: off("UnknownStaysUnknown"),
  },
  {
    document,
    name: "A reader that counts the other group's windows",
    expectedRules: ["KnownIsTimed"],
    mutate: off("GeminiGroupOnly"),
  },
  {
    document,
    name: "A read after every failed turn, with a window at zero making it a limit",
    expectedRules: ["OtherNeverLimited", "ReadsBounded"],
    mutate: both(off("ReadOnlyOnLimitText"), scope("now = 0")),
  },
  {
    document,
    name: "A reset that already passed on the gateway clock kept as timed",
    expectedRules: ["NoPastInstant"],
    mutate: off("FutureOnly"),
  },
  {
    document,
    name: "A continuation is delivered",
    expectedRules: ["Witness"],
    mutate: witness('\\A t \\in Turns : turn[t] # "due"'),
  },
]
